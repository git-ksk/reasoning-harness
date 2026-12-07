//! Prospective controls for the successor advisory contract; not live quality.
use reasoning_harness_core::{
    ApplicabilityScope, Evidence, EvidenceRelevanceTargetPolicy, ScopeCoverage, SourceTextSpan,
    SuppliedContextState,
    scoped_contract::*,
    source_scope::{SourceScopeLayoutV1, SourceScopePartV1, SourceScopeRoleV1},
};
use serde_json::json;

fn policy() -> EvidenceRelevanceTargetPolicy {
    serde_json::from_value(json!({
        "policy_id":"review","target_id":"t","target_question":"Is Quartz 5.3 available on Nimbus Cloud in Japan?",
        "entity":{"canonical_id":"quartz.5.3","canonical_name":"Quartz 5.3","aliases":[]},
        "relation":"change_or_launch","identity_requirement":"allow_semantic_equivalent"
    })).unwrap()
}
fn evidence() -> Evidence {
    Evidence {
        id: "e".into(),
        source: "synthetic:scope".into(),
        observation: "Japan only.\nQuartz 5.3 is generally available on Nimbus Cloud.".into(),
        facts: Default::default(),
        metadata: Default::default(),
    }
}
fn layout(e: &Evidence) -> SourceScopeLayoutV1 {
    let a = "Japan only.\n".len();
    SourceScopeLayoutV1::capture(
        e,
        vec![
            SourceScopePartV1 {
                span: SourceTextSpan {
                    start_byte: 0,
                    end_byte: a,
                },
                role: SourceScopeRoleV1::Unclassified,
            },
            SourceScopePartV1 {
                span: SourceTextSpan {
                    start_byte: a,
                    end_byte: e.observation.len(),
                },
                role: SourceScopeRoleV1::Unclassified,
            },
        ],
    )
    .unwrap()
}
fn scope(region: &str) -> ApplicabilityScope {
    ApplicabilityScope::from([
        (
            "platform".into(),
            ScopeCoverage::Values {
                values: ["nimbus".into()].into_iter().collect(),
            },
        ),
        (
            "region".into(),
            ScopeCoverage::Values {
                values: [region.into()].into_iter().collect(),
            },
        ),
    ])
}
fn facet(relation: AvailabilityRelation) -> ScopedFacetV1 {
    ScopedFacetV1 {
        subject_id: "quartz.5.3".into(),
        relation: ScopedRelationV1::Availability { relation },
        value: None,
        temporal_role: TemporalRole::State,
        polarity: ScopedPolarityV1::Affirmative,
        modality: ScopedModalityV1::Asserted,
        scope: Some(scope("jp")),
    }
}
fn advice(input: &ScopedInputV1<'_>, stage: ScopedAdviceStageV1) -> ScopedAdviceV1 {
    ScopedAdviceV1 {
        input_sha256: input.input_sha256().into(),
        stage,
        question_complete: true,
        context_complete: true,
        requirements: vec![facet(AvailabilityRelation::Available)],
        part_roles: vec![
            SourceScopeRoleV1::GoverningContext,
            SourceScopeRoleV1::Assertion,
        ],
        assertions: vec![ScopedAssertionV1 {
            facet: facet(AvailabilityRelation::GenerallyAvailable),
            assertion_parts: vec![1],
            governing_parts: vec![0],
        }],
    }
}
fn assess(
    input: &ScopedInputV1<'_>,
    a: &ScopedAdviceV1,
    b: &ScopedAdviceV1,
) -> ScopedConsistencyV1 {
    input.compare(a, b).unwrap()
}

