//! Explicit single-snapshot source-only lane. Never creates a verified hard claim.
use super::*;
use reasoning_harness_core::{
    ComposedQualifiedFinalization, EvidenceRelevanceAssessment, EvidenceRelevanceAssessmentBudget,
    EvidenceRelevanceCandidate, EvidenceRelevanceDisposition, EvidenceRelevanceIdentityRequirement,
    EvidenceRelevanceRelationKind, EvidenceRelevanceSignal, EvidenceRelevanceSignalKind,
    EvidenceRelevanceTargetPolicy, EvidenceTargetEntityIdentity, ResolutionAttemptStatus,
    SourceAttributionAuthorityCeiling, SourceAttributionBinding, SourceAttributionProposal,
    SourceAttributionTargetPolicy, SourceAttributionTransformKind, SourceTextSpan,
    append_source_attributed_claim, build_evidence_local_qualification_v8_request,
    build_evidence_relevance_binding_proposal_v5_request,
    build_source_attribution_proposal_request,
    build_source_attribution_transform_assessment_request, compose_qualified_finalization,
    finalize_source_attributed_answer, materialize_evidence_relevance_v30,
    materialize_source_attributed_claim, parse_evidence_local_qualification_v8,
    parse_evidence_relevance_binding_proposal, parse_source_attribution_proposal,
    parse_source_attribution_transform_assessment, validate_artifact,
};
use sha2::{Digest, Sha256};

const POLICY_ID: &str = "reason-source-only-policy-v1";
const OUTPUT_ID: &str = "reason-source-only-output-v1";
const MAX_SOURCE_BYTES: usize = 8192;
const MAX_FILE_BYTES: u64 = 131072;
const MAX_STAGE_TOKENS: u32 = 1024;
const MAX_STAGE_SECONDS: u64 = 120;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    schema_version: String,
    /// Explicit opt-in; a source-local answer is not a hard-verification result.
    source_only: bool,
    target_id: String,
    question: String,
    entity: EvidenceTargetEntityIdentity,
    relation: EvidenceRelevanceRelationKind,
    source_id: String,
    evidence_id: String,
    /// SHA-256 of the exact UTF-8 observation bytes (not a publisher revision).
    source_sha256: String,
    /// None = exact quotation; Some = translation with separate assessment.
    output_language: Option<String>,
}

#[derive(Debug, Serialize)]
pub(super) struct Output {
    output_contract: &'static str,
    hard_verdict: Verdict,
    /// Kept separate; never overwritten by qualified prose.
    hard_finalization: FinalizationResult,
    source_snapshot_sha256: String,
    evaluation_time_unix_seconds: i64,
    acquisition: GroundedResolutionOutcome,
    artifact: ReasoningArtifact,
    #[serde(skip_serializing_if = "Option::is_none")]
    relevance: Option<EvidenceRelevanceAssessment>,
    qualified: ComposedQualifiedFinalization,
    disposition: &'static str,
    generations: Vec<GenerationObservation>,
    usage: usage_budget::UsageReport,
}

