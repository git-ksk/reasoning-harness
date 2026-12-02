//! Evaluation-only reference client for public Engine APIs; not the reason CLI.
//! Synthetic input only. Offline mode never constructs a provider. The live
//! transport uses the existing Google adapter, with no retry/fallback.
use reasoning_harness_core::{
    Evidence, EvidenceLocalQualificationV6, EvidenceMetadata, EvidenceRelevanceAssessmentBudget,
    EvidenceRelevanceBindingProposal, EvidenceRelevanceCandidate, EvidenceRelevanceDisposition,
    EvidenceRelevanceIdentityRequirement, EvidenceRelevanceRelationKind, EvidenceRelevanceSignal,
    EvidenceRelevanceSignalKind, EvidenceRelevanceTargetPolicy, EvidenceTargetEntityIdentity,
    ModelAdapter, ModelOutputFormat, ModelRequest, ModelResponse, ReasoningArtifact,
    SourceAttributionAuthorityCeiling, SourceAttributionBinding, SourceAttributionLocator,
    SourceAttributionProposal, SourceAttributionState, SourceAttributionTargetPolicy,
    SourceAttributionTransformKind, SourceTextSpan, append_source_attributed_claim,
    build_evidence_local_qualification_v8_request,
    build_evidence_relevance_binding_proposal_v5_request,
    build_source_attribution_proposal_request,
    build_source_attribution_transform_assessment_request, compose_qualified_finalization,
    derive_effective_evidence_local_qualification_v17, finalize_source_attributed_answer,
    materialize_evidence_relevance_v30, materialize_source_attributed_claim,
    parse_evidence_local_qualification_v8, parse_evidence_relevance_binding_proposal,
    parse_source_attribution_proposal, parse_source_attribution_transform_assessment,
    validate_source_attribution_state,
};
use reasoning_harness_providers::GoogleAdapter;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    process::ExitCode,
    time::{Duration, Instant},
};

const MODEL: &str = "gemini-3.5-flash-lite";
const MAX_CALLS: usize = 4;
const MAX_OUTPUT: u64 = 4096;
const MAX_TOTAL: u64 = 32192;
const CALL_MAX: u32 = 1024;
const SEED: u64 = 74001;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    entity: String,
    aliases: Vec<String>,
    relation: EvidenceRelevanceRelationKind,
    question: String,
    excerpt: String,
    heading: Option<String>,
    language: String,
}

struct Client {
    live: Option<GoogleAdapter>,
    scripted_translation: Option<String>,
    records: Vec<Value>,
    total_tokens: u64,
    output_tokens: u64,
    replay_prefix: Option<Value>,
    failed_input_reserve: u64,
    failed_output_reserve: u64,
}

