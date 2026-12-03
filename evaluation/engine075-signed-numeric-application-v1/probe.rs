// Offline Core response application; supplied text is never a live verdict.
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
    response: Option<String>,
    expected_request: Option<String>,
}

fn apply(c: Case) -> Value {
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

    let built = build_source_attribution_transform_assessment_request(
        &artifact,
        &proposal,
        Some(1024),
        Some(74004),
    );
    let (request, guard) = match built {
        Ok(req) => {
            let raw = serde_json::to_string(&req).unwrap();
            assert_eq!(Some(&raw), c.expected_request.as_ref());
            (Some(raw), false)
        }
        Err(SourceAttributionError::DeterministicStrengthening(
            SourceAttributionGuardReason::NumericPrecisionExpansion,
        )) => {
            assert!(c.expected_request.is_none());
            (None, true)
        }
        Err(other) => panic!("unexpected request outcome: {other:?}"),
    };
    // A blocked slot never consumes an assessment, even if one is supplied.
    // For an admitted slot, only parse the supplied assessment text. Never
    // substitute a favorable result, repair, or generate a new proposal.
    let parsed = if guard {
        None
    } else {
        c.response
            .as_deref()
            .map(|text| parse_source_attribution_transform_assessment(text, &proposal))
    };
    let (status, assessment) = match parsed {
        Some(Ok(value)) => ("parsed", Some(value)),
        Some(Err(_)) => ("invalid", None),
        None if guard => ("blocked", None),
        None => ("missing", None),
    };
    let mut materialized = false;
    if let Some(assessment) = assessment.as_ref() {
        if let Ok((review, claim)) = materialize_source_attributed_claim(
            &artifact,
            "c1",
            Some("a1"),
            &proposal,
            Some(assessment),
        ) {
            assert_eq!(claim.statement, c.statement);
            append_source_attributed_claim(&mut artifact, review, claim).unwrap();
            materialized = true;
        }
    }
    let finalization = finalize_source_attributed_answer(&artifact, &[target]).unwrap();
    if materialized {
        assert_eq!(finalization.citations.len(), 1);
        assert_eq!(finalization.citations[0].binding_id, "b1");
        assert_eq!(finalization.citations[0].source_id, "synthetic:sign-probe");
        assert!(finalization.text.as_deref().unwrap().contains(&c.statement));
    } else {
        assert!(finalization.text.is_none());
        assert!(finalization.citations.is_empty());
    }
    json!({"case_id":c.id,"request":request,"assessment_status":status,
           "materialized":materialized,"finalization":finalization})
}

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let cases: Vec<Case> = serde_json::from_str(&input).unwrap();
    let result: Vec<Value> = cases.into_iter().map(apply).collect();
    println!("{}", serde_json::to_string(&result).unwrap());
}
