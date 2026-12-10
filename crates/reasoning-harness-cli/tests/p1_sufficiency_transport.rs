//! Actual adapter HTTP contract, loopback only, synthetic credential and replies.
#[path = "../../../evaluation/engine080-sufficiency-boundary-dev-v1/fixture.rs"]
mod fixture;
use fixture::{
    CAP, cases, eligible_for_further_review, paired_request_manifest, paired_requests, prepare,
};
use reasoning_harness_core::{
    EvidenceLocalQualificationV6, EvidenceRelevanceBindingProposal, EvidenceRelevanceDisposition,
    EvidenceSufficiencyLabel, EvidenceSufficiencyModelOutput, ModelAdapter, ModelOutputFormat,
    ModelResponse, materialize_evidence_relevance_v30,
};
use reasoning_harness_providers::GoogleAdapter;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    time::Duration,
};
const MODEL: &str = "gemini-3.5-flash-lite";
fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn exchange_server(
    text: String,
    status: &'static str,
    usage: Value,
) -> (String, std::thread::JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();
    let handle = std::thread::spawn(move || {
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let mut conn = loop {
            match listener.accept() {
                Ok((s, _)) => break s,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(std::time::Instant::now() < deadline);
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(e) => panic!("{e}"),
            }
        };
        conn.set_nonblocking(false).unwrap();
        conn.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        conn.set_write_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut reader = BufReader::new(&mut conn);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert_eq!(line, "POST /v1beta/interactions HTTP/1.1\r\n");
        let mut length = None;
        let mut key = false;
        loop {
            line.clear();
            assert!(reader.read_line(&mut line).unwrap() > 0);
            if line == "\r\n" {
                break;
            }
            let (name, value) = line.split_once(':').unwrap();
            match name.to_ascii_lowercase().as_str() {
                "content-length" => {
                    assert!(length.is_none());
                    length = Some(value.trim().parse::<usize>().unwrap());
                }
                "x-goog-api-key" => {
                    assert_eq!(value.trim(), "offline-fixture-only");
                    key = true;
                }
                _ => {}
            }
        }
        assert!(key);
        let n = length.unwrap();
        assert!((1..=16000).contains(&n));
        let mut raw = vec![0; n];
        reader.read_exact(&mut raw).unwrap();
        let body=json!({"model":MODEL,"status":status,"steps":[{"type":"model_output","content":[{"type":"text","text":text}]}],"usage":usage}).to_string();
        write!(conn,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",body.len(),body).unwrap();
        raw
    });
    (format!("http://{addr}/v1beta/"), handle)
}
fn accounted(r: &ModelResponse) -> bool {
    r.model == MODEL
        && r.provider_attempts == 1
        && match (
            r.usage.input_tokens,
            r.usage.output_tokens,
            r.usage.total_tokens,
        ) {
            (Some(i), Some(o), Some(t)) => {
                i.checked_add(o).is_some_and(|x| x <= t) && o <= u64::from(CAP)
            }
            _ => false,
        }
}
fn parse(stage: &str, r: &ModelResponse) -> Option<Value> {
    if !accounted(r) || r.finish_reason.as_deref() != Some("completed") {
        return None;
    }
    match stage {
        "binding" => serde_json::from_str::<EvidenceRelevanceBindingProposal>(&r.text)
            .ok()
            .map(|v| serde_json::to_value(v).unwrap()),
        "qualification" => serde_json::from_str::<EvidenceLocalQualificationV6>(&r.text)
            .ok()
            .map(|v| serde_json::to_value(v).unwrap()),
        "sufficiency" => serde_json::from_str::<EvidenceSufficiencyModelOutput>(&r.text)
            .ok()
            .map(|v| serde_json::to_value(v).unwrap()),
        _ => None,
    }
}
async fn exchange(
    request: reasoning_harness_core::ModelRequest,
    text: String,
    status: &'static str,
    usage: Value,
) -> (ModelResponse, Vec<u8>) {
    let (url, server) = exchange_server(text, status, usage);
    let mut adapter = GoogleAdapter::with_base_url("offline-fixture-only", MODEL, &url).unwrap();
    adapter.set_single_attempt(true);
    let response = tokio::time::timeout(Duration::from_secs(12), adapter.generate(request))
        .await
        .unwrap()
        .unwrap();
    let raw = server.join().unwrap();
    let telemetry = adapter.execution_telemetry_snapshot().unwrap();
    assert_eq!(telemetry.provider_attempts_started, 1);
    assert_eq!(telemetry.provider_attempts_completed, 1);
    (response, raw)
}
#[tokio::test]
async fn frozen_paired_requests_pass_actual_adapter_and_preserve_wire_schema() {
    let pins: Value = serde_json::from_str(include_str!(
        "../../../evaluation/engine080-sufficiency-boundary-dev-v1/paired-pins.json"
    ))
    .unwrap();
    assert_eq!(pins, paired_request_manifest());
    let cases = cases();
    let mut observed = std::collections::BTreeMap::new();
    let mut wire = Vec::new();
    for (id, stage, request) in paired_requests() {
        let c = cases.iter().find(|c| c.id == id).unwrap();
        assert!(!request.task.contains(&c.rationale));
        let text = match stage {
            "binding" => json!({"target_binding":"exact","relation_binding":"exact"}),
            "qualification" => {
                json!({"identity_scope":"exact_target","relation_scope":"requested_relation","scope_risk":"none"})
            }
            "sufficiency" => json!({"decision":c.expected}),
            _ => unreachable!(),
        };
        let (r, raw) = exchange(
            request.clone(),
            text.to_string(),
            "completed",
            json!({"total_input_tokens":10,"total_output_tokens":4,"total_tokens":14}),
        )
        .await;
        let body: Value = serde_json::from_slice(&raw).unwrap();
        let ModelOutputFormat::JsonSchema { schema, .. } = request.output_format else {
            panic!("schema required")
        };
        assert_eq!(
            body,
            json!({"model":MODEL,"input":request.task,"system_instruction":request.system,"response_format":{"type":"text","mime_type":"application/json","schema":schema},"generation_config":{"max_output_tokens":CAP,"seed":request.random_seed,"temperature":1.0},"store":false})
        );
        let result = parse(stage, &r).unwrap();
        assert_eq!(result, text);
        assert!(observed.insert((id.clone(), stage), result).is_none());
        wire.push(json!({"slot":format!("{id}-{stage}"),"wire_sha256":digest(&raw),"wire_bytes":raw.len()}));
        // Export only the captured synthetic request bodies for the fixed CI
        // comparison; exact wire pins are still checked below. No credential.
        if let Some(dir) = std::env::var_os("ENGINE080_P1_WIRE_EXPORT") {
            let path = std::path::PathBuf::from(dir).join(format!("{id}-{stage}.json"));
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .unwrap();
            file.write_all(&raw).unwrap();
            file.sync_all().unwrap();
        }
    }
    assert_eq!(observed.len(), 21);
    let mut eligible = 0;
    for id in fixture::SELECTED {
        let c = cases.iter().find(|c| c.id == id).unwrap();
        let (p, candidate, _, _) = prepare(c);
        let b: EvidenceRelevanceBindingProposal =
            serde_json::from_value(observed[&(id.to_owned(), "binding")].clone()).unwrap();
        let q: EvidenceLocalQualificationV6 =
            serde_json::from_value(observed[&(id.to_owned(), "qualification")].clone()).unwrap();
        let s: EvidenceSufficiencyModelOutput =
            serde_json::from_value(observed[&(id.to_owned(), "sufficiency")].clone()).unwrap();
        let old = materialize_evidence_relevance_v30(&p, &candidate, Some(&b), Some(&q))
            .unwrap()
            .disposition;
        let next = eligible_for_further_review(Some(&q), Some(s.decision));
        assert_eq!(next, c.expected == EvidenceSufficiencyLabel::Sufficient);
        eligible += usize::from(next);
        eprintln!(
            "{id} scripted current_relevance={} proposed_eligibility={next}",
            old == EvidenceRelevanceDisposition::Relevant
        );
    }
    assert_eq!(eligible, 3);
    let expected: Value = serde_json::from_str(include_str!(
        "../../../evaluation/engine080-sufficiency-boundary-dev-v1/wire-pins.json"
    ))
    .unwrap();
    assert_eq!(
        expected,
        json!({"model":MODEL,"slots":wire,"live_authorized":false,"paired_pins_sha256":digest(include_bytes!("../../../evaluation/engine080-sufficiency-boundary-dev-v1/paired-pins.json"))})
    );
}
#[tokio::test]
async fn malformed_incomplete_and_unaccounted_outputs_are_not_eligible() {
    let (_, _, request) = paired_requests()
        .into_iter()
        .find(|(_, s, _)| *s == "sufficiency")
        .unwrap();
    for (text, status, usage, known) in [
        (
            "{\"decision\":\"sufficient\"} garbage",
            "completed",
            json!({"total_input_tokens":10,"total_output_tokens":4,"total_tokens":14}),
            true,
        ),
        (
            "{\"decision\":\"sufficient\"}",
            "incomplete",
            json!({"total_input_tokens":10,"total_output_tokens":4,"total_tokens":14}),
            true,
        ),
        (
            "{\"decision\":\"sufficient\"}",
            "completed",
            json!({"total_input_tokens":10,"total_output_tokens":4}),
            false,
        ),
    ] {
        let (r, _) = exchange(request.clone(), text.into(), status, usage).await;
        assert_eq!(accounted(&r), known);
        assert!(parse("sufficiency", &r).is_none());
    }
}

// One changed instruction, existing builder/schema/adapter. No answer or
// extracted metadata supplied to the classifier. All 12 frozen cases are used.
#[tokio::test]
async fn revised_applicability_instruction_wire() {
    revised_applicability_wire("revised").await;
}

#[tokio::test]
async fn expanded_applicability_instruction_wire() {
    revised_applicability_wire("expanded").await;
}

#[tokio::test]
async fn complex_applicability_instruction_wire() {
    revised_applicability_wire("complex").await;
}

#[tokio::test]
async fn audited_applicability_instruction_wire() {
    revised_applicability_wire("audited").await;
}

#[tokio::test]
async fn causal_applicability_instruction_wire() {
    revised_applicability_wire("causal").await;
}

async fn revised_applicability_wire(cohort: &str) {
    let mut pins = Vec::new();
    let case_text = match cohort {
        "causal" => include_str!(
            "../../../evaluation/engine080-sufficiency-boundary-dev-v1/causal-cases-v1.json"
        ),
        "audited" => include_str!(
            "../../../evaluation/engine080-sufficiency-boundary-dev-v1/audited-cases-v1.json"
        ),
        "expanded" => include_str!(
            "../../../evaluation/engine080-sufficiency-boundary-dev-v1/expanded-cases.json"
        ),
        "complex" => include_str!(
            "../../../evaluation/engine080-sufficiency-boundary-dev-v1/complex-cases.json"
        ),
        "revised" => fixture::CASES,
        _ => panic!("unknown cohort"),
    };
    let rows: Vec<fixture::Case> = serde_json::from_str(case_text).unwrap();
    for c in rows {
        let (_, _, artifact, mut coverage) = prepare(&c);
        let old = reasoning_harness_core::build_evidence_sufficiency_model_request(
            &coverage,
            &artifact,
            CAP,
            Some(74001),
        )
        .unwrap();
        coverage.required_information[1] = "Check applicability before completeness. Compare each material condition in the question with the conditions governing the actual supporting assertions, including state, version, region, plan, actor, operation parameters, and effective time whenever specified. Evidence for a different or unknown condition cannot support the requested condition. When the question asks as of a time, compare that time with the applicable effective interval; a later start alone establishes neither availability nor unavailability at the earlier time. Do not transfer an assertion across conditions or assume that an omitted condition matches. A heading alone is not enough; consider the governing text. Return sufficient only if all requested effects or an explicitly supported negative answer are established together for the requested conditions. Use insufficient for missing or inapplicable support; mixed for unresolved conflicting support or materially split evidence. Preserve exceptions and contradictions.".into();
        if matches!(cohort, "audited" | "causal") {
            coverage.required_information[1] = "Check applicability before completeness. Match every material question condition to the governing conditions of the supporting assertions, including state, version, region, plan, actor, operation parameters and effective time. Do not transfer an effect across different or unknown conditions. Do not infer an earlier yes or no from a later effective start alone. Preserve exceptions. For this task use the following mutually exclusive labels: sufficient = all requested material facets are established for the requested conditions, including an explicitly supported negative answer; insufficient = any material facet or applicability condition lacks support, including partial coverage without a material conflict; mixed = unresolved material conflict between applicable assertions for the same requested conditions, with no stated precedence. A missing facet alone is insufficient, not mixed. Consider the governing text, not a heading alone.".into();
        }
        let request = reasoning_harness_core::build_evidence_sufficiency_model_request(
            &coverage,
            &artifact,
            CAP,
            Some(74001),
        )
        .unwrap();
        assert_eq!(old.system, request.system);
        // The generic builder permits partial-coverage mixed. For the audited
        // diagnostic only, replace that sentence with the same explicit rubric.
        // Keep the existing schema and transport; never change historical pins.
        let request = if matches!(cohort, "audited" | "causal") {
            let mut revised = request;
            let generic = "return `mixed` when material evidence is split, conflicting, or only partially complete such that a single sufficient judgment would be unsafe.";
            assert_eq!(revised.task.matches(generic).count(), 1);
            revised.task = revised.task.replace(generic, "return `mixed` only for unresolved material conflict between applicable assertions for the same requested conditions; return `insufficient` for missing facets alone, even when other facets are supported.");
            revised
        } else {
            request
        };
        assert_eq!(old.output_format, request.output_format);
        assert_eq!(old.max_tokens, request.max_tokens);
        assert_eq!(old.random_seed, request.random_seed);
        assert_eq!(old.reasoning_preference, request.reasoning_preference);
        assert!(!request.task.contains(&c.rationale));
        let text = json!({"decision":c.expected});
        let (r, raw) = exchange(
            request.clone(),
            text.to_string(),
            "completed",
            json!({"total_input_tokens":10,"total_output_tokens":4,"total_tokens":14}),
        )
        .await;
        assert_eq!(parse("sufficiency", &r), Some(text));
        let body: Value = serde_json::from_slice(&raw).unwrap();
        let ModelOutputFormat::JsonSchema { schema, .. } = request.output_format.clone() else {
            panic!("schema required")
        };
        assert_eq!(
            body,
            json!({"model":MODEL,"input":request.task,"system_instruction":request.system,"response_format":{"type":"text","mime_type":"application/json","schema":schema},"generation_config":{"max_output_tokens":CAP,"seed":request.random_seed,"temperature":1.0},"store":false})
        );
        let slot = format!("{}-sufficiency", c.id);
        pins.push(json!({"slot":slot,"case_id":c.id,"stage":"sufficiency","max_output_tokens":CAP,"seed":74001,"model_request_sha256":digest(&serde_json::to_vec(&request).unwrap()),"wire_sha256":digest(&raw),"wire_bytes":raw.len()}));
        if let Some(dir) = std::env::var_os(match cohort {
            "expanded" => "ENGINE080_P1_EXPANDED_WIRE_EXPORT",
            "complex" => "ENGINE080_P1_COMPLEX_WIRE_EXPORT",
            "audited" => "ENGINE080_P1_AUDITED_WIRE_EXPORT",
            "causal" => "ENGINE080_P1_CAUSAL_WIRE_EXPORT",
            _ => "ENGINE080_P1_REVISED_WIRE_EXPORT",
        }) {
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(std::path::PathBuf::from(dir).join(format!("{slot}.json")))
                .unwrap();
            file.write_all(&raw).unwrap();
            file.sync_all().unwrap();
        }
    }
    assert_eq!(
        pins.len(),
        match cohort {
            "audited" => 48,
            "causal" => 10,
            "complex" => 24,
            _ => 12,
        }
    );
    let expected: Value = serde_json::from_str(match cohort {
        "causal" => include_str!(
            "../../../evaluation/engine080-sufficiency-boundary-dev-v1/causal-pins-v1.json"
        ),
        "audited" => include_str!(
            "../../../evaluation/engine080-sufficiency-boundary-dev-v1/audited-pins-v1.json"
        ),
        "complex" => include_str!(
            "../../../evaluation/engine080-sufficiency-boundary-dev-v1/complex-pins.json"
        ),
        "expanded" => include_str!(
            "../../../evaluation/engine080-sufficiency-boundary-dev-v1/expanded-pins.json"
        ),
        _ => include_str!(
            "../../../evaluation/engine080-sufficiency-boundary-dev-v1/revised-pins.json"
        ),
    })
    .unwrap();
    assert_eq!(
        expected,
        json!({"model":MODEL,"slots":pins,"diagnostic_only":true,"cases_sha256":digest(case_text.as_bytes())})
    );
}