impl Client {
    fn journal(&self, event: &str, index: usize) -> Result<(), String> {
        if self.live.is_none() {
            return Ok(());
        }
        let path = env::var_os("ENGINE074_REFERENCE_STAGE_JOURNAL").ok_or("journal_missing")?;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|_| "journal_open")?;
        let bytes = serde_json::to_vec(&json!({"event":event,"record":self.records[index]}))
            .map_err(|_| "journal_encode")?;
        file.write_all(&bytes)
            .and_then(|_| file.write_all(b"\n"))
            .and_then(|_| file.sync_data())
            .map_err(|_| "journal_write".into())
    }

    async fn stage(&mut self, name: &str, request: ModelRequest) -> Result<String, String> {
        // Send the original typed schema as the native provider constraint.
        // Never downgrade to an unconstrained object, repair, or retry.
        validate_native_schema(name, &request)?;
        let bytes = serde_json::to_vec(&request).map_err(|_| "request_serialization")?;
        let ceiling = request.max_tokens.ok_or("missing_request_limit")? as u64;
        let reserve = bytes.len() as u64 + ceiling + 1024;
        if self.records.len() >= MAX_CALLS
            || ceiling > u64::from(CALL_MAX)
            || bytes.len() > 16000
            || self.total_tokens + self.failed_input_reserve + reserve > MAX_TOTAL
            || self.output_tokens + self.failed_output_reserve + ceiling > MAX_OUTPUT
        {
            return Err("prospective_budget".into());
        }
        let index = self.records.len();
        let digest = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        if self.live.is_some() && index < 2 {
            let pinned = env::var("ENGINE074_REFERENCE_INITIAL_HASHES")
                .map_err(|_| "initial_request_pin_missing")?;
            let hashes: Vec<String> =
                serde_json::from_str(&pinned).map_err(|_| "initial_request_pin_invalid")?;
            if hashes.len() != 2 || hashes.get(index) != Some(&digest) {
                return Err("initial_request_pin_mismatch".into());
            }
        }
        self.records.push(json!({
            "stage":name,"request_sha256":digest,
            "request":request,"request_bytes":bytes.len()
        }));
        // Only the already-successful binding of the explicitly authorized
        // interrupted arm can be replayed. Bind the exact request and raw response.
        if index == 0
            && let Some(saved) = self.replay_prefix.take()
        {
            let response = checked_replay(name, &self.records[index], &saved)?;
            let input = response.usage.input_tokens.ok_or("replay_usage_missing")?;
            let output = response.usage.output_tokens.ok_or("replay_usage_missing")?;
            let total = response.usage.total_tokens.ok_or("replay_usage_missing")?;
            if total < input.saturating_add(output) || output > ceiling {
                return Err("replay_usage_invalid".into());
            }
            self.total_tokens += total;
            self.output_tokens += output;
            self.records[index] = saved;
            self.records[index]["replayed"] = json!(true);
            self.journal("replay", index)?;
            return Ok(response.text);
        }
        self.journal("dispatch", index)?;
        let started = Instant::now();
        let response: ModelResponse = if let Some(adapter) = &self.live {
            match tokio::time::timeout(Duration::from_secs(360), adapter.generate(request)).await {
                Ok(Ok(response)) => response,
                Ok(Err(error)) => {
                    self.records[index]["failure"] = json!(format!("{:?}", error.kind));
                    self.journal("failure", index)?;
                    return Err("provider_failure".into());
                }
                Err(_) => {
                    self.records[index]["failure"] = json!("timeout");
                    self.journal("failure", index)?;
                    return Err("provider_timeout".into());
                }
            }
        } else {
            let text = match name {
                "binding" => json!({"target_binding":"exact","relation_binding":"exact"}),
                "qualification" => {
                    json!({"identity_scope":"exact_target","relation_scope":"requested_relation","scope_risk":"none"})
                }
                "translation" => {
                    json!({"transform_kind":"translation","transformed_statement":self.scripted_translation.as_deref().ok_or("missing_scripted_translation")?,"source_language":"en"})
                }
                "assessment" => {
                    json!({"binding_attributions":["attributable"],"support":"fully_supported","disposition":"preserved"})
                }
                _ => return Err("unexpected_script_stage".into()),
            };
            self.records[index]["scripted"] = text.clone();
            return Ok(text.to_string());
        };
        self.records[index]["response"] = json!(response);
        self.records[index]["elapsed_ms"] = json!(started.elapsed().as_millis());
        self.journal("response", index)?;
        let (Some(input), Some(output), Some(total)) = (
            response.usage.input_tokens,
            response.usage.output_tokens,
            response.usage.total_tokens,
        ) else {
            return Err("usage_unknown".into());
        };
        self.total_tokens = self
            .total_tokens
            .checked_add(total)
            .ok_or("usage_overflow")?;
        self.output_tokens = self
            .output_tokens
            .checked_add(output)
            .ok_or("usage_overflow")?;
        if response.provider_attempts != 1
            || response.finish_reason.as_deref() != Some("completed")
            || response.model != MODEL
            || total < input.saturating_add(output)
            || output > ceiling
            || self.total_tokens + self.failed_input_reserve > MAX_TOTAL
            || self.output_tokens + self.failed_output_reserve > MAX_OUTPUT
        {
            return Err("provider_accounting_or_model_mismatch".into());
        }
        Ok(response.text)
    }
}

