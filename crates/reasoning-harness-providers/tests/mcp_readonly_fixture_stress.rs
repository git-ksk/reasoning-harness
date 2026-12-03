//! Unfrozen black-box stress test for the immutable legacy MCP v1 adapter.
//! The existing mcp_readonly.rs implementation and inline fixtures are untouched.
#![cfg(unix)]

use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

use reasoning_harness_core::{
    Proposition, ResolutionAdapterErrorKind, ResolutionReason, ResolutionRequest,
    ResolutionRequestBudget, ResolutionResolver, ResolutionResolverContribution, ResolutionTarget,
    ResolverClass,
};
use reasoning_harness_providers::{McpReadOnlyResolver, McpReadOnlyResolverConfig};

static SERIAL: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);

impl Fixture {
    fn new(reply: &str) -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "reason-mcp-v1-stress-{nonce}-{}-{}.sh",
            std::process::id(),
            SERIAL.fetch_add(1, Ordering::Relaxed)
        ));
        let mut script = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o700)
            .open(&path)
            .unwrap();
        writeln!(script, "#!/bin/sh\nread request\nprintf '%s\\n' '{reply}'").unwrap();
        drop(script);
        Self(path)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_file(&self.0).ok();
    }
}

fn request() -> ResolutionRequest {
    ResolutionRequest {
        id: "resolution:service.region".into(),
        reason: ResolutionReason::MissingSupport,
        target: ResolutionTarget::Proposition {
            proposition: Proposition {
                key: "service.region".into(),
                value: "eu-west-1".into(),
            },
        },
        resolver_class: ResolverClass::EvidenceAcquisition,
        budget: ResolutionRequestBudget::default(),
    }
}

const OPAQUE: &str = r#"{"jsonrpc":"2.0","id":"reasoning-harness:resolution:service.region:0","result":{"content":[{"type":"text","text":"probably eu-west-1"}]}}"#;
const TOOL_ERROR: &str = r#"{"jsonrpc":"2.0","id":"reasoning-harness:resolution:service.region:0","result":{"content":[{"type":"text","text":"backend denied"}],"isError":true}}"#;

#[test]
#[ignore = "opt-in high-contention diagnostic; CI demonstrated immediate Transport at 8 workers"]
fn parallel_legacy_mcp_fixtures_preserve_fail_closed_observations() {
    // Parallel script creation plus subprocess startup exercises collision,
    // stdin/stdout and cleanup under contention. Do not retry failed requests.
    let workers: Vec<_> = (0..8)
        .map(|_| {
            thread::spawn(|| {
                for _ in 0..4 {
                    let opaque = Fixture::new(OPAQUE);
                    let resolver =
                        McpReadOnlyResolver::new(McpReadOnlyResolverConfig::with_defaults(
                            "fixture-server",
                            opaque.0.clone(),
                            "lookup",
                            "mcp:fixture:lookup",
                        ));
                    let output = resolver
                        .resolve(&request(), 0)
                        .expect("opaque transport must succeed");
                    match output.contribution {
                        ResolutionResolverContribution::AcquiredEvidence { evidence } => {
                            assert_eq!(evidence.len(), 1);
                            assert!(
                                evidence[0].facts.is_empty(),
                                "opaque content must not promote facts"
                            );
                        }
                        other => panic!("expected acquired opaque evidence, got {other:?}"),
                    }
                    let tool_error = Fixture::new(TOOL_ERROR);
                    let resolver =
                        McpReadOnlyResolver::new(McpReadOnlyResolverConfig::with_defaults(
                            "fixture-server",
                            tool_error.0.clone(),
                            "lookup",
                            "mcp:fixture:lookup",
                        ));
                    let failure = resolver
                        .resolve(&request(), 0)
                        .expect_err("tool error must fail closed");
                    assert_eq!(failure.kind, ResolutionAdapterErrorKind::ToolExecution);
                }
            })
        })
        .collect();
    for worker in workers {
        worker.join().expect("fixture worker must not panic");
    }
}

