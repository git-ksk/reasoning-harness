// Offline assessment admission probe, copied into isolated exact-source builds.
// The positive/negative assessment fixtures are deliberately synthetic.
use reasoning_harness_core::{
    Evidence, EvidenceMetadata, ReasoningArtifact, SourceAttributionAuthorityCeiling,
    SourceAttributionBinding, SourceAttributionError, SourceAttributionGuardReason,
    SourceAttributionProposal, SourceAttributionState, SourceAttributionTargetPolicy,
    SourceAttributionTransformKind, SourceTextSpan, append_source_attributed_claim,
    build_source_attribution_transform_assessment_request, finalize_source_attributed_answer,
    materialize_source_attributed_claim, parse_source_attribution_transform_assessment,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, Read};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    source: String,
    statement: String,
    kind: String,
}

fn probe(c: Case) -> Value {
    let target = c.id.clone();
    let mut artifact = ReasoningArtifact {
        task: "Describe the measured values according to the source.".into(),
        evidence: vec![Evidence {
            id: "e1".into(),
            source: "synthetic:sign-probe".into(),
            observation: c.source.clone(),
            facts: Default::default(),
            metadata: EvidenceMetadata::default(),
        }],
        source_attribution: SourceAttributionState {
            targets: vec![SourceAttributionTargetPolicy {
                policy_id: "attr-v1".into(),
                target_id: target.clone(),
                target_question: "What are the measured values according to the source?".into(),
                authority_ceiling: SourceAttributionAuthorityCeiling::SourceLocal,
                hard_verification_required: false,
            }],
            bindings: vec![SourceAttributionBinding {
                id: "b1".into(),
                target_id: target.clone(),
                evidence_id: "e1".into(),
                source_id: "synthetic:sign-probe".into(),
                source_url: None,
                locator: None,
                retrieved_at_unix_seconds: None,
                source_version: None,
                span: SourceTextSpan {
                    start_byte: 0,
                    end_byte: c.source.len(),
                },
            }],
            ..Default::default()
        },
        ..Default::default()
    };
    let translation = c.kind == "translation";
    assert!(translation || c.kind == "paraphrase");
    let proposal = SourceAttributionProposal {
        target_id: target.clone(),
        binding_ids: vec!["b1".into()],
        transform_kind: if translation {
            SourceAttributionTransformKind::Translation
        } else {
            SourceAttributionTransformKind::Paraphrase
        },
        transformed_statement: Some(c.statement.clone()),
        source_language: translation.then(|| "en".into()),
        output_language: translation.then(|| "ja".into()),
    };
    let favorable = parse_source_attribution_transform_assessment(
        r#"{"binding_attributions":["attributable"],"support":"fully_supported","disposition":"preserved"}"#,
        &proposal,
    ).unwrap();
    let unfavorable = parse_source_attribution_transform_assessment(
        r#"{"binding_attributions":["not_attributable"],"support":"unsupported","disposition":"strengthened_or_unsupported"}"#,
        &proposal,
    ).unwrap();
    let negative_rejected = materialize_source_attributed_claim(
        &artifact,
        "c1",
        Some("a1"),
        &proposal,
        Some(&unfavorable),
    )
    .is_err();
    let missing_rejected =
        materialize_source_attributed_claim(&artifact, "c1", None, &proposal, None).is_err();
    let expected_block = SourceAttributionError::DeterministicStrengthening(
        SourceAttributionGuardReason::NumericPrecisionExpansion,
    );
    let request = build_source_attribution_transform_assessment_request(
        &artifact,
        &proposal,
        Some(1024),
        Some(74004),
    );
    let materialized = materialize_source_attributed_claim(
        &artifact,
        "c1",
        Some("a1"),
        &proposal,
        Some(&favorable),
    );
    let (outcome, reason, raw_request, favorable_materialized) = match (request, materialized) {
        (Ok(req), Ok((review, claim))) => {
            assert_eq!(claim.statement, c.statement);
            append_source_attributed_claim(&mut artifact, review, claim).unwrap();
            (
                "request",
                None,
                Some(serde_json::to_string(&req).unwrap()),
                true,
            )
        }
        (Err(request_error), Err(claim_error))
            if request_error == expected_block && claim_error == expected_block =>
        {
            ("blocked", Some("NumericPrecisionExpansion"), None, false)
        }
        (request, claim) => panic!("Unexpected admission/materialization: {request:?} / {claim:?}"),
    };
    let finalization = finalize_source_attributed_answer(&artifact, &[target]).unwrap();
    if favorable_materialized {
        assert_eq!(finalization.citations.len(), 1);
        assert_eq!(finalization.citations[0].binding_id, "b1");
        assert_eq!(finalization.citations[0].source_id, "synthetic:sign-probe");
        assert!(finalization.text.as_deref().unwrap().contains(&c.statement));
    } else {
        assert!(finalization.text.is_none());
        assert!(finalization.citations.is_empty());
    }
    assert!(negative_rejected && missing_rejected);
    json!({"case_id":c.id,"outcome":outcome,"reason":reason,"raw_request":raw_request,
        "favorable_materialized":favorable_materialized,"negative_rejected":negative_rejected,
        "missing_rejected":missing_rejected,"finalization":finalization})
}

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let cases: Vec<Case> = serde_json::from_str(&input).unwrap();
    let result: Vec<Value> = cases.into_iter().map(probe).collect();
    println!("{}", serde_json::to_string(&result).unwrap());
}
