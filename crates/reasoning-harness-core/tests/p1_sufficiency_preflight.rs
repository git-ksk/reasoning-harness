//! Provider-free preparation only. No source admission or product stage substitution.
use reasoning_harness_core::{
    Evidence, EvidenceLocalBlockingReason, EvidenceLocalIdentityScope,
    EvidenceLocalQualificationV6, EvidenceLocalRelationScope, EvidenceSufficiencyLabel,
    EvidenceSufficiencyModelOutput, EvidenceSufficiencyRequest, ModelOutputFormat, ModelRequest,
    SourceAttributionError, SourceAttributionProposal, SourceAttributionTargetPolicy,
    SourceAttributionTransformKind, build_evidence_local_qualification_v8_request,
    build_evidence_relevance_binding_proposal_v5_request, build_evidence_sufficiency_model_request,
    materialize_source_attributed_claim, parse_evidence_sufficiency_output,
    source_scope::SourceScopeLayoutV1,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

#[path = "../../../evaluation/engine080-sufficiency-boundary-dev-v1/fixture.rs"]
mod fixture;
use fixture::{CAP, CASES, cases, eligible_for_further_review, paired_request_manifest, prepare};

fn size(request: &ModelRequest) -> usize {
    serde_json::to_vec(request).unwrap().len()
}

#[test]
fn frozen_cases_build_independent_two_slot_requests_without_answer_or_authority_leakage() {
    assert_eq!(
        Sha256::digest(CASES.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>(),
        "51c41c88f346534fb12773d2241313d71b32ac7ae305716a08ba265cf0a81bd5"
    );
    let mut old_bytes = 0;
    let mut candidate_bytes = 0;
    let mut count = [0; 3];
    for c in cases() {
        let (policy, candidate, artifact, sufficiency) = prepare(&c);
        let original = &artifact.evidence[0];
        assert_eq!(sufficiency.evidence_ids, [original.id.clone()]);
        assert!(
            original.facts.is_empty()
                && original.metadata.provenance_class.is_none()
                && original.metadata.scope.is_none()
                && original.metadata.temporal.is_none()
        );
        assert!(artifact.claims.is_empty() && artifact.verification_receipts.is_empty());
        let layout = SourceScopeLayoutV1::unclassified(original).unwrap();
        assert_eq!(
            layout.validate(original).unwrap().full_text(),
            original.observation
        );
        let qualification =
            build_evidence_local_qualification_v8_request(&policy, &candidate, Some(74002))
                .unwrap();
        let binding =
            build_evidence_relevance_binding_proposal_v5_request(&policy, &candidate, Some(74001))
                .unwrap();
        let suff =
            build_evidence_sufficiency_model_request(&sufficiency, &artifact, CAP, Some(74001))
                .unwrap();
        assert_eq!(suff.max_tokens, binding.max_tokens);
        assert!(matches!(
            suff.output_format,
            ModelOutputFormat::JsonSchema { .. }
        ));
        assert!(!suff.task.contains(&c.rationale));
        let start = suff
            .task
            .split_once("Evidence sufficiency request:\n")
            .unwrap()
            .1;
        let (request_json, rest) = start.split_once("\n\nSelected evidence:\n").unwrap();
        assert_eq!(
            serde_json::from_str::<EvidenceSufficiencyRequest>(request_json).unwrap(),
            sufficiency
        );
        let mut stream = serde_json::Deserializer::from_str(rest).into_iter::<Vec<Evidence>>();
        assert_eq!(stream.next().unwrap().unwrap(), artifact.evidence);
        let input: Value = serde_json::from_str(request_json).unwrap();
        assert!(input.get("expected").is_none() && input.get("rationale").is_none());
        let mut changed = original.clone();
        changed.observation.push(' ');
        assert!(layout.validate(&changed).is_err());
        old_bytes += size(&binding) + size(&qualification);
        candidate_bytes += size(&suff) + size(&qualification);
        count[match c.expected {
            EvidenceSufficiencyLabel::Sufficient => 0,
            EvidenceSufficiencyLabel::Insufficient => 1,
            EvidenceSufficiencyLabel::Mixed => 2,
        }] += 1;
        eprintln!(
            "{} old={} candidate={} qualification={} source_bytes={}",
            c.id,
            size(&binding) + size(&qualification),
            size(&suff) + size(&qualification),
            size(&qualification),
            original.observation.len()
        );
    }
    assert_eq!(count, [4, 6, 2]);
    eprintln!("serialized two-slot requests: old={old_bytes} candidate={candidate_bytes}");
}

#[test]
fn strict_one_shot_boundary_is_required_not_legacy_parser_or_retrying_runner() {
    let valid = r#"{"decision":"sufficient"}"#;
    assert_eq!(
        serde_json::from_str::<EvidenceSufficiencyModelOutput>(valid)
            .unwrap()
            .decision,
        EvidenceSufficiencyLabel::Sufficient
    );
    for invalid in [
        r#"{"decision":"sufficient"} trailing text"#,
        r#"{"decision":"sufficient","decision":"mixed"}"#,
        r#"{"decision":"sufficient","authority":"official"}"#,
        r#"{"decision":"sufficient"}{"decision":"mixed"}"#,
        r#"{"decision":"suff"}"#,
        r#"{"decision":"sufficient"#,
    ] {
        assert!(serde_json::from_str::<EvidenceSufficiencyModelOutput>(invalid).is_err());
    }
    // Historical permissive parser remains unchanged; it cannot be a strict
    // one-shot boundary for this prospective use.
    assert!(
        parse_evidence_sufficiency_output(r#"{"decision":"sufficient"} trailing text"#).is_ok()
    );
}

#[test]
fn fixed_advice_composition_cannot_override_risk_disagreement_or_hard_verification() {
    let mut q:EvidenceLocalQualificationV6=serde_json::from_value(json!({"identity_scope":"exact_target","relation_scope":"requested_relation","scope_risk":"none"})).unwrap();
    let yes = Some(EvidenceSufficiencyLabel::Sufficient);
    assert!(eligible_for_further_review(Some(&q), yes));
    for s in [
        None,
        Some(EvidenceSufficiencyLabel::Mixed),
        Some(EvidenceSufficiencyLabel::Insufficient),
    ] {
        assert!(!eligible_for_further_review(Some(&q), s));
    }
    assert!(!eligible_for_further_review(None, yes));
    q.scope_risk = EvidenceLocalBlockingReason::ContextGap;
    assert!(!eligible_for_further_review(Some(&q), yes));
    q.scope_risk = EvidenceLocalBlockingReason::None;
    q.identity_scope = EvidenceLocalIdentityScope::DistinctTarget;
    assert!(!eligible_for_further_review(Some(&q), yes));
    q.identity_scope = EvidenceLocalIdentityScope::ExactTarget;
    q.relation_scope = EvidenceLocalRelationScope::Unresolved;
    assert!(!eligible_for_further_review(Some(&q), yes));
    // Even a positive diagnostic does not authorize a hard target or a claim.
    let c = cases().remove(0);
    let (_, _, mut artifact, _) = prepare(&c);
    artifact.source_attribution.targets.push(serde_json::from_value::<SourceAttributionTargetPolicy>(json!({"policy_id":"hard-test","target_id":c.id,"target_question":c.question,"authority_ceiling":"source_local","hard_verification_required":true})).unwrap());
    let proposal = SourceAttributionProposal {
        target_id: c.id,
        binding_ids: vec![],
        transform_kind: SourceAttributionTransformKind::ExactQuote,
        transformed_statement: None,
        source_language: None,
        output_language: None,
    };
    assert!(matches!(
        materialize_source_attributed_claim(&artifact, "claim", None, &proposal, None),
        Err(SourceAttributionError::HardVerificationRequired(_))
    ));
    assert!(
        artifact.source_attribution.claims.is_empty() && artifact.verification_receipts.is_empty()
    );
}

// The predeclared first diagnostic is deliberately smaller than the full
// developer cohort. One independent qualification request is common to
// both arms; its actual result is shared, never synthesized from either vote.

#[test]
fn paired_plan_matches_frozen_request_coordinates_without_dispatch() {
    let expected: Value = serde_json::from_str(include_str!(
        "../../../evaluation/engine080-sufficiency-boundary-dev-v1/paired-pins.json"
    ))
    .unwrap();
    assert_eq!(paired_request_manifest(), expected);
    let slots = expected["slots"].as_array().unwrap();
    assert_eq!(slots.len(), 21);
    let ids: std::collections::BTreeSet<_> =
        slots.iter().map(|s| s["slot"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), 21);
    assert!(slots.iter().all(|s| s["max_output_tokens"] == CAP));
    assert_eq!(expected["live_authorized"], false);
}