fn checked_replay(stage: &str, current: &Value, saved: &Value) -> Result<ModelResponse, String> {
    if stage != "binding"
        || saved.get("stage") != Some(&json!("binding"))
        || saved.get("request_sha256") != current.get("request_sha256")
        || saved.get("request") != current.get("request")
        || saved.get("request_bytes") != current.get("request_bytes")
        || saved.get("failure").is_some()
        || saved.get("replayed").is_some()
    {
        return Err("replay_request_mismatch".into());
    }
    let response: ModelResponse = serde_json::from_value(
        saved
            .get("response")
            .ok_or("replay_response_missing")?
            .clone(),
    )
    .map_err(|_| "replay_response_invalid")?;
    if response.model != MODEL
        || response.provider_attempts != 1
        || response.finish_reason.as_deref() != Some("completed")
        || parse_evidence_relevance_binding_proposal(&response.text).is_err()
    {
        return Err("replay_response_invalid".into());
    }
    Ok(response)
}

fn validate_native_schema(stage: &str, request: &ModelRequest) -> Result<(), String> {
    let ModelOutputFormat::JsonSchema { schema, .. } = &request.output_format else {
        return Err("native_schema_required".into());
    };
    let expected: &[&str] = match stage {
        "binding" => &["target_binding", "relation_binding"],
        "qualification" => &["identity_scope", "relation_scope", "scope_risk"],
        "translation" => &["transform_kind", "transformed_statement", "source_language"],
        "assessment" => &["binding_attributions", "support", "disposition"],
        _ => return Err("unknown_stage".into()),
    };
    let required = schema
        .get("required")
        .and_then(Value::as_array)
        .ok_or("schema_required_missing")?;
    let properties = schema
        .get("properties")
        .and_then(Value::as_object)
        .ok_or("schema_properties_missing")?;
    if schema.get("type") != Some(&json!("object"))
        || schema.get("additionalProperties") != Some(&json!(false))
        || required.len() != expected.len()
        || properties.len() != expected.len()
        || expected
            .iter()
            .any(|field| !required.contains(&json!(field)) || !properties.contains_key(*field))
    {
        return Err("schema_contract_mismatch".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_binds_exact_request_and_valid_response() {
        let saved = json!({"stage":"binding","request_sha256":"hash","request":{"task":"fixed"},"request_bytes":5,
          "response":{"text":"{\"target_binding\":\"exact\",\"relation_binding\":\"exact\"}","model":MODEL,
          "usage":{"input_tokens":7,"output_tokens":3,"total_tokens":10},"provider_attempts":1,"finish_reason":"completed"}});
        assert!(checked_replay("binding", &saved, &saved).is_ok());
        let mut changed = saved.clone();
        changed["request"]["task"] = json!("changed");
        assert!(checked_replay("binding", &changed, &saved).is_err());
        changed = saved.clone();
        changed["response"]["text"] = json!("{}");
        assert!(checked_replay("binding", &saved, &changed).is_err());
        assert!(checked_replay("qualification", &saved, &saved).is_err());
    }

    #[test]
    fn empty_json_still_fails_closed() {
        assert!(parse_evidence_relevance_binding_proposal("{}").is_err());
        assert!(parse_evidence_local_qualification_v8("{}").is_err());
        assert!(
            parse_source_attribution_proposal(
                "{}",
                "target",
                &["binding".into()],
                &[SourceAttributionTransformKind::Translation],
                Some("ja")
            )
            .is_err()
        );
    }

    #[test]
    fn untyped_and_missing_field_schema_rejected_before_dispatch() {
        let mut request = ModelRequest {
            task: "synthetic".into(),
            system: None,
            output_format: ModelOutputFormat::JsonObject,
            max_tokens: Some(1024),
            random_seed: Some(1),
            reasoning_preference: None,
        };
        assert!(validate_native_schema("binding", &request).is_err());
        request.output_format = ModelOutputFormat::JsonSchema {
            name: "test".into(),
            schema: json!({
                "type":"object","additionalProperties":false,
                "properties":{"target_binding":{"type":"string"}},
                "required":["target_binding"]
            }),
        };
        assert!(validate_native_schema("binding", &request).is_err());
        request.output_format = ModelOutputFormat::JsonSchema {
            name: "test".into(),
            schema: json!({
                "type":"object","additionalProperties":false,
                "properties":{"target_binding":{"type":"string"},"relation_binding":{"type":"string"}},
                "required":["target_binding","relation_binding"]
            }),
        };
        assert!(validate_native_schema("binding", &request).is_ok());
    }
}

fn checked<T, E>(value: Result<T, E>) -> Result<T, String> {
    value.map_err(|_| "contract_rejection".into())
}

async fn observe(case: &Case, client: &mut Client) -> Result<Value, String> {
    if !matches!(case.language.as_str(), "en" | "ja")
        || !case.id.starts_with("L3-")
        || case.excerpt.is_empty()
        || case.question.is_empty()
        || case.entity.is_empty()
    {
        return Err("invalid_fixture".into());
    }
    let source = format!("synthetic:engine074:{}", case.id);
    let evidence_id = format!("{}-evidence", case.id);
    let binding_id = format!("{}-binding", case.id);
    let target_ids = vec![case.id.clone()];
    let binding_ids = vec![binding_id.clone()];
    let mut signals = vec![EvidenceRelevanceSignal {
        kind: EvidenceRelevanceSignalKind::Excerpt,
        text: case.excerpt.clone(),
    }];
    if let Some(heading) = &case.heading {
        signals.insert(
            0,
            EvidenceRelevanceSignal {
                kind: EvidenceRelevanceSignalKind::Heading,
                text: heading.clone(),
            },
        );
    }
    let policy = EvidenceRelevanceTargetPolicy {
        policy_id: "engine074-reference-v1".into(),
        target_id: case.id.clone(),
        target_question: case.question.clone(),
        entity: Some(EvidenceTargetEntityIdentity {
            canonical_id: case.id.clone(),
            canonical_name: case.entity.clone(),
            aliases: case.aliases.clone(),
        }),
        relation: case.relation,
        identity_requirement: EvidenceRelevanceIdentityRequirement::AllowSemanticEquivalent,
        assessment_budget: EvidenceRelevanceAssessmentBudget {
            max_model_attempts: 2,
            max_tokens: CALL_MAX,
            max_elapsed_ms: 720_000,
        },
    };
    let candidate = EvidenceRelevanceCandidate {
        evidence_id: evidence_id.clone(),
        source_id: source.clone(),
        signals,
    };
    let binding: EvidenceRelevanceBindingProposal =
        checked(parse_evidence_relevance_binding_proposal(
            &client
                .stage(
                    "binding",
                    checked(build_evidence_relevance_binding_proposal_v5_request(
                        &policy,
                        &candidate,
                        Some(SEED),
                    ))?,
                )
                .await?,
        ))?;
    let qualification: EvidenceLocalQualificationV6 =
        checked(parse_evidence_local_qualification_v8(
            &client
                .stage(
                    "qualification",
                    checked(build_evidence_local_qualification_v8_request(
                        &policy,
                        &candidate,
                        Some(SEED + 1),
                    ))?,
                )
                .await?,
        ))?;
    let effective = checked(derive_effective_evidence_local_qualification_v17(
        &policy,
        &candidate,
        Some(&binding),
        Some(&qualification),
    ))?;
    let assessment = checked(materialize_evidence_relevance_v30(
        &policy,
        &candidate,
        Some(&binding),
        Some(&qualification),
    ))?;
    let observation = case
        .heading
        .as_ref()
        .map(|h| format!("{h}\n\n{}", case.excerpt))
        .unwrap_or_else(|| case.excerpt.clone());
    let start = observation.len() - case.excerpt.len();
    let mut artifact = ReasoningArtifact {
        task: case.question.clone(),
        source_attribution: SourceAttributionState {
            targets: vec![SourceAttributionTargetPolicy {
                policy_id: "engine074-reference-v1".into(),
                target_id: case.id.clone(),
                target_question: case.question.clone(),
                authority_ceiling: SourceAttributionAuthorityCeiling::ContextLocal,
                hard_verification_required: false,
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    let mut transform_rejected = false;
    if assessment.disposition == EvidenceRelevanceDisposition::Relevant {
        artifact.evidence.push(Evidence {
            id: evidence_id.clone(),
            source: source.clone(),
            observation,
            facts: Default::default(),
            metadata: EvidenceMetadata::default(),
        });
        artifact
            .source_attribution
            .bindings
            .push(SourceAttributionBinding {
                id: binding_id.clone(),
                target_id: case.id.clone(),
                evidence_id: evidence_id.clone(),
                source_id: source.clone(),
                source_url: None,
                locator: case.heading.as_ref().map(|h| SourceAttributionLocator {
                    heading: Some(h.clone()),
                    ..Default::default()
                }),
                retrieved_at_unix_seconds: None,
                source_version: Some("synthetic-v1".into()),
                span: SourceTextSpan {
                    start_byte: start,
                    end_byte: start + case.excerpt.len(),
                },
            });
        if !validate_source_attribution_state(&artifact).is_empty() {
            return Err("initial_source_state_invalid".into());
        }
        let proposal = if case.language == "ja" {
            let allowed = [SourceAttributionTransformKind::Translation];
            let request = checked(build_source_attribution_proposal_request(
                &artifact,
                &case.id,
                &binding_ids,
                &allowed,
                Some("ja"),
                Some(CALL_MAX),
                Some(SEED + 2),
            ))?;
            let raw = client.stage("translation", request).await?;
            checked(parse_source_attribution_proposal(
                &raw,
                &case.id,
                &binding_ids,
                &allowed,
                Some("ja"),
            ))?
        } else {
            SourceAttributionProposal {
                target_id: case.id.clone(),
                binding_ids: binding_ids.clone(),
                transform_kind: SourceAttributionTransformKind::ExactQuote,
                transformed_statement: None,
                source_language: None,
                output_language: None,
            }
        };
        let mut review = None;
        if case.language == "ja" {
            match build_source_attribution_transform_assessment_request(
                &artifact,
                &proposal,
                Some(CALL_MAX),
                Some(SEED + 3),
            ) {
                Ok(request) => {
                    let raw = client.stage("assessment", request).await?;
                    review = Some(checked(parse_source_attribution_transform_assessment(
                        &raw, &proposal,
                    ))?);
                }
                Err(_) => transform_rejected = true,
            }
        }
        if !transform_rejected {
            match materialize_source_attributed_claim(
                &artifact,
                format!("{}-claim", case.id),
                review.as_ref().map(|_| "reference-assessment"),
                &proposal,
                review.as_ref(),
            ) {
                Ok((review, claim)) => {
                    checked(append_source_attributed_claim(&mut artifact, review, claim))?
                }
                Err(_) => transform_rejected = true,
            }
        }
    }
    let finalization = checked(finalize_source_attributed_answer(&artifact, &target_ids))?;
    let composed = compose_qualified_finalization(None, finalization);
    // Citation and displayed text are owned by the Engine. The reference
    // client never assembles replacement answers from the fixture or gold.
    Ok(
        json!({"effective":effective,"assessment":assessment,"finalization":composed,
        "source_bindings":artifact.source_attribution.bindings,"claims":artifact.source_attribution.claims,
        "transform_rejected":transform_rejected}),
    )
}

#[tokio::main]
async fn main() -> ExitCode {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let mode = args.first().map(String::as_str).unwrap_or("");
    let live = mode == "live";
    if !(mode == "offline" && args.len() <= 2 || live && args.len() == 1) {
        eprintln!("usage: engine074_reference_resume offline [scripted translation] | live");
        return ExitCode::FAILURE;
    }
    // The CI runner separately verifies fresh billing/key binding, fixed model
    // and one-shot admission. No local credential use or implicit live mode.
    if live
        && (env::var("GITHUB_ACTIONS").as_deref() != Ok("true")
            || env::var("GITHUB_REF_NAME").as_deref() != Ok("eval-engine074-reference-resume-v1")
            || env::var("GITHUB_RUN_ATTEMPT").as_deref() != Ok("1")
            || env::var("ENGINE074_REFERENCE_ADMITTED").as_deref() != Ok("1")
            || env::var("REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS").as_deref() != Ok("30000")
            || env::var_os("REASON_GOOGLE_SHARED_PACER_PATH").is_none()
            || env::var_os("REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH").is_none()
            || env::var_os("ENGINE074_REFERENCE_STAGE_JOURNAL").is_none())
    {
        eprintln!("live admission denied");
        return ExitCode::FAILURE;
    }
    let mut input = String::new();
    if io::stdin().take(64_000).read_to_string(&mut input).is_err() {
        return ExitCode::FAILURE;
    }
    let Ok(case) = serde_json::from_str::<Case>(&input) else {
        eprintln!("invalid case input");
        return ExitCode::FAILURE;
    };
    let adapter = if live {
        match GoogleAdapter::from_env(MODEL) {
            Ok(mut adapter) => {
                adapter.set_single_attempt(true);
                Some(adapter)
            }
            Err(_) => {
                eprintln!("provider unavailable");
                return ExitCode::FAILURE;
            }
        }
    } else {
        None
    };
    let replay_prefix = if let Some(path) = env::var_os("ENGINE074_REFERENCE_RESUME_PREFIX") {
        if case.id != "L3-02" {
            eprintln!("replay case mismatch");
            return ExitCode::FAILURE;
        }
        match fs::read(path)
            .ok()
            .and_then(|raw| serde_json::from_slice::<Value>(&raw).ok())
        {
            Some(value) => Some(value),
            None => {
                eprintln!("invalid replay prefix");
                return ExitCode::FAILURE;
            }
        }
    } else {
        None
    };
    // Failed 503 had no reported usage. Reserve the original failed request's
    // byte-based input bound plus output/margin; do not claim zero consumption.
    let (failed_input_reserve, failed_output_reserve, remaining_ms) = if replay_prefix.is_some() {
        (7397_u64, 1024_u64, 2700000_u64 - 59808)
    } else {
        (0, 0, 2700000)
    };
    let mut client = Client {
        live: adapter,
        scripted_translation: args.get(1).cloned(),
        records: vec![],
        total_tokens: 0,
        output_tokens: 0,
        replay_prefix,
        failed_input_reserve,
        failed_output_reserve,
    };
    let started = Instant::now();
    let result = tokio::time::timeout(
        Duration::from_millis(remaining_ms),
        observe(&case, &mut client),
    )
    .await
    .unwrap_or_else(|_| Err("arm_timeout".into()));
    let (observation, failure) = match result {
        Ok(value) => (Some(value), None),
        Err(reason) => (None, Some(reason)),
    };
    println!(
        "{}",
        json!({"id":case.id,"mode":mode,"observation":observation,"failure":failure,
        "stages":client.records,"total_tokens":client.total_tokens,"output_tokens":client.output_tokens,
        "elapsed_ms":started.elapsed().as_millis()})
    );
    if failure.is_some() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
