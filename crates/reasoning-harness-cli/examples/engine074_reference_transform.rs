//! Focused successor: replay exact observed requests, assess only two previously blocked translations.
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
    fs::OpenOptions,
    io::{self, Read, Write},
    process::ExitCode,
    time::{Duration, Instant},
};

const MODEL: &str = "gemini-3.5-flash-lite";
const TAG: &str = "eval-engine074-reference-transform-v2";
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    case: Case,
    prefix: Vec<Value>,
    expected_assessment: Option<Value>,
    prior_elapsed_ms: u64,
}

struct Client {
    live: Option<GoogleAdapter>,
    prefix: Vec<Value>,
    expected_assessment: Option<Value>,
    records: Vec<Value>,
    total_tokens: u64,
    output_tokens: u64,
}

impl Client {
    fn journal(&self, event: &str, record: &Value) -> Result<(), String> {
        if self.live.is_none() {
            return Ok(());
        }
        let path = env::var_os("ENGINE074_REFERENCE_STAGE_JOURNAL").ok_or("journal_missing")?;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|_| "journal_open")?;
        let bytes = serde_json::to_vec(&json!({"event":event,"record":record}))
            .map_err(|_| "journal_encode")?;
        file.write_all(&bytes)
            .and_then(|_| file.write_all(b"\n"))
            .and_then(|_| file.sync_data())
            .map_err(|_| "journal_write".into())
    }

    fn account(&mut self, response: &ModelResponse, ceiling: u64) -> Result<(), String> {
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
        if response.model != MODEL
            || response.provider_attempts != 1
            || response.finish_reason.as_deref() != Some("completed")
            || total < input.saturating_add(output)
            || output > ceiling
            || self.total_tokens > MAX_TOTAL
            || self.output_tokens > MAX_OUTPUT
        {
            return Err("provider_accounting_or_model_mismatch".into());
        }
        Ok(())
    }

    async fn stage(&mut self, name: &str, request: ModelRequest) -> Result<String, String> {
        validate_native_schema(name, &request)?;
        let bytes = serde_json::to_vec(&request).map_err(|_| "request_serialization")?;
        let ceiling = request.max_tokens.ok_or("missing_request_limit")? as u64;
        let index = self.records.len();
        if index >= MAX_CALLS
            || ceiling > u64::from(CALL_MAX)
            || bytes.len() > 16000
            || self.total_tokens + bytes.len() as u64 + ceiling + 1024 > MAX_TOTAL
            || self.output_tokens + ceiling > MAX_OUTPUT
        {
            return Err("prospective_budget".into());
        }
        let digest = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let mut record = json!({"stage":name,"request_sha256":digest,"request":request,"request_bytes":bytes.len()});
        if let Some(saved) = self.prefix.get(index).cloned() {
            for field in ["stage", "request_sha256", "request", "request_bytes"] {
                if saved.get(field) != record.get(field) {
                    return Err("replay_request_mismatch".into());
                }
            }
            if saved.get("failure").is_some() || saved.get("replayed").is_some() {
                return Err("replay_invalid".into());
            }
            let response: ModelResponse = serde_json::from_value(
                saved
                    .get("response")
                    .ok_or("replay_response_missing")?
                    .clone(),
            )
            .map_err(|_| "replay_response_invalid")?;
            self.account(&response, ceiling)?;
            record = saved;
            record["replayed"] = json!(true);
            self.journal("replay", &record)?;
            self.records.push(record);
            return Ok(response.text);
        }
        // Only the never-dispatched fourth stage of the two corrected candidate
        // arms may be new. No binding, qualification, or translation is re-sent.
        if name != "assessment" || index != 3 || self.prefix.len() != 3 {
            return Err("unexpected_new_stage".into());
        }
        if self.live.is_none() {
            let text = json!({"binding_attributions":["attributable"],"support":"fully_supported","disposition":"preserved"});
            record["scripted"] = text.clone();
            self.records.push(record);
            return Ok(text.to_string());
        }
        if self.expected_assessment.as_ref() != Some(&record) {
            return Err("assessment_request_pin_mismatch".into());
        }
        self.journal("dispatch", &record)?;
        let started = Instant::now();
        let adapter = self.live.as_ref().ok_or("provider_missing")?;
        let response =
            match tokio::time::timeout(Duration::from_secs(360), adapter.generate(request)).await {
                Ok(Ok(response)) => response,
                Ok(Err(error)) => {
                    record["failure"] = json!(format!("{:?}", error.kind));
                    self.journal("failure", &record)?;
                    self.records.push(record);
                    return Err("provider_failure".into());
                }
                Err(_) => {
                    record["failure"] = json!("timeout");
                    self.journal("failure", &record)?;
                    self.records.push(record);
                    return Err("provider_timeout".into());
                }
            };
        record["response"] = json!(response);
        record["elapsed_ms"] = json!(started.elapsed().as_millis());
        self.journal("response", &record)?;
        self.records.push(record);
        self.account(&response, ceiling)?;
        Ok(response.text)
    }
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
    if args.len() != 1 || !matches!(args[0].as_str(), "offline" | "live") {
        return ExitCode::FAILURE;
    }
    let live = args[0] == "live";
    if live
        && (env::var("GITHUB_ACTIONS").as_deref() != Ok("true")
            || env::var("GITHUB_REF_NAME").as_deref() != Ok(TAG)
            || env::var("GITHUB_RUN_ATTEMPT").as_deref() != Ok("1")
            || env::var("ENGINE074_REFERENCE_ADMITTED").as_deref() != Ok("1")
            || env::var("REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS").as_deref() != Ok("30000")
            || env::var_os("REASON_GOOGLE_SHARED_PACER_PATH").is_none()
            || env::var_os("REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH").is_none()
            || env::var_os("ENGINE074_REFERENCE_STAGE_JOURNAL").is_none())
    {
        return ExitCode::FAILURE;
    }
    let mut raw = String::new();
    if io::stdin().take(256_000).read_to_string(&mut raw).is_err() {
        return ExitCode::FAILURE;
    }
    let Ok(input) = serde_json::from_str::<Input>(&raw) else {
        return ExitCode::FAILURE;
    };
    let targeted = matches!(input.case.id.as_str(), "L3-06" | "L3-07");
    let expected_len = if targeted { 3 } else { 2 };
    if input.prefix.len() != expected_len
        || input.prior_elapsed_ms >= 2700000
        || (live && (!targeted || input.expected_assessment.is_none()))
        || (!live && input.expected_assessment.is_some())
    {
        return ExitCode::FAILURE;
    }
    let adapter = if live {
        match GoogleAdapter::from_env(MODEL) {
            Ok(mut adapter) => {
                adapter.set_single_attempt(true);
                Some(adapter)
            }
            Err(_) => return ExitCode::FAILURE,
        }
    } else {
        None
    };
    let mut client = Client {
        live: adapter,
        prefix: input.prefix,
        expected_assessment: input.expected_assessment,
        records: vec![],
        total_tokens: 0,
        output_tokens: 0,
    };
    let started = Instant::now();
    let result = tokio::time::timeout(
        Duration::from_millis(2700000 - input.prior_elapsed_ms),
        observe(&input.case, &mut client),
    )
    .await
    .unwrap_or_else(|_| Err("arm_timeout".into()));
    let result = result.and_then(|value| {
        let required = if targeted { 4 } else { 2 };
        if client.records.len() != required {
            return Err("stage_coverage".into());
        }
        Ok(value)
    });
    let (observation, failure) = match result {
        Ok(v) => (Some(v), None),
        Err(e) => (None, Some(e)),
    };
    println!(
        "{}",
        json!({"id":input.case.id,"mode":args[0],"observation":observation,"failure":failure,"stages":client.records,"total_tokens":client.total_tokens,"output_tokens":client.output_tokens,"elapsed_ms":started.elapsed().as_millis()})
    );
    if failure.is_some() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