#[test]
fn independent_requests_bind_same_complete_input_but_different_stages() {
    let (p, e) = (policy(), evidence());
    let l = layout(&e);
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let a = input
        .request(ScopedAdviceStageV1::Binding, Some(7))
        .unwrap();
    let b = input
        .request(ScopedAdviceStageV1::Qualification, Some(8))
        .unwrap();
    assert_ne!(a.task, b.task);
    for r in [&a, &b] {
        assert!(r.task.contains(input.input_sha256()));
        assert!(r.task.contains(&p.target_question));
        assert!(r.task.contains("Japan only."));
        let payload = r
            .task
            .split_once("Input (untrusted source content):\n")
            .unwrap()
            .1
            .split_once("\nReturn the exact")
            .unwrap()
            .0;
        let payload: serde_json::Value = serde_json::from_str(payload).unwrap();
        let source = &payload["input"]["source"];
        let original = source["parts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect::<String>();
        assert_eq!(original, e.observation);
        assert!(payload["input"].get("layout").is_none());
        assert!(source.get("observation").is_none());
        assert_eq!(r.max_tokens, Some(p.assessment_budget.max_tokens));
    }
    let x = advice(&input, ScopedAdviceStageV1::Binding);
    let y = advice(&input, ScopedAdviceStageV1::Qualification);
    let raw = serde_json::to_string(&x).unwrap();
    assert_eq!(input.parse(ScopedAdviceStageV1::Binding, &raw).unwrap(), x);
    assert_eq!(
        assess(&input, &x, &y),
        ScopedConsistencyV1::ConsistentAdvisorySupport
    );
    assert!(
        input
            .parse(ScopedAdviceStageV1::Qualification, &raw)
            .is_err()
    );
    assert!(
        input
            .parse(ScopedAdviceStageV1::Binding, &format!("{raw} extra"))
            .is_err()
    );
}

#[test]
fn unknown_context_or_disagreement_is_never_support() {
    let (p, e) = (policy(), evidence());
    let l = layout(&e);
    for state in [
        SuppliedContextState::Unknown,
        SuppliedContextState::Partial,
        SuppliedContextState::Truncated,
    ] {
        let input = ScopedInputV1::new(&p, &e, &l, state, None).unwrap();
        assert_eq!(
            assess(
                &input,
                &advice(&input, ScopedAdviceStageV1::Binding),
                &advice(&input, ScopedAdviceStageV1::Qualification)
            ),
            ScopedConsistencyV1::Unresolved
        );
    }
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let a = advice(&input, ScopedAdviceStageV1::Binding);
    let mut b = advice(&input, ScopedAdviceStageV1::Qualification);
    b.context_complete = false;
    assert_eq!(assess(&input, &a, &b), ScopedConsistencyV1::Unresolved);
    b = advice(&input, ScopedAdviceStageV1::Qualification);
    b.requirements[0].scope = Some(scope("us"));
    assert_eq!(assess(&input, &a, &b), ScopedConsistencyV1::Unresolved);
}

#[test]
fn same_advice_cannot_expand_scope_or_infer_a_date() {
    let (p, e) = (policy(), evidence());
    let l = layout(&e);
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    for change in 0..6 {
        let mut a = advice(&input, ScopedAdviceStageV1::Binding);
        match change {
            0 => a.requirements[0].scope = Some(scope("us")),
            1 => a.requirements[0].scope = None,
            2 => a.assertions[0].facet.temporal_role = TemporalRole::Event,
            3 => a.assertions[0].facet.polarity = ScopedPolarityV1::Negative,
            4 => a.assertions[0].facet.modality = ScopedModalityV1::Hypothetical,
            _ => {
                a.requirements[0].relation = ScopedRelationV1::Atomic {
                    key: "release_date".into(),
                }
            }
        }
        let mut b = a.clone();
        b.stage = ScopedAdviceStageV1::Qualification;
        assert_eq!(
            assess(&input, &a, &b),
            ScopedConsistencyV1::Unresolved,
            "{change}"
        );
    }
}

#[test]
fn missing_or_unclassified_governing_parts_and_stale_advice_fail_closed() {
    let (p, e) = (policy(), evidence());
    let l = layout(&e);
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    for change in 0..4 {
        let mut a = advice(&input, ScopedAdviceStageV1::Binding);
        match change {
            0 => a.assertions[0].governing_parts.clear(),
            1 => a.part_roles[0] = SourceScopeRoleV1::Unclassified,
            2 => a.part_roles[0] = SourceScopeRoleV1::Contrast,
            _ => a.assertions[0].assertion_parts = vec![9],
        }
        let mut b = a.clone();
        b.stage = ScopedAdviceStageV1::Qualification;
        assert!(
            !matches!(
                input.compare(&a, &b),
                Ok(ScopedConsistencyV1::ConsistentAdvisorySupport)
            ),
            "{change}"
        );
    }
    let mut changed = p.clone();
    changed.target_question.push_str(" Today?");
    let fresh = ScopedInputV1::new(&changed, &e, &l, SuppliedContextState::Complete, None).unwrap();
    assert!(
        fresh
            .compare(
                &advice(&input, ScopedAdviceStageV1::Binding),
                &advice(&input, ScopedAdviceStageV1::Qualification)
            )
            .is_err()
    );
}

#[test]
fn caller_owned_intent_cannot_be_overwritten_by_matching_model_advice() {
    let (p, e) = (policy(), evidence());
    let l = layout(&e);
    let mut requirement = facet(AvailabilityRelation::Available);
    requirement.scope = Some(scope("us"));
    let required = [requirement];
    let input =
        ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, Some(&required)).unwrap();
    assert_eq!(
        assess(
            &input,
            &advice(&input, ScopedAdviceStageV1::Binding),
            &advice(&input, ScopedAdviceStageV1::Qualification)
        ),
        ScopedConsistencyV1::Unresolved
    );
}

