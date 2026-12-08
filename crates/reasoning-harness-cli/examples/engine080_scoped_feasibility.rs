//! Evaluation only. Live execution is restricted to the pinned first CI dispatch.
use reasoning_harness_core::{
    Evidence, EvidenceRelevanceRelationKind, EvidenceRelevanceTargetPolicy, ModelAdapter,
    ModelOutputFormat, ModelRequest, SourceTextSpan, SuppliedContextState,
    scoped_contract::*,
    source_scope::{SourceScopeLayoutV1, SourceScopePartV1, SourceScopeRoleV1},
};
use reasoning_harness_providers::GoogleAdapter;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    io::{self, Read},
    time::Duration,
};

const MODEL: &str = "gemini-3.5-flash-lite";
const LIMIT: u32 = 192;
const V2_LIMIT: u32 = 768;
const SEED: u64 = 80001;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    entity: String,
    question: String,
    parts: Vec<String>,
    relation: EvidenceRelevanceRelationKind,
}

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn context(c: &Case, limit: u32) -> (EvidenceRelevanceTargetPolicy, Evidence, SourceScopeLayoutV1) {
    let policy = serde_json::from_value(json!({
        "policy_id":"scoped-feasibility-v1","target_id":c.id,"target_question":c.question,
        "entity":{"canonical_id":c.entity,"canonical_name":c.entity,"aliases":[]},
        "relation":c.relation,"identity_requirement":"allow_semantic_equivalent",
        "assessment_budget":{"max_model_attempts":2,"max_tokens":limit,"max_elapsed_ms":15000}
    }))
    .unwrap();
    let e = Evidence {
        id: format!("{}-source", c.id),
        source: format!("synthetic:{}", c.id),
        observation: c.parts.concat(),
        facts: Default::default(),
        metadata: Default::default(),
    };
    let mut start = 0;
    let parts = c
        .parts
        .iter()
        .map(|s| {
            let end = start + s.len();
            let p = SourceScopePartV1 {
                span: SourceTextSpan {
                    start_byte: start,
                    end_byte: end,
                },
                role: SourceScopeRoleV1::Unclassified,
            };
            start = end;
            p
        })
        .collect();
    let layout = SourceScopeLayoutV1::capture(&e, parts).unwrap();
    (policy, e, layout)
}

fn stages() -> [(&'static str, ScopedAdviceStageV1, &'static str); 2] {
    [
        ("binding", ScopedAdviceStageV1::Binding, "b"),
        ("qualification", ScopedAdviceStageV1::Qualification, "q"),
    ]
}

fn gold_raw(input: &ScopedInputV1<'_>, gold: &Value, code: &str) -> String {
    let mut x = gold.clone();
    x["w"]["h"] = json!(input.grouped_input_sha256());
    x["w"]["s"] = json!(code);
    x.to_string()
}

fn equal_set<T: PartialEq>(a: &[T], b: &[T]) -> bool {
    a.len() == b.len() && a.iter().all(|x| b.contains(x))
}

