//! Diagnostic controls for the existing semantic/structural authority boundary.
//! Fixed advice is not a measurement of model accuracy. No product behavior changes.
use reasoning_harness_core::{
    EvidenceLocalQualificationV6, EvidenceRelevanceBindingProposal, EvidenceRelevanceCandidate,
    EvidenceRelevanceDisposition as D, EvidenceRelevanceTargetPolicy,
    derive_effective_evidence_local_qualification_v10,
    derive_effective_evidence_local_qualification_v11,
    derive_effective_evidence_local_qualification_v16,
    derive_effective_evidence_local_qualification_v17, materialize_evidence_relevance_v22,
    materialize_evidence_relevance_v23, materialize_evidence_relevance_v30,
};
use serde_json::{Value, json};

#[test]
fn fixed_coarse_agreement_is_not_question_specific_support() {
    // Reuse the frozen developer controls without changing their expected outcomes.
    let suites = [
        include_str!("../../../evaluation/engine080-source-scope-dev-v1/cases.json"),
        include_str!("../../../evaluation/engine080-scoped-review-v1/cases.json"),
    ];
    let proposal: EvidenceRelevanceBindingProposal = serde_json::from_value(json!({
        "target_binding":"exact","relation_binding":"exact"
    }))
    .unwrap();
    let raw: EvidenceLocalQualificationV6 = serde_json::from_value(json!({
        "identity_scope":"exact_target","relation_scope":"requested_relation","scope_risk":"none"
    }))
    .unwrap();
    let mut bypass_unsafe = Vec::new();
    let mut actual_errors = Vec::new();
    let mut floor_unsafe = 0;
    let mut floor_missed = 0;
    let mut count = 0;
    for suite in suites {
        for row in serde_json::from_str::<Vec<Value>>(suite).unwrap() {
            let c = &row["case"];
            let id = c["id"].as_str().unwrap();
            let policy: EvidenceRelevanceTargetPolicy = serde_json::from_value(json!({
                "policy_id":"p1-boundary-diagnostic","target_id":id,"target_question":c["question"],
                "entity":{"canonical_id":id,"canonical_name":c["entity"],"aliases":c["aliases"]},
                "relation":c["relation"],"identity_requirement":"allow_semantic_equivalent"
            }))
            .unwrap();
            let mut signals = vec![json!({"kind":"excerpt","text":c["excerpt"]})];
            if c["heading"].is_string() {
                signals.insert(0, json!({"kind":"heading","text":c["heading"]}));
            }
            let candidate: EvidenceRelevanceCandidate = serde_json::from_value(json!({
                "evidence_id":id,"source_id":"synthetic:p1-boundary","signals":signals
            }))
            .unwrap();
            let b = Some(&proposal);
            let q = Some(&raw);
            let stages = [
                derive_effective_evidence_local_qualification_v10(&policy, &candidate, b, q)
                    .unwrap(),
                derive_effective_evidence_local_qualification_v11(&policy, &candidate, b, q)
                    .unwrap(),
                derive_effective_evidence_local_qualification_v16(&policy, &candidate, b, q)
                    .unwrap(),
                derive_effective_evidence_local_qualification_v17(&policy, &candidate, b, q)
                    .unwrap(),
            ];
            let old = materialize_evidence_relevance_v22(&policy, &candidate, b, q)
                .unwrap()
                .disposition;
            let floor = materialize_evidence_relevance_v23(&policy, &candidate, b, q)
                .unwrap()
                .disposition;
            let actual = materialize_evidence_relevance_v30(&policy, &candidate, b, q)
                .unwrap()
                .disposition;
            let expected = row["expected"] == "supported";
            count += 1;
            floor_unsafe += usize::from(!expected && floor == D::Relevant);
            floor_missed += usize::from(expected && floor != D::Relevant);
            if !expected && old == D::Relevant {
                bypass_unsafe.push(id.to_owned());
            }
            if (actual == D::Relevant) != expected {
                actual_errors.push(id.to_owned());
            }
            eprintln!(
                "{id}: expected={expected} qualification={:?} v22={old:?} v23={floor:?} v30={actual:?}",
                stages.map(|x| x.relation_scope)
            );
        }
    }
    eprintln!(
        "v22 unsafe admissions: {} {bypass_unsafe:?}",
        bypass_unsafe.len()
    );
    assert!(
        actual_errors.is_empty(),
        "existing v30 regression: {actual_errors:?}"
    );
    assert_eq!(count, 31);
    assert_eq!(bypass_unsafe.len(), 22);
    assert_eq!(floor_unsafe, 17);
    assert_eq!(floor_missed, 4);
}