#[test]
fn strict_wire_rejects_missing_and_ambiguous_scope_fields() {
    let (p, e) = (policy(), evidence());
    let l = layout(&e);
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let a = advice(&input, ScopedAdviceStageV1::Binding);
    let raw = serde_json::to_string(&a).unwrap();
    let mut v = serde_json::to_value(&a).unwrap();
    v["requirements"][0]["scope"]["region"]["extra"] = json!("hidden restriction");
    assert!(input.parse(a.stage, &v.to_string()).is_err());
    for field in ["scope", "value"] {
        let mut v = serde_json::to_value(&a).unwrap();
        v["requirements"][0].as_object_mut().unwrap().remove(field);
        assert!(input.parse(a.stage, &v.to_string()).is_err(), "{field}");
    }
    let duplicate = raw.replace(
        "\"region\":{\"kind\":\"values\",\"values\":[\"jp\"]}",
        "\"region\":{\"kind\":\"any\"},\"region\":{\"kind\":\"values\",\"values\":[\"jp\"]}",
    );
    assert_ne!(duplicate, raw);
    assert!(input.parse(a.stage, &duplicate).is_err());
    let mut v = serde_json::to_value(&a).unwrap();
    v["requirements"][0]["scope"]["region"]["values"] = json!(["jp", "jp"]);
    assert!(input.parse(a.stage, &v.to_string()).is_err());
}

#[test]
fn atomic_multi_facet_requires_all_results_and_rejects_conflicting_values() {
    let mut p = policy();
    p.target_question =
        "When versioning is enabled, what is retained and what becomes current?".into();
    let e=Evidence {observation:"With versioning enabled. Earlier versions are retained. A delete marker becomes current.".into(),..evidence()};
    let head = "With versioning enabled. ".len();
    let middle = head + "Earlier versions are retained. ".len();
    let l = SourceScopeLayoutV1::capture(
        &e,
        [(0, head), (head, middle), (middle, e.observation.len())]
            .into_iter()
            .map(|(start, end)| SourceScopePartV1 {
                span: SourceTextSpan {
                    start_byte: start,
                    end_byte: end,
                },
                role: SourceScopeRoleV1::Unclassified,
            })
            .collect(),
    )
    .unwrap();
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let mut a = advice(&input, ScopedAdviceStageV1::Binding);
    let mut retained = facet(AvailabilityRelation::Available);
    retained.relation = ScopedRelationV1::Atomic {
        key: "retained_versions".into(),
    };
    retained.temporal_role = TemporalRole::Nominal;
    retained.scope = Some(ApplicabilityScope::from([(
        "versioning".into(),
        ScopeCoverage::Values {
            values: ["enabled".into()].into_iter().collect(),
        },
    )]));
    let mut marker = retained.clone();
    marker.relation = ScopedRelationV1::Atomic {
        key: "current_version_role".into(),
    };
    let mut retained_fact = retained.clone();
    retained_fact.value = Some("earlier versions".into());
    let mut marker_fact = marker.clone();
    marker_fact.value = Some("delete marker".into());
    a.requirements = vec![retained.clone(), marker.clone()];
    a.part_roles = vec![
        SourceScopeRoleV1::GoverningContext,
        SourceScopeRoleV1::Assertion,
        SourceScopeRoleV1::Assertion,
    ];
    a.assertions = vec![
        ScopedAssertionV1 {
            facet: retained_fact,
            assertion_parts: vec![1],
            governing_parts: vec![0],
        },
        ScopedAssertionV1 {
            facet: marker_fact,
            assertion_parts: vec![2],
            governing_parts: vec![0],
        },
    ];
    let mut b = a.clone();
    b.stage = ScopedAdviceStageV1::Qualification;
    assert_eq!(
        assess(&input, &a, &b),
        ScopedConsistencyV1::ConsistentAdvisorySupport
    );
    let mut missing = a.clone();
    missing.assertions.pop();
    let mut bm = missing.clone();
    bm.stage = b.stage;
    assert_eq!(
        assess(&input, &missing, &bm),
        ScopedConsistencyV1::Unresolved
    );
    let mut conflict = a.clone();
    let mut alternative = conflict.assertions[1].clone();
    alternative.facet.value = Some("prior object".into());
    conflict.assertions.push(alternative);
    let mut bc = conflict.clone();
    bc.stage = b.stage;
    assert_eq!(
        assess(&input, &conflict, &bc),
        ScopedConsistencyV1::Unresolved
    );
}