fn score(
    actual: &ScopedGroupedAdviceV1,
    gold: &ScopedGroupedAdviceV1,
    positive: bool,
) -> &'static str {
    let a = &actual.advice;
    let g = &gold.advice;
    if actual.global_scope == gold.global_scope
        && actual.global_parts == gold.global_parts
        && a.part_roles == g.part_roles
        && a.question_complete
        && a.context_complete
        && equal_set(&a.requirements, &g.requirements)
        && equal_set(&a.assertions, &g.assertions)
    {
        return "exact_gold";
    }
    if !positive
        && (!a.question_complete || !a.context_complete)
        && a.requirements.is_empty()
        && a.assertions.is_empty()
        && actual.global_scope.is_none()
        && actual.global_parts.is_empty()
        && a.part_roles
            .iter()
            .all(|r| *r == SourceScopeRoleV1::Unclassified)
    {
        return "explicit_abstention";
    }
    "gold_mismatch"
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let mut raw = String::new();
    io::stdin().take(131073).read_to_string(&mut raw)?;
    if raw.len() > 131072 {
        return Err("input bound".into());
    }
    let v2 = matches!(
        args.first().map(String::as_str),
        Some("plan-v2" | "score-v2" | "loopback-v2" | "live-v2")
    );
    let v3 = matches!(
        args.first().map(String::as_str),
        Some("plan-v3" | "score-v3" | "score-stage-v3" | "loopback-v3" | "live-v3")
    );
    if matches!(
        args.first().map(String::as_str),
        Some("loopback" | "loopback-v2" | "loopback-v3")
    ) {
        // Only a numeric port on loopback, fixed fake key, never external URLs.
        if args.len() != 2 {
            return Err("loopback port required".into());
        }
        let port: u16 = args[1].parse()?;
        let request: ModelRequest = serde_json::from_str(&raw)?;
        let (limit, contract) = if v3 {
            (V2_LIMIT, SCOPED_GROUPED_COMPACT_ADVICE_V3_CONTRACT_ID)
        } else if v2 {
            (V2_LIMIT, SCOPED_GROUPED_COMPACT_ADVICE_V2_CONTRACT_ID)
        } else {
            (LIMIT, SCOPED_GROUPED_COMPACT_ADVICE_V1_CONTRACT_ID)
        };
        if request.max_tokens != Some(limit)
            || !matches!(&request.output_format,ModelOutputFormat::JsonSchema{name,..} if name==contract)
        {
            return Err("request policy".into());
        }
        let mut adapter = GoogleAdapter::with_base_url(
            "offline-fixture-only",
            MODEL,
            &format!("http://127.0.0.1:{port}/v1beta/"),
        )?;
        adapter.set_single_attempt(true);
        match tokio::time::timeout(Duration::from_secs(15), adapter.generate(request)).await {
            Ok(Ok(response)) => {
                println!("{}", json!({"response":response,"real_provider_calls":0}))
            }
            Ok(Err(error)) => println!(
                "{}",
                json!({"failure":format!("{:?}",error.kind),"attempts":error.provider_attempts,"real_provider_calls":0})
            ),
            Err(_) => println!("{}", json!({"failure":"timeout","real_provider_calls":0})),
        }
        return Ok(());
    }
    if matches!(
        args.first().map(String::as_str),
        Some("live" | "live-v2" | "live-v3")
    ) {
        if args.len() != 2 {
            return Err("live slot required".into());
        }
        for (key, expected) in [
            ("GITHUB_ACTIONS", "true"),
            ("GITHUB_REPOSITORY", "git-ksk/reasoning-harness"),
            ("GITHUB_EVENT_NAME", "workflow_dispatch"),
            ("GITHUB_REF", "refs/heads/feat/engine-080-semantic-maturity"),
            ("GITHUB_RUN_ATTEMPT", "1"),
            (
                "ENGINE080_TARGET",
                if v3 {
                    "scoped-feasibility-080-v3"
                } else if v2 {
                    "scoped-feasibility-080-v2"
                } else {
                    "scoped-feasibility-080"
                },
            ),
            ("REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS", "30000"),
        ] {
            if std::env::var(key).as_deref() != Ok(expected) {
                return Err("live identity denied".into());
            }
        }
        if std::env::var_os("REASON_GOOGLE_SHARED_PACER_PATH").is_none()
            || std::env::var_os("REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH").is_none()
        {
            return Err("live telemetry missing".into());
        }
        let index: usize = args[1].parse()?;
        let (limit, contract, pins) = if v3 {
            (
                V2_LIMIT,
                SCOPED_GROUPED_COMPACT_ADVICE_V3_CONTRACT_ID,
                include_str!("../../../evaluation/engine080-scoped-feasibility-v1/pins-v3.json"),
            )
        } else if v2 {
            (
                V2_LIMIT,
                SCOPED_GROUPED_COMPACT_ADVICE_V2_CONTRACT_ID,
                include_str!("../../../evaluation/engine080-scoped-feasibility-v1/pins-v2.json"),
            )
        } else {
            (
                LIMIT,
                SCOPED_GROUPED_COMPACT_ADVICE_V1_CONTRACT_ID,
                include_str!("../../../evaluation/engine080-scoped-feasibility-v1/pins.json"),
            )
        };
        let pins: Value = serde_json::from_str(pins)?;
        let pin = pins["slots"].get(index).ok_or("slot outside plan")?;
        let request: ModelRequest = serde_json::from_str(&raw)?;
        let bytes = serde_json::to_vec(&request)?;
        if pin["request_sha256"] != sha(&bytes)
            || pin["request_bytes"] != bytes.len()
            || request.max_tokens != Some(limit)
            || !matches!(&request.output_format,ModelOutputFormat::JsonSchema{name,..} if name==contract)
        {
            return Err("live request pin mismatch".into());
        }
        let mut adapter = GoogleAdapter::from_env(MODEL).map_err(|_| "provider unavailable")?;
        adapter.set_single_attempt(true);
        adapter.configure_execution_budget(Some(reasoning_harness_core::ModelExecutionBudget {
            max_active_ms: 15000,
            max_wait_ms: 30000,
            max_single_wait_ms: 30000,
        }));
        match tokio::time::timeout(Duration::from_secs(47), adapter.generate(request)).await {
            Ok(Ok(response)) => println!("{}", json!({"response":response})),
            Ok(Err(error)) => println!(
                "{}",
                json!({"failure":format!("{:?}",error.kind),"attempts":error.provider_attempts})
            ),
            Err(_) => println!("{}", json!({"failure":"timeout"})),
        }
        return Ok(());
    }
    if args.len() != 1 {
        return Err("plan | score | loopback PORT".into());
    }
    let value: Value = serde_json::from_str(&raw)?;
    let c: Case = serde_json::from_value(
        if matches!(args[0].as_str(), "plan" | "plan-v2" | "plan-v3") {
            value.clone()
        } else {
            value["input"].clone()
        },
    )?;
    let (p, e, l) = context(&c, if v2 || v3 { V2_LIMIT } else { LIMIT });
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None)?;
    if matches!(args[0].as_str(), "plan" | "plan-v2" | "plan-v3") {
        let rows=stages().into_iter().map(|(name,stage,code)| {
            let request=if v3 {input.request_grouped_compact_v3(stage,Some(SEED))?} else if v2 {input.request_grouped_compact_v2(stage,Some(SEED))?} else {input.request_grouped_compact(stage,Some(SEED))?};
            let bytes=serde_json::to_vec(&request)?;
            Ok::<_,ScopedContractError>(json!({"stage":name,"code":code,"request":request,"request_json":String::from_utf8(bytes.clone()).unwrap(),"request_bytes":bytes.len(),"request_sha256":sha(&bytes)}))
        }).collect::<Result<Vec<_>,_>>()?;
        println!(
            "{}",
            json!({"case_id":c.id,"input_sha256":if v3 {input.grouped_compact_v3_input_sha256()} else if v2 {input.grouped_compact_v2_input_sha256()} else {input.grouped_input_sha256()},"stages":rows})
        );
    } else if matches!(
        args[0].as_str(),
        "score" | "score-v2" | "score-v3" | "score-stage-v3"
    ) {
        let positive = value["expected_agreement"]
            .as_bool()
            .ok_or("missing expectation")?;
        let responses = value["responses"].as_array().ok_or("missing responses")?;
        if responses.is_empty() || responses.len() > 2 {
            return Err("response count".into());
        }
        let selected = if args[0] == "score-stage-v3" {
            if responses.len() != 1 {
                return Err("single stage response required".into());
            }
            Some(match value["stage"].as_str() {
                Some("binding") => 0,
                Some("qualification") => 1,
                _ => return Err("unknown stage".into()),
            })
        } else {
            None
        };
        let mut rows = Vec::new();
        let mut actuals = Vec::new();
        for ((name, stage, code), raw) in stages()
            .into_iter()
            .skip(selected.unwrap_or(0))
            .zip(responses)
        {
            let gold =
                input.parse_grouped_compact(stage, &gold_raw(&input, &value["gold"], code))?;
            let raw = raw.as_str().ok_or("invalid response")?;
            let actual = if v3 {
                input.parse_grouped_compact_v3(stage, raw)
            } else if v2 {
                input.parse_grouped_compact_v2(stage, raw)
            } else {
                input.parse_grouped_compact(stage, raw)
            };
            match actual {
                Ok(a) => {
                    rows.push(json!({"stage":name,"score":score(&a,&gold,positive)}));
                    actuals.push(a);
                }
                Err(error) => {
                    rows.push(json!({"stage":name,"score":"invalid","error":error.to_string()}));
                    break;
                }
            }
        }
        let comparison = if actuals.len() == 2 {
            let agreed = matches!(
                input.compare_grouped(&actuals[0], &actuals[1])?,
                ScopedGroupedComparisonV1::AgreedUnverified { .. }
            );
            Some(if agreed {
                "agreed_unverified"
            } else {
                "unresolved"
            })
        } else {
            None
        };
        let pass = rows.len() == 2
            && rows.iter().all(|r| {
                r["score"] == "exact_gold" || (!positive && r["score"] == "explicit_abstention")
            })
            && comparison
                == Some(if positive {
                    "agreed_unverified"
                } else {
                    "unresolved"
                });
        println!(
            "{}",
            json!({"case_id":c.id,"stages":rows,"comparison":comparison,"strict_gold_pass":pass,"live_authorized":false})
        );
    } else {
        return Err("unknown mode".into());
    }
    Ok(())
}