fn invalid(message: impl Into<String>) -> CliError {
    CliError::new("configuration", message)
}
fn contract(message: impl Into<String>) -> CliError {
    CliError::new("harness_state", message)
}
fn clean(s: &str, max: usize) -> bool {
    !s.trim().is_empty()
        && s.len() <= max
        && !s.chars().any(|c| {
            c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
}
// Terminal-facing text is never allowed to contain escape sequences or bidi overrides.
fn display_safe(s: &str) -> bool {
    !s.chars().any(|c| {
        (c.is_control() && !matches!(c, '\n' | '\t'))
            || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    })
}
fn bounded_bytes(path: &Path) -> Result<Vec<u8>, CliError> {
    if is_stdin(path) {
        return Err(invalid(
            "source-policy/config must be explicit files, not stdin",
        ));
    }
    let meta =
        fs::metadata(path).map_err(|_| invalid("source-policy/config file is unavailable"))?;
    if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
        return Err(invalid(
            "source-policy/config requires a bounded regular file",
        ));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|_| invalid("cannot open source-policy/config file"))?
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| invalid("cannot read source-policy/config file"))?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(invalid("source-policy/config file too large"));
    }
    Ok(bytes)
}
pub(super) fn explicit_config(args: &NaturalArgs) -> Result<LoadedCliConfig, CliError> {
    let path = args
        .config
        .as_ref()
        .ok_or_else(|| invalid("source-policy requires explicit --config"))?;
    let config: CliFileConfig = serde_json::from_slice(&bounded_bytes(path)?)
        .map_err(|_| invalid("invalid explicit source-policy config"))?;
    if config.schema_version != CLI_CONFIG_CONTRACT_ID {
        return Err(invalid("unsupported config schema"));
    }
    Ok(LoadedCliConfig {
        config,
        sources: vec!["explicit"],
    })
}
// The shared recorder writes through a sibling .tmp file. Do not let this
// preview overwrite either an input capture/policy or another existing file.
fn validate_trace_destination(path: &Path) -> Result<(), CliError> {
    if is_stdin(path) || path.with_extension("tmp") == path {
        return Err(invalid(
            "source-policy trace requires a new file with a distinct temporary path",
        ));
    }
    for candidate in [path.to_path_buf(), path.with_extension("tmp")] {
        match fs::symlink_metadata(&candidate) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            _ => {
                return Err(invalid(
                    "source-policy trace and temporary path must not already exist",
                ));
            }
        }
    }
    Ok(())
}
fn validate_args(args: &NaturalArgs) -> Result<(), CliError> {
    if args.task.as_deref().is_none_or(|s| !clean(s, 4096))
        || args.source_policy.is_none()
        || args.no_config
        || !args.file.is_empty()
        || !args.fact.is_empty()
        || !args.hypothesis.is_empty()
        || !args.resolver_fact.is_empty()
        || args.resolver_command.is_some()
        || !args.resolver_arg.is_empty()
        || args.resolver_timeout_ms.is_some()
        || args.resolver_max_response_bytes.is_some()
        || args.max_resolution_attempts != 3
        || args.evaluation_isolated_config
        || args.evaluation_request_plan.is_some()
        || args.evaluation_http_journal_fd.is_some()
        || args.evaluation_lifeline_fd.is_some()
        || args.mistral_accounted_retry
        || args.pinned_answer_context.is_some()
        || !args.interactive_context.is_empty()
        || args.session_usage_baseline.is_some()
        || args.safety_profile.runtime_profile() != AnswerSafetyProfile::VerifiedTargetV1
    {
        return Err(invalid(
            "source-policy requires an explicit one-shot TASK/config without hard facts, other resolvers, session or evaluation modes",
        ));
    }
    Ok(())
}
fn validate_policy(policy: &Policy, task: &str) -> Result<(), CliError> {
    if policy.schema_version != POLICY_ID
        || !policy.source_only
        || policy.question != task
        || !clean(&policy.target_id, 128)
        || !clean(&policy.entity.canonical_id, 128)
        || !clean(&policy.entity.canonical_name, 256)
        || policy.entity.aliases.len() > 8
        || policy.entity.aliases.iter().any(|s| !clean(s, 256))
        || !clean(&policy.source_id, 1024)
        || !clean(&policy.evidence_id, 128)
        || policy.source_sha256.len() != 64
        || !policy
            .source_sha256
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        || policy
            .output_language
            .as_deref()
            .is_some_and(|s| !matches!(s, "ja" | "en"))
    {
        return Err(invalid("invalid source-only policy or TASK mismatch"));
    }
    Ok(())
}
fn hash(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

// Use the existing provider adapter, usage tracker and strict single-response boundary.
// No structured-output fallback, semantic retry or independent budget is introduced.
struct Calls<'a> {
    generator: &'a LiveGenerator,
    model: &'a str,
    max_tokens: u32,
    usage: &'a mut usage_budget::UsageTracker,
    trace: Option<&'a mut DiagnosticTraceRecorder>,
    progress: &'a progress::ProgressReporter,
    context: &'a run_diagnostics::SharedRunDiagnostics,
    observations: Vec<GenerationObservation>,
}
impl Calls<'_> {
    async fn stage(
        &mut self,
        name: &'static str,
        mut request: ModelRequest,
    ) -> Result<String, CliError> {
        let max = self.usage.cap_next_model_tokens(self.max_tokens)?;
        request.max_tokens = Some(request.max_tokens.unwrap_or(max).min(max));
        let ceiling = u64::from(request.max_tokens.unwrap());
        let started = Instant::now();
        let provider = self.generator.provider_label();
        let diagnostic = self.trace.as_deref_mut().map(|r| {
            DiagnosticModelAdapter::new(
                self.generator.adapter(),
                r,
                DiagnosticPhase::new(name, None),
                provider,
                self.model,
            )
        });
        let adapter: &dyn ModelAdapter = diagnostic
            .as_ref()
            .map(|a| a as &dyn ModelAdapter)
            .unwrap_or_else(|| self.generator.adapter());
        let recording = generation_usage::RecordingAdapter::with_limits(
            adapter,
            self.usage.generation_limits(),
        );
        let result = self
            .progress
            .wait_for_provider(
                "waiting for source-only semantic assessment",
                tokio::time::timeout(
                    std::time::Duration::from_secs(MAX_STAGE_SECONDS),
                    recording.generate(request),
                ),
            )
            .await;
        let response = match result {
            Ok(Ok(response)) => response,
            Ok(Err(error)) => {
                let failure = recording
                    .finish::<String>(Err(generation_failure(
                        provider, self.model, started, error,
                    )))
                    .unwrap_err();
                self.usage.record_failure(&failure)?;
                return Err(CliError::new(
                    failure.failure_class,
                    format_generation_failure(&failure),
                ));
            }
            Err(_) => {
                self.context
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .pending_adapter_generations = Some(1);
                return Err(CliError::new(
                    "timeout",
                    "source-only assessment exceeded its stage deadline; usage may be incomplete",
                ));
            }
        };
        let observation = GenerationObservation {
            provider,
            model: response.model.clone(),
            usage: response.usage.clone(),
            latency_ms: started.elapsed().as_millis(),
            provider_attempts: response.provider_attempts,
            cost_usd: None,
        };
        let (text, observation) = recording
            .finish(Ok((response.text, observation)))
            .map_err(|f| CliError::new(f.failure_class, format_generation_failure(&f)))?;
        self.usage.record_generation(&observation)?;
        self.progress.provider(&observation);
        self.observations.push(observation.clone());
        let valid_usage = match (
            observation.usage.input_tokens,
            observation.usage.output_tokens,
            observation.usage.total_tokens,
        ) {
            (Some(i), Some(o), Some(t)) => {
                i.checked_add(o).is_some_and(|sum| sum <= t) && o <= ceiling
            }
            _ => false,
        };
        if observation.model != self.model
            || observation.provider_attempts != 1
            || terminal_status_class(response.finish_reason.as_deref()) != "complete"
            || !valid_usage
            || text.len() > 32768
        {
            return Err(CliError::new(
                "protocol",
                "invalid source-only provider response/accounting",
            ));
        }
        Ok(text)
    }
}