#[test]
fn sequential_legacy_mcp_fixture_protocol_is_fail_closed() {
    for _ in 0..3 {
        let opaque = Fixture::new(OPAQUE);
        let resolver = McpReadOnlyResolver::new(McpReadOnlyResolverConfig::with_defaults(
            "fixture-server",
            opaque.0.clone(),
            "lookup",
            "mcp:fixture:lookup",
        ));
        let result = resolver
            .resolve(&request(), 0)
            .expect("opaque read-only MCP fixture");
        match result.contribution {
            ResolutionResolverContribution::AcquiredEvidence { evidence } => {
                assert_eq!(evidence.len(), 1);
                assert!(evidence[0].facts.is_empty());
            }
            other => panic!("not opaque evidence: {other:?}"),
        }
        let denied = Fixture::new(TOOL_ERROR);
        let resolver = McpReadOnlyResolver::new(McpReadOnlyResolverConfig::with_defaults(
            "fixture-server",
            denied.0.clone(),
            "lookup",
            "mcp:fixture:lookup",
        ));
        assert_eq!(
            resolver.resolve(&request(), 0).unwrap_err().kind,
            ResolutionAdapterErrorKind::ToolExecution
        );
    }
}

/// Pre-create and close every script before launching workers. Invoke the
/// fixed shell explicitly rather than executing the freshly written script.
/// Neither the adapter implementation nor its failure mapping is changed.
fn interpreted_fixture(fixture: &Fixture) -> McpReadOnlyResolver {
    let mut config = McpReadOnlyResolverConfig::with_defaults(
        "fixture-server",
        PathBuf::from("/bin/sh"),
        "lookup",
        "mcp:fixture:lookup",
    );
    config.args.push(fixture.0.to_str().unwrap().into());
    McpReadOnlyResolver::new(config)
}

fn assert_opaque(resolver: &McpReadOnlyResolver) {
    let output = resolver.resolve(&request(), 0).expect("opaque fixture");
    match output.contribution {
        ResolutionResolverContribution::AcquiredEvidence { evidence } => {
            assert_eq!(evidence.len(), 1);
            assert!(evidence[0].facts.is_empty());
        }
        other => panic!("not opaque evidence: {other:?}"),
    }
}

#[test]
fn precreated_interpreter_fixtures_are_stable_under_parallel_load() {
    let fixtures: Vec<_> = (0..8)
        .map(|_| {
            (0..4)
                .map(|_| (Fixture::new(OPAQUE), Fixture::new(TOOL_ERROR)))
                .collect::<Vec<_>>()
        })
        .collect();
    let workers: Vec<_> = fixtures
        .into_iter()
        .map(|pairs| {
            thread::spawn(move || {
                for (opaque, denied) in pairs {
                    assert_opaque(&interpreted_fixture(&opaque));
                    assert_eq!(
                        interpreted_fixture(&denied)
                            .resolve(&request(), 0)
                            .unwrap_err()
                            .kind,
                        ResolutionAdapterErrorKind::ToolExecution
                    );
                }
            })
        })
        .collect();
    for worker in workers {
        worker.join().expect("parallel fixture worker");
    }
}

/// Verify the real adapter's handling of the independently established OS
/// launch constraint, not an inferred cause of a historical failure.
#[cfg(target_os = "linux")]
#[test]
fn writable_executable_is_transport_but_interpreter_control_succeeds() {
    let held = Fixture::new(OPAQUE);
    let writer = OpenOptions::new().write(true).open(&held.0).unwrap();
    let os_error = std::process::Command::new(&held.0).spawn().unwrap_err();
    assert_eq!(os_error.raw_os_error(), Some(26)); // Linux ETXTBSY
    let direct = McpReadOnlyResolver::new(McpReadOnlyResolverConfig::with_defaults(
        "fixture-server",
        held.0.clone(),
        "lookup",
        "mcp:fixture:lookup",
    ));
    assert_eq!(
        direct.resolve(&request(), 0).unwrap_err().kind,
        ResolutionAdapterErrorKind::Transport
    );
    assert_opaque(&interpreted_fixture(&held));
    drop(writer);

    // Independent closed direct-execution control, not a retry of a
    // failed observation.
    let closed = Fixture::new(OPAQUE);
    let direct = McpReadOnlyResolver::new(McpReadOnlyResolverConfig::with_defaults(
        "fixture-server",
        closed.0.clone(),
        "lookup",
        "mcp:fixture:lookup",
    ));
    assert_opaque(&direct);
}