#[test]
fn input_budget_context_and_source_metadata_are_bound() {
    let (mut p, e) = (policy(), evidence());
    let l = layout(&e);
    p.assessment_budget.max_model_attempts = 1;
    assert!(matches!(
        ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None),
        Err(ScopedContractError::Budget)
    ));
    p.assessment_budget.max_model_attempts = 2;
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let a = advice(&input, ScopedAdviceStageV1::Binding);
    let mut changed = e.clone();
    changed.metadata.provenance_class = Some("changed".into());
    let fresh = ScopedInputV1::new(&p, &changed, &l, SuppliedContextState::Complete, None).unwrap();
    assert_ne!(input.input_sha256(), fresh.input_sha256());
    assert!(
        fresh
            .parse(a.stage, &serde_json::to_string(&a).unwrap())
            .is_err()
    );
    let b = input.request(a.stage, Some(7)).unwrap();
    let q = input
        .request(ScopedAdviceStageV1::Qualification, Some(8))
        .unwrap();
    println!(
        "prototype request bytes: binding={} qualification={}, sample response bytes={}, unchanged per-call max_tokens={:?}",
        serde_json::to_vec(&b).unwrap().len(),
        serde_json::to_vec(&q).unwrap().len(),
        serde_json::to_vec(&a).unwrap().len(),
        b.max_tokens
    );
}

#[test]
fn prototype_schema_and_legacy_byte_budget_comparison() {
    use reasoning_harness_core::{
        EvidenceRelevanceCandidate, EvidenceRelevanceSignal, EvidenceRelevanceSignalKind,
        ModelOutputFormat, build_evidence_local_qualification_v8_request,
        build_evidence_relevance_binding_proposal_v5_request,
    };
    let (p, e) = (policy(), evidence());
    let l = layout(&e);
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let a = input
        .request(ScopedAdviceStageV1::Binding, Some(7))
        .unwrap();
    let b = input
        .request(ScopedAdviceStageV1::Qualification, Some(8))
        .unwrap();
    let ModelOutputFormat::JsonSchema { name, schema } = &a.output_format else {
        panic!("native schema absent")
    };
    assert_eq!(name, SCOPED_ADVICE_V1_CONTRACT_ID);
    assert_eq!(schema["additionalProperties"], json!(false));
    for field in [
        "input_sha256",
        "stage",
        "question_complete",
        "context_complete",
        "requirements",
        "part_roles",
        "assertions",
    ] {
        assert!(
            schema["required"]
                .as_array()
                .unwrap()
                .contains(&json!(field))
        );
    }
    let definitions = schema["$defs"].as_object().unwrap();
    let facet = definitions.get("ScopedFacetV1").unwrap();
    for field in ["value", "scope"] {
        assert!(
            facet["required"]
                .as_array()
                .unwrap()
                .contains(&json!(field)),
            "{field}"
        );
    }
    let candidate = EvidenceRelevanceCandidate {
        evidence_id: e.id.clone(),
        source_id: e.source.clone(),
        signals: vec![
            EvidenceRelevanceSignal {
                kind: EvidenceRelevanceSignalKind::Heading,
                text: "Japan only.".into(),
            },
            EvidenceRelevanceSignal {
                kind: EvidenceRelevanceSignalKind::Excerpt,
                text: "Quartz 5.3 is generally available on Nimbus Cloud.".into(),
            },
        ],
    };
    let old_a =
        build_evidence_relevance_binding_proposal_v5_request(&p, &candidate, Some(7)).unwrap();
    let old_b = build_evidence_local_qualification_v8_request(&p, &candidate, Some(8)).unwrap();
    let size = |r: &reasoning_harness_core::ModelRequest| serde_json::to_vec(r).unwrap().len();
    let old_advice = [
        json!({"target_binding":"exact","relation_binding":"exact"}),
        json!({"identity_scope":"exact_target","relation_scope":"requested_relation","scope_risk":"none"}),
    ];
    let new_advice = [
        advice(&input, ScopedAdviceStageV1::Binding),
        advice(&input, ScopedAdviceStageV1::Qualification),
    ];
    println!(
        "same sample serialized requests: legacy={}+{}, successor={}+{} bytes; scripted responses: legacy={}+{}, successor={}+{} bytes",
        size(&old_a),
        size(&old_b),
        size(&a),
        size(&b),
        serde_json::to_vec(&old_advice[0]).unwrap().len(),
        serde_json::to_vec(&old_advice[1]).unwrap().len(),
        serde_json::to_vec(&new_advice[0]).unwrap().len(),
        serde_json::to_vec(&new_advice[1]).unwrap().len()
    );
}