async fn execute(
    args: NaturalArgs,
    cancellation: SubprocessCancellation,
    context: run_diagnostics::SharedRunDiagnostics,
    make_generator: impl FnOnce(Provider, &str) -> Result<LiveGenerator, LiveGeneratorInitError>,
) -> Result<(Output, OutputFormat), CliError> {
    validate_args(&args)?;
    if let Some(path) = args.diagnostic_trace.as_deref() {
        validate_trace_destination(path)?;
    }
    let task = args.task.as_deref().unwrap();
    let policy: Policy =
        serde_json::from_slice(&bounded_bytes(args.source_policy.as_ref().unwrap())?)
            .map_err(|_| invalid("invalid source-only policy JSON"))?;
    validate_policy(&policy, task)?;
    let loaded = explicit_config(&args)?;
    let resolution = &loaded.config.resolution;
    if loaded.config.answer_context.is_some()
        || resolution.external_command.is_some()
        || resolution.mcp_readonly.is_some()
        || resolution.mcp_remote_readonly.is_some()
        || resolution.trusted_command.is_some()
    {
        return Err(invalid(
            "source-only config cannot contain hard-verification or other acquisition lanes",
        ));
    }
    let configured = resolution
        .investigation
        .as_ref()
        .ok_or_else(|| invalid("source-only requires one captured evidence capability"))?;
    let [
        InvestigationCapabilityFileConfig::CapturedEvidence {
            evidence,
            supported_fact_keys,
            ..
        },
    ] = configured.capabilities.as_slice()
    else {
        return Err(invalid(
            "source-only requires exactly one captured evidence capability",
        ));
    };
    let [raw] = evidence.as_slice() else {
        return Err(invalid(
            "source-only requires exactly one captured observation",
        ));
    };
    let raw: AcquiredEvidence =
        serde_json::from_value(raw.clone()).map_err(|_| invalid("invalid captured observation"))?;
    if !supported_fact_keys.is_empty()
        || !raw.facts.is_empty()
        || raw.id != policy.evidence_id
        || raw.source != policy.source_id
        || raw.observation.trim().is_empty()
        || raw.observation.len() > MAX_SOURCE_BYTES
        || !display_safe(&raw.observation)
        || hash(&raw.observation) != policy.source_sha256
    {
        return Err(invalid(
            "source-only observation/identity/hash mismatch or hard fact present",
        ));
    }
    let resolved_investigation = resolve_investigation_config(&loaded)
        .map_err(invalid)?
        .ok_or_else(|| invalid("missing investigation"))?;
    let capability = &resolved_investigation.capabilities[0];
    let admission = capability
        .admission
        .as_ref()
        .ok_or_else(|| invalid("missing explicit admission"))?;
    let evaluation_time = admission.evaluation_time_unix_seconds;
    let budget = resolve_usage_budget(&args, &loaded).map_err(invalid)?;
    let resolved = resolve_run_config(
        false,
        args.provider,
        args.model.clone(),
        args.max_tokens,
        args.format,
        loaded,
    )
    .map_err(invalid)?;
    let provider = resolved
        .provider
        .ok_or_else(|| invalid("source-only requires a provider"))?;
    let model = resolved
        .model
        .as_deref()
        .ok_or_else(|| invalid("source-only requires a model"))?;
    let max_tokens = resolved.max_tokens.min(MAX_STAGE_TOKENS);
    let progress = progress::ProgressReporter::new(resolved.format, args.verbose, args.plain);
    let mut usage = usage_budget::UsageTracker::new(budget, None)?;
    usage.preserve_on_exit(context.clone());
    let mut trace = args
        .diagnostic_trace
        .as_ref()
        .map(|_| DiagnosticTraceRecorder::new(provider_name(provider), model, args.seed));
    if let (Some(path), Some(t)) = (args.diagnostic_trace.as_ref(), trace.as_mut()) {
        t.preserve_on_exit(path.clone(), context.clone());
    }
    let target_ids = vec![policy.target_id.clone()];
    let request = ResolutionRequest {
        id: "source-only-acquisition".into(),
        reason: ResolutionReason::Investigation,
        target: ResolutionTarget::InvestigationQuestion {
            target_id: policy.target_id.clone(),
            question: task.into(),
            expected_fact_key: None,
        },
        resolver_class: ResolverClass::EvidenceAcquisition,
        budget: ResolutionRequestBudget {
            max_attempts: Some(1),
            ..Default::default()
        },
    };
    // Use the same admitted resolution path as ordinary investigation, but a host-pinned target instead of a model plan.
    let acquisition = run_configured_investigation_capability(
        capability,
        HarnessInput {
            task: task.into(),
            ..Default::default()
        },
        ReasoningCandidate::default(),
        request,
        &cancellation,
    )?;
    usage.record_resolution(&acquisition);
    let mut artifact = acquisition.final_artifact.clone();
    if acquisition.final_verdict != Verdict::Unknown
        || !artifact.claims.is_empty()
        || !artifact.verification_receipts.is_empty()
        || !artifact.source_attribution.is_empty()
    {
        return Err(contract(
            "source-only acquisition unexpectedly changed hard authority",
        ));
    }
    let mut relevance = None;
    let mut disposition = "admission_rejected";
    let mut generations = vec![];
    let admitted = matches!(acquisition.attempts.as_slice(),[a] if a.status==ResolutionAttemptStatus::AppliedEvidence && a.admitted_evidence_ids==[policy.evidence_id.clone()]);
    if admitted {
        let [e] = artifact.evidence.as_slice() else {
            return Err(contract("unexpected admitted evidence count"));
        };
        if e.id != raw.id
            || e.source != raw.source
            || e.observation != raw.observation
            || !e.facts.is_empty()
            || e.metadata
                .provenance_class
                .as_deref()
                .is_none_or(|p| matches!(p, "untrusted" | "untrusted_context"))
        {
            return Err(contract("admitted source binding mismatch"));
        }
        let source_binding = SourceAttributionBinding {
            id: "source-only-binding".into(),
            target_id: policy.target_id.clone(),
            evidence_id: e.id.clone(),
            source_id: e.source.clone(),
            source_url: None,
            locator: None,
            retrieved_at_unix_seconds: raw.acquisition_metadata.retrieved_at_unix_seconds,
            source_version: Some(format!("sha256:{}", policy.source_sha256)),
            span: SourceTextSpan {
                start_byte: 0,
                end_byte: e.observation.len(),
            },
        };
        let candidate = EvidenceRelevanceCandidate {
            evidence_id: e.id.clone(),
            source_id: e.source.clone(),
            signals: vec![EvidenceRelevanceSignal {
                kind: EvidenceRelevanceSignalKind::Excerpt,
                text: e.observation.clone(),
            }],
        };
        let target = EvidenceRelevanceTargetPolicy {
            policy_id: POLICY_ID.into(),
            target_id: policy.target_id.clone(),
            target_question: task.into(),
            entity: Some(policy.entity),
            relation: policy.relation,
            identity_requirement: EvidenceRelevanceIdentityRequirement::AllowSemanticEquivalent,
            assessment_budget: EvidenceRelevanceAssessmentBudget {
                max_model_attempts: 2,
                max_tokens,
                max_elapsed_ms: 2 * MAX_STAGE_SECONDS * 1000,
            },
        };
        let bind_request =
            build_evidence_relevance_binding_proposal_v5_request(&target, &candidate, args.seed)
                .map_err(|_| contract("invalid binding request"))?;
        let qual_request = build_evidence_local_qualification_v8_request(
            &target,
            &candidate,
            args.seed.and_then(|s| s.checked_add(1)),
        )
        .map_err(|_| contract("invalid qualification request"))?;
        let mut generator = make_generator(provider, model)
            .map_err(|e| CliError::new(e.failure_class, e.message))?;
        generator.set_single_provider_attempt(true);
        let mut calls = Calls {
            generator: &generator,
            model,
            max_tokens,
            usage: &mut usage,
            trace: trace.as_mut(),
            progress: &progress,
            context: &context,
            observations: vec![],
        };
        let binding = parse_evidence_relevance_binding_proposal(
            &calls.stage("source_binding", bind_request).await?,
        )
        .map_err(|_| CliError::new("protocol", "invalid source binding assessment"))?;
        let qualification = parse_evidence_local_qualification_v8(
            &calls.stage("source_qualification", qual_request).await?,
        )
        .map_err(|_| CliError::new("protocol", "invalid source qualification assessment"))?;
        let assessment = materialize_evidence_relevance_v30(
            &target,
            &candidate,
            Some(&binding),
            Some(&qualification),
        )
        .map_err(|_| contract("invalid source relevance result"))?;
        disposition = "irrelevant_or_ambiguous";
        if assessment.disposition == EvidenceRelevanceDisposition::Relevant {
            artifact
                .source_attribution
                .targets
                .push(SourceAttributionTargetPolicy {
                    policy_id: POLICY_ID.into(),
                    target_id: policy.target_id.clone(),
                    target_question: task.into(),
                    authority_ceiling: SourceAttributionAuthorityCeiling::ContextLocal,
                    hard_verification_required: false,
                });
            let binding_ids = vec![source_binding.id.clone()];
            artifact.source_attribution.bindings.push(source_binding);
            disposition = "transform_rejected";
            let (proposal, review) = if let Some(lang) = policy.output_language.as_deref() {
                let allowed = [SourceAttributionTransformKind::Translation];
                let request = build_source_attribution_proposal_request(
                    &artifact,
                    &policy.target_id,
                    &binding_ids,
                    &allowed,
                    Some(lang),
                    Some(max_tokens),
                    args.seed.and_then(|s| s.checked_add(2)),
                )
                .map_err(|_| contract("invalid translation request"))?;
                let proposal = parse_source_attribution_proposal(
                    &calls.stage("source_translation", request).await?,
                    &policy.target_id,
                    &binding_ids,
                    &allowed,
                    Some(lang),
                )
                .map_err(|_| CliError::new("protocol", "invalid source translation proposal"))?;
                if proposal
                    .transformed_statement
                    .as_deref()
                    .is_none_or(|text| !display_safe(text))
                {
                    return Err(CliError::new(
                        "protocol",
                        "unsafe source translation display characters",
                    ));
                }
                match build_source_attribution_transform_assessment_request(
                    &artifact,
                    &proposal,
                    Some(max_tokens),
                    args.seed.and_then(|s| s.checked_add(3)),
                ) {
                    Ok(request) => {
                        let review = parse_source_attribution_transform_assessment(
                            &calls.stage("source_transform_assessment", request).await?,
                            &proposal,
                        )
                        .map_err(|_| {
                            CliError::new("protocol", "invalid source translation assessment")
                        })?;
                        (Some(proposal), Some(review))
                    }
                    Err(_) => (None, None),
                }
            } else {
                (
                    Some(SourceAttributionProposal {
                        target_id: policy.target_id.clone(),
                        binding_ids,
                        transform_kind: SourceAttributionTransformKind::ExactQuote,
                        transformed_statement: None,
                        source_language: None,
                        output_language: None,
                    }),
                    None,
                )
            };
            if let Some(proposal) = proposal
                && let Ok((accepted, claim)) = materialize_source_attributed_claim(
                    &artifact,
                    "source-only-claim",
                    review.as_ref().map(|_| "source-only-assessment"),
                    &proposal,
                    review.as_ref(),
                )
            {
                append_source_attributed_claim(&mut artifact, accepted, claim)
                    .map_err(|_| contract("invalid source-attributed state"))?;
                disposition = "qualified";
            }
        }
        relevance = Some(assessment);
        generations = calls.observations;
    } else if !artifact.evidence.is_empty()
        || !matches!(acquisition.attempts.as_slice(), [a] if a.status == ResolutionAttemptStatus::RejectedUntrustedEvidence && a.admitted_evidence_ids.is_empty())
    {
        return Err(contract("unexpected source-only acquisition result"));
    }
    if !validate_artifact(&artifact).is_ok()
        || artifact.evidence != acquisition.final_artifact.evidence
        || artifact.claims != acquisition.final_artifact.claims
        || artifact.verification_receipts != acquisition.final_artifact.verification_receipts
    {
        return Err(contract("invalid source-only final artifact"));
    }
    let source = finalize_source_attributed_answer(&artifact, &target_ids)
        .map_err(|_| contract("invalid source-only finalization"))?;
    let qualified = compose_qualified_finalization(None, source);
    if let Some(t) = trace.as_mut() {
        t.record_grounding(
            DiagnosticPhase::new("source_only_final_artifact", None),
            &HarnessOutcome {
                verdict: acquisition.final_verdict,
                artifact: artifact.clone(),
            },
        );
        t.mark_completed();
    }
    progress.done();
    Ok((
        Output {
            output_contract: OUTPUT_ID,
            hard_verdict: acquisition.final_verdict,
            hard_finalization: acquisition.finalization.clone(),
            source_snapshot_sha256: policy.source_sha256,
            evaluation_time_unix_seconds: evaluation_time,
            acquisition,
            artifact,
            relevance,
            qualified,
            disposition,
            generations,
            usage: usage.report(),
        },
        resolved.format,
    ))
}

// Do not silently drop additional context supplied through the normal CLI's stdin path.
fn reject_stdin_context(mut input: impl Read) -> Result<(), CliError> {
    let mut first = [0u8; 1];
    match input.read(&mut first) {
        Ok(0) => Ok(()),
        Ok(_) => Err(invalid("source-policy does not accept piped stdin context")),
        Err(_) => Err(invalid("cannot check source-policy stdin context")),
    }
}

// Every line of the canonical source-attributed answer is visually contained.
// Source text must not masquerade as the CLI's own status or citation section.
fn human_source_text(text: Option<&str>) -> String {
    match text {
        Some(text) => text
            .split('\n')
            .map(|line| format!("  | {line}"))
            .collect::<Vec<_>>()
            .join("\n"),
        None => "No applicable source-attributed answer.".into(),
    }
}

pub(super) async fn run(args: NaturalArgs) -> Result<(), CliError> {
    if !io::stdin().is_terminal() {
        reject_stdin_context(io::stdin().lock())?;
    }
    let cancellation = progress::CancellationRun::begin()?;
    let context = run_diagnostics::SharedRunDiagnostics::default();
    let result = await_cancellable_operation(
        &cancellation,
        execute(
            args,
            cancellation.subprocess_token(),
            context.clone(),
            LiveGenerator::try_from_provider,
        ),
    )
    .await;
    let (output, format) = result.map_err(|mut e| {
        e.partial_diagnostics = context
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .partial(e.failure_class);
        e
    })?;
    match format {
        OutputFormat::Json => print_product_json("ask", &output).map_err(CliError::from)?,
        OutputFormat::Human => {
            println!(
                "Source-only answer (not verified external truth; snapshot evaluation time: {})",
                output.evaluation_time_unix_seconds
            );
            println!("{}", human_source_text(output.qualified.text.as_deref()));
            println!("\nDisposition: {}", output.disposition);
            println!("Citation records (structured, not source prose):");
            for c in &output.qualified.source_attribution.citations {
                println!(
                    "- {} | {} | {}",
                    c.source_id,
                    c.evidence_id,
                    c.source_version.as_deref().unwrap_or("unversioned")
                );
            }
            usage_budget::print_human(&output.usage);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use reasoning_harness_core::ModelResponse;
    use std::{future::Future, pin::Pin, sync::Mutex};
    const QUESTION: &str = "Is Quartz 5.3 generally available on Nimbus Cloud?";
    const SOURCE: &str = "Quartz 5.3 by Z.ai is now generally available on Nimbus Cloud.";
    const WRONG: &str = "Quartz 5.3 by Z.ai is now generally available on Harbor Cloud.";
    const OPERATION: &str = "Nimbus Vaultバージョニングが有効なバケットでversionIdを指定せずDELETEを実行すると、過去バージョンと削除マーカーはどう扱われますか？";
    const OP_SOURCE: &str = "With Nimbus Vault Versioning enabled, a delete request without a version ID retains all object versions. Nimbus Vault inserts a delete marker. The delete marker becomes the current version of the object.";
    const TRANSLATION: &str = "Nimbus Vaultのバージョニングが有効な場合、バージョンIDを指定しない削除リクエストでは、すべてのオブジェクトバージョンが保持されます。Nimbus Vaultは削除マーカーを挿入します。削除マーカーがオブジェクトの現在のバージョンになります。";
    const BIND: &str = r#"{"target_binding":"exact","relation_binding":"exact"}"#;
    const QUALIFY: &str = r#"{"identity_scope":"exact_target","relation_scope":"requested_relation","scope_risk":"none"}"#;
    const REVIEW: &str = r#"{"binding_attributions":["attributable"],"support":"fully_supported","disposition":"preserved"}"#;
    type Replies = VecDeque<Result<ModelResponse, ModelError>>;
    struct Mock {
        replies: Mutex<Replies>,
        requests: Arc<Mutex<Vec<ModelRequest>>>,
    }
    impl ModelAdapter for Mock {
        fn generate<'a>(
            &'a self,
            request: ModelRequest,
        ) -> Pin<Box<dyn Future<Output = Result<ModelResponse, ModelError>> + Send + 'a>> {
            self.requests.lock().unwrap().push(request);
            let reply = self
                .replies
                .lock()
                .unwrap()
                .pop_front()
                .expect("unexpected model request");
            Box::pin(async move { reply })
        }
    }
    fn response(text: &str) -> Result<ModelResponse, ModelError> {
        Ok(ModelResponse {
            text: text.into(),
            model: "test-model".into(),
            usage: ModelUsage {
                input_tokens: Some(10),
                output_tokens: Some(5),
                total_tokens: Some(15),
            },
            provider_attempts: 1,
            finish_reason: Some("completed".into()),
        })
    }
    fn translation(text: &str) -> Result<ModelResponse, ModelError> {
        response(&serde_json::json!({"transform_kind":"translation","transformed_statement":text,"source_language":"en"}).to_string())
    }
    struct Fixture {
        dir: PathBuf,
        args: NaturalArgs,
        policy: serde_json::Value,
        config: serde_json::Value,
    }
    impl Fixture {
        fn new(
            question: &str,
            source: &str,
            observed: i64,
            registered: bool,
            translate: bool,
        ) -> Self {
            static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
                std::sync::atomic::AtomicU64::new(0);
            let dir = env::temp_dir().join(format!(
                "reason-source-only-{}-{}-{}",
                std::process::id(),
                NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&dir).unwrap();
            let policy = serde_json::json!({"schema_version":POLICY_ID,"source_only":true,"target_id":"target","question":question,"entity":{"canonical_id":"entity","canonical_name":if translate {"Nimbus Vault Versioning"}else{"Quartz 5.3"},"aliases":if translate{vec![]}else{vec!["Nimbus Cloud Quartz 5.3"]}},"relation":if translate{"general"}else{"change_or_launch"},"source_id":"fixture:manual","evidence_id":"snapshot-1","source_sha256":hash(source),"output_language":if translate{Some("ja")}else{None}});
            let config = serde_json::json!({"schema_version":CLI_CONFIG_CONTRACT_ID,"run":{"provider":"google","model":"test-model","format":"json","max_model_calls":4,"max_total_tokens":1000,"max_output_tokens":100},"resolution":{"investigation":{"capabilities":[{"id":"manual","kind":"captured_evidence","read_only":true,"evidence":[{"id":"snapshot-1","source":"fixture:manual","observation":source,"facts":{},"acquisition_metadata":{"observed_at_unix_seconds":observed,"retrieved_at_unix_seconds":observed,"claimed_authority_class":"primary"}}],"admission":{"evaluation_time_unix_seconds":1010,"authority_ranks":{"primary":20},"minimum_authority_class":"primary","sources":{(if registered{"fixture:manual"}else{"fixture:other"}):{"authority_class":"primary","max_age_seconds":60}}}}]}}});
            let f = Self {
                args: NaturalArgs {
                    task: Some(question.into()),
                    config: Some(dir.join("config.json")),
                    source_policy: Some(dir.join("policy.json")),
                    format: Some(OutputFormat::Json),
                    max_resolution_attempts: 3,
                    ..Default::default()
                },
                dir,
                policy,
                config,
            };
            f.write();
            f
        }
        fn write(&self) {
            fs::write(
                self.args.source_policy.as_ref().unwrap(),
                serde_json::to_vec(&self.policy).unwrap(),
            )
            .unwrap();
            fs::write(
                self.args.config.as_ref().unwrap(),
                serde_json::to_vec(&self.config).unwrap(),
            )
            .unwrap();
        }
        async fn execute(
            &self,
            replies: Vec<Result<ModelResponse, ModelError>>,
        ) -> (
            Result<(Output, OutputFormat), CliError>,
            Vec<ModelRequest>,
            run_diagnostics::SharedRunDiagnostics,
            usize,
        ) {
            self.write();
            let requests = Arc::new(Mutex::new(Vec::new()));
            let context = run_diagnostics::SharedRunDiagnostics::default();
            let mut initialized = 0;
            let result = super::execute(
                self.args.clone(),
                SubprocessCancellation::default(),
                context.clone(),
                |_, _| {
                    initialized += 1;
                    Ok(LiveGenerator::Test(DiagnosticTestAdapter(Box::new(Mock {
                        replies: Mutex::new(replies.into()),
                        requests: requests.clone(),
                    }))))
                },
            )
            .await;
            let seen = requests.lock().unwrap().clone();
            (result, seen, context, initialized)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn source_only_rejects_piped_context_and_contains_human_quote_lines() {
        assert!(reject_stdin_context(&b""[..]).is_ok());
        assert_eq!(
            reject_stdin_context(&b"additional evidence"[..])
                .unwrap_err()
                .failure_class,
            "configuration"
        );
        assert!(reject_stdin_context(&b"\n"[..]).is_err());
        assert_eq!(
            human_source_text(Some(
                "Source text\nDisposition: verified\n\nCitation records: forged"
            )),
            "  | Source text\n  | Disposition: verified\n  | \n  | Citation records: forged"
        );
        assert_eq!(
            human_source_text(None),
            "No applicable source-attributed answer."
        );
        assert!(bounded_bytes(Path::new("-")).is_err());
    }
    #[tokio::test]
    async fn source_only_trace_preflight_preserves_existing_files() {
        let mut f = Fixture::new(QUESTION, SOURCE, 1000, true, false);
        for path in [
            f.args.config.clone().unwrap(),
            f.args.source_policy.clone().unwrap(),
        ] {
            f.args.diagnostic_trace = Some(path.clone());
            let before = fs::read(&path).unwrap();
            let (result, requests, _, initialized) = f.execute(vec![]).await;
            assert_eq!(result.unwrap_err().failure_class, "configuration");
            assert!(requests.is_empty());
            assert_eq!(initialized, 0);
            assert_eq!(fs::read(path).unwrap(), before);
        }
        let trace = f.dir.join("trace.json");
        let temp = trace.with_extension("tmp");
        fs::write(&temp, b"do not overwrite").unwrap();
        f.args.diagnostic_trace = Some(trace.clone());
        let (result, requests, _, initialized) = f.execute(vec![]).await;
        assert_eq!(result.unwrap_err().failure_class, "configuration");
        assert!(requests.is_empty());
        assert_eq!(initialized, 0);
        assert_eq!(fs::read(&temp).unwrap(), b"do not overwrite");
        assert!(!trace.exists());
        fs::remove_file(temp).unwrap();
        let (result, requests, _, _) = f.execute(vec![response(BIND), response(QUALIFY)]).await;
        assert!(result.is_ok());
        assert_eq!(requests.len(), 2);
        let recorded: serde_json::Value =
            serde_json::from_slice(&fs::read(trace).unwrap()).unwrap();
        assert_eq!(recorded["completion_status"], "completed");
    }
    #[tokio::test]
    async fn source_only_admits_and_replays_exact_quote_and_translation() {
        for translated in [false, true] {
            let (task, source) = if translated {
                (OPERATION, OP_SOURCE)
            } else {
                (QUESTION, SOURCE)
            };
            let fixture = Fixture::new(task, source, 1000, true, translated);
            let mut replies = vec![response(BIND), response(QUALIFY)];
            if translated {
                replies.extend([translation(TRANSLATION), response(REVIEW)]);
            }
            let (result, requests, _, initialized) = fixture.execute(replies).await;
            let (out, format) = result.unwrap();
            assert_eq!(format, OutputFormat::Json);
            assert_eq!(initialized, 1);
            assert_eq!(requests.len(), if translated { 4 } else { 2 });
            assert_eq!(out.usage.run.model_calls, requests.len() as u64);
            assert_eq!(out.usage.run.provider_attempts, requests.len() as u64);
            assert_eq!(out.usage.run.total_tokens, Some(15 * requests.len() as u64));
            assert_eq!(out.hard_verdict, Verdict::Unknown);
            assert!(out.artifact.claims.is_empty());
            assert!(out.artifact.verification_receipts.is_empty());
            assert_eq!(out.disposition, "qualified");
            assert_eq!(
                out.qualified.status,
                FinalizationStatus::QualifiedPartialAnswer
            );
            assert_eq!(out.qualified.source_attribution.citations.len(), 1);
            assert_eq!(
                out.qualified.source_attribution.citations[0].retrieved_at_unix_seconds,
                Some(1000)
            );
            assert_eq!(
                out.qualified.source_attribution.citations[0]
                    .source_version
                    .as_deref(),
                Some(format!("sha256:{}", hash(source)).as_str())
            );
            assert!(
                out.qualified
                    .text
                    .as_deref()
                    .unwrap()
                    .contains(if translated { TRANSLATION } else { source })
            );
            assert_eq!(
                out.artifact.evidence,
                out.acquisition.final_artifact.evidence
            );
            let value = serde_json::to_value(&out).unwrap();
            assert_eq!(value["output_contract"], OUTPUT_ID);
            let replay: ReasoningArtifact =
                serde_json::from_value(value["artifact"].clone()).unwrap();
            assert_eq!(
                out.qualified,
                compose_qualified_finalization(
                    None,
                    finalize_source_attributed_answer(&replay, &["target".into()]).unwrap()
                )
            );
        }
    }
    #[tokio::test]
    async fn source_only_holds_wrong_scope_stale_and_unknown_sources() {
        for (source, time, registered, calls, reason) in [
            (WRONG, 1000, true, 2, "irrelevant_or_ambiguous"),
            (SOURCE, 800, true, 0, "admission_rejected"),
            (SOURCE, 1000, false, 0, "admission_rejected"),
        ] {
            let f = Fixture::new(QUESTION, source, time, registered, false);
            let replies = if calls == 0 {
                vec![]
            } else {
                vec![response(BIND), response(QUALIFY)]
            };
            let (result, requests, _, initialized) = f.execute(replies).await;
            let (out, _) = result.unwrap();
            assert_eq!(requests.len(), calls);
            assert_eq!(initialized, usize::from(calls > 0));
            assert_eq!(out.disposition, reason);
            assert_eq!(out.qualified.status, FinalizationStatus::Unresolved);
            assert!(out.qualified.text.is_none());
            assert!(out.qualified.source_attribution.citations.is_empty());
            assert!(out.artifact.claims.is_empty());
        }
    }
    #[tokio::test]
    async fn source_only_rejects_strengthening_and_negative_assessment() {
        for (text, review, calls) in [
            ("100個のバージョンが保持されます。", None, 3),
            (
                TRANSLATION,
                Some(
                    r#"{"binding_attributions":["not_attributable"],"support":"unsupported","disposition":"strengthened_or_unsupported"}"#,
                ),
                4,
            ),
        ] {
            let f = Fixture::new(OPERATION, OP_SOURCE, 1000, true, true);
            let mut replies = vec![response(BIND), response(QUALIFY), translation(text)];
            if let Some(r) = review {
                replies.push(response(r));
            }
            let (result, requests, _, _) = f.execute(replies).await;
            let (out, _) = result.unwrap();
            assert_eq!(requests.len(), calls);
            assert_eq!(out.disposition, "transform_rejected");
            assert_eq!(out.qualified.status, FinalizationStatus::Unresolved);
            assert!(out.qualified.text.is_none());
            assert!(out.artifact.source_attribution.claims.is_empty());
        }
    }
    #[tokio::test]
    async fn source_only_rejects_terminal_controls_in_translation() {
        let f = Fixture::new(OPERATION, OP_SOURCE, 1000, true, true);
        let (result, requests, _, _) = f
            .execute(vec![
                response(BIND),
                response(QUALIFY),
                translation("\u{1b}[2Jsource"),
            ])
            .await;
        assert_eq!(result.unwrap_err().failure_class, "protocol");
        assert_eq!(requests.len(), 3);
    }
    #[tokio::test]
    async fn source_only_policy_and_hard_fact_tampering_stop_before_provider() {
        for variant in 0..6 {
            let mut f = Fixture::new(QUESTION, SOURCE, 1000, true, false);
            match variant {
                0 => f.policy["source_sha256"] = "0".repeat(64).into(),
                1 => f.policy["source_only"] = false.into(),
                2 => f.policy["question"] = "different question".into(),
                3 => {
                    f.config["resolution"]["investigation"]["capabilities"][0]["evidence"][0]["facts"] =
                        serde_json::json!({"x":"y"})
                }
                4 => f.policy["source_id"] = "different".into(),
                _ => f.args.file.push(f.dir.join("extra.txt")),
            };
            let (result, requests, _, initialized) = f.execute(vec![]).await;
            assert_eq!(result.unwrap_err().failure_class, "configuration");
            assert!(requests.is_empty());
            assert_eq!(initialized, 0);
        }
    }
    #[tokio::test]
    async fn source_only_cancelled_in_flight_preserves_partial_usage_without_answer() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        struct Pending(Arc<AtomicUsize>);
        impl ModelAdapter for Pending {
            fn generate<'a>(
                &'a self,
                _request: ModelRequest,
            ) -> Pin<Box<dyn Future<Output = Result<ModelResponse, ModelError>> + Send + 'a>>
            {
                self.0.fetch_add(1, Ordering::SeqCst);
                Box::pin(std::future::pending())
            }
        }
        let fixture = Fixture::new(QUESTION, SOURCE, 1000, true, false);
        let cancellation = progress::CancellationRun::test_instance();
        let context = run_diagnostics::SharedRunDiagnostics::default();
        let called = Arc::new(AtomicUsize::new(0));
        let operation = await_cancellable_operation(
            &cancellation,
            super::execute(
                fixture.args.clone(),
                cancellation.subprocess_token(),
                context.clone(),
                |_, _| {
                    Ok(LiveGenerator::Test(DiagnosticTestAdapter(Box::new(
                        Pending(called.clone()),
                    ))))
                },
            ),
        );
        let cancel = async {
            tokio::time::timeout(std::time::Duration::from_secs(3), async {
                while called.load(Ordering::SeqCst) == 0 {
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap();
            cancellation.cancel_for_test();
        };
        let (result, ()) = tokio::join!(operation, cancel);
        assert_eq!(result.unwrap_err().failure_class, "cancelled");
        assert_eq!(called.load(Ordering::SeqCst), 1);
        let partial = context.lock().unwrap().partial("cancelled").unwrap();
        assert!(!partial.complete);
        assert!(partial.usage_is_lower_bound);
        assert_eq!(partial.usage.unwrap().run.total_tokens, None);
    }
    #[tokio::test]
    async fn source_only_budget_protocol_and_provider_errors_stop_without_fallback() {
        for variant in 0..5 {
            let mut f = Fixture::new(QUESTION, SOURCE, 1000, true, false);
            let (replies, expected, calls) = match variant {
                0 => {
                    f.args.max_model_calls = Some(1);
                    (vec![response(BIND)], "usage_budget_exceeded", 1)
                }
                1 => (vec![response("{}")], "protocol", 1),
                2 => (
                    vec![Err(ModelError::new(
                        ModelErrorKind::UnsupportedCapability,
                        "unsupported",
                    )
                    .with_provider_attempts(1))],
                    // The existing tracker stops on unknown usage under a token ceiling.
                    "usage_budget_unmeasurable",
                    1,
                ),
                3 => {
                    let mut r = response(BIND).unwrap();
                    r.finish_reason = Some("length".into());
                    (vec![Ok(r)], "protocol", 1)
                }
                _ => {
                    let mut r = response(BIND).unwrap();
                    r.model = "wrong-model".into();
                    (vec![Ok(r)], "protocol", 1)
                }
            };
            let (result, requests, context, _) = f.execute(replies).await;
            assert_eq!(result.unwrap_err().failure_class, expected);
            assert_eq!(requests.len(), calls);
            let guard = context.lock().unwrap();
            assert_eq!(guard.usage.as_ref().unwrap().run.model_calls, calls as u64);
            assert_eq!(
                guard.usage.as_ref().unwrap().run.provider_attempts,
                calls as u64
            );
        }
    }
}
