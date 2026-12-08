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
        ScopedConsistencyV1::AgreedUnverified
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
                Ok(ScopedConsistencyV1::AgreedUnverified)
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
        ScopedConsistencyV1::AgreedUnverified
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

fn compact_sample(input: &ScopedInputV1<'_>, stage: ScopedAdviceStageV1) -> serde_json::Value {
    json!({
        "h":input.compact_input_sha256(),
        "s":if stage==ScopedAdviceStageV1::Binding {"b"} else {"q"},
        "q":true,"c":true,
        "d":[[{"k":"platform","v":["nimbus"]},{"k":"region","v":["jp"]}]],
        "r":[{"i":true,"r":"a","v":null,"t":"s","p":"a","m":"a","d":0}],
        "p":["g","a"],
        "a":[{"f":{"i":true,"r":"g","v":null,"t":"s","p":"a","m":"a","d":0},"a":[1],"g":[0]}]
    })
}

#[test]
fn compact_wire_reuses_semantics_without_scope_or_authority_expansion() {
    let (p, e) = (policy(), evidence());
    let l = layout(&e);
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let a = compact_sample(&input, ScopedAdviceStageV1::Binding);
    let b = compact_sample(&input, ScopedAdviceStageV1::Qualification);
    assert_ne!(input.input_sha256(), input.compact_input_sha256());
    assert_eq!(
        input
            .compare_compact(&a.to_string(), &b.to_string())
            .unwrap(),
        ScopedConsistencyV1::AgreedUnverified
    );
    for (path, value) in [
        ("/r/0/d", json!(null)),
        ("/r/0/i", json!(false)),
        ("/a/0/f/t", json!("e")),
        ("/a/0/f/p", json!("n")),
        ("/a/0/f/m", json!("h")),
        ("/a/0/g", json!([])),
        ("/p/0", json!("u")),
        ("/c", json!(false)),
    ] {
        let mut x = a.clone();
        *x.pointer_mut(path).unwrap() = value;
        let mut y = x.clone();
        y["s"] = json!("q");
        assert!(
            !matches!(
                input.compare_compact(&x.to_string(), &y.to_string()),
                Ok(ScopedConsistencyV1::AgreedUnverified)
            ),
            "{path}"
        );
    }
    assert!(
        input
            .compare_compact(&b.to_string(), &a.to_string())
            .is_err()
    );
    let mut stale = a.clone();
    stale["h"] = json!(input.input_sha256());
    assert!(
        input
            .compare_compact(&stale.to_string(), &b.to_string())
            .is_err()
    );
}

#[test]
fn compact_wire_rejects_bad_references_duplicate_dimensions_and_omissions() {
    let (p, e) = (policy(), evidence());
    let l = layout(&e);
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let a = compact_sample(&input, ScopedAdviceStageV1::Binding);
    let b = compact_sample(&input, ScopedAdviceStageV1::Qualification);
    for path in ["/r/0/d", "/r/0/i", "/a/0/f/p", "/a/0/f/m", "/d/0/0/v"] {
        let mut x = a.clone();
        let (parent, key) = path.rsplit_once('/').unwrap();
        x.pointer_mut(parent)
            .unwrap()
            .as_object_mut()
            .unwrap()
            .remove(key);
        assert!(
            input
                .compare_compact(&x.to_string(), &b.to_string())
                .is_err(),
            "{path}"
        );
    }
    for (path, value) in [
        ("/r/0/d", json!(9)),
        ("/d/0/0/v", json!(["nimbus", "nimbus"])),
        ("/d/0/1/k", json!("platform")),
        ("/a/0/a", json!([99])),
        ("/r/0/r", json!("unknown")),
    ] {
        let mut x = a.clone();
        *x.pointer_mut(path).unwrap() = value;
        assert!(
            input
                .compare_compact(&x.to_string(), &b.to_string())
                .is_err(),
            "{path}"
        );
    }
}

#[test]
fn compact_wire_reduces_same_sample_bytes_and_keeps_two_stage_budget() {
    let (p, e) = (policy(), evidence());
    let l = layout(&e);
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let mut legacy = 0;
    let mut compact = 0;
    let mut verbose_output = 0;
    let mut compact_output = 0;
    for (stage, seed) in [
        (ScopedAdviceStageV1::Binding, 7),
        (ScopedAdviceStageV1::Qualification, 8),
    ] {
        let a = input.request(stage, Some(seed)).unwrap();
        let b = input.request_compact(stage, Some(seed)).unwrap();
        assert_eq!(a.max_tokens, b.max_tokens);
        assert!(b.task.contains(&input.compact_input_sha256()));
        assert!(b.task.contains(&p.target_question));
        assert!(b.task.contains("Japan only."));
        legacy += serde_json::to_vec(&a).unwrap().len();
        compact += serde_json::to_vec(&b).unwrap().len();
        verbose_output += serde_json::to_vec(&advice(&input, stage)).unwrap().len();
        compact_output += serde_json::to_vec(&compact_sample(&input, stage))
            .unwrap()
            .len();
    }
    assert!(compact_output < verbose_output / 2);
    println!(
        "verbose requests={legacy}, compact requests={compact}; verbose replies={verbose_output}, compact replies={compact_output}"
    );
}

#[test]
fn compact_table_order_is_not_semantic_and_unreferenced_entries_fail() {
    let (p, mut e) = (policy(), evidence());
    e.observation = e.observation.replace("Japan only.", "Japan and Korea.");
    let split = "Japan and Korea.\n".len();
    let l = SourceScopeLayoutV1::capture(
        &e,
        [(0, split), (split, e.observation.len())]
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
    let mut a = compact_sample(&input, ScopedAdviceStageV1::Binding);
    // Source covers Japan and Korea; the target asks only about Japan.
    a["d"]
        .as_array_mut()
        .unwrap()
        .push(json!([{"k":"region","v":["jp","kr"]},{"k":"platform","v":["nimbus"]}]));
    a["a"][0]["f"]["d"] = json!(1);
    let mut b = a.clone();
    b["s"] = json!("q");
    b["d"].as_array_mut().unwrap().reverse();
    b["r"][0]["d"] = json!(1);
    b["a"][0]["f"]["d"] = json!(0);
    assert_eq!(
        input
            .compare_compact(&a.to_string(), &b.to_string())
            .unwrap(),
        ScopedConsistencyV1::AgreedUnverified
    );
    let mut unused = a.clone();
    unused["d"].as_array_mut().unwrap().push(json!([]));
    assert!(
        input
            .compare_compact(&unused.to_string(), &b.to_string())
            .is_err()
    );
    let mut duplicate = a.clone();
    let d = duplicate["d"][0].clone();
    duplicate["d"].as_array_mut().unwrap().push(d);
    assert!(
        input
            .compare_compact(&duplicate.to_string(), &b.to_string())
            .is_err()
    );
    let mut unrestricted = a.clone();
    unrestricted["d"][0][1]["v"] = json!(null);
    let mut ub = unrestricted.clone();
    ub["s"] = json!("q");
    assert_eq!(
        input
            .compare_compact(&unrestricted.to_string(), &ub.to_string())
            .unwrap(),
        ScopedConsistencyV1::Unresolved
    );
}

#[test]
fn compact_atomic_results_preserve_values_and_require_all_facets() {
    let mut p = policy();
    p.target_question =
        "When versioning is enabled, what is retained and what becomes current?".into();
    let e=Evidence{observation:"With versioning enabled. Earlier versions are retained. A delete marker becomes current.".into(),..evidence()};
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
    let requirement =
        |key: &str| json!({"i":true,"r":"k","k":key,"v":null,"t":"n","p":"a","m":"a","d":0});
    let mut f1 = requirement("retained_versions");
    f1["v"] = json!("earlier versions");
    let mut f2 = requirement("current_version_role");
    f2["v"] = json!("delete marker");
    let a = json!({"h":input.compact_input_sha256(),"s":"b","q":true,"c":true,
        "d":[[{"k":"versioning","v":["enabled"]}]],
        "r":[requirement("retained_versions"),requirement("current_version_role")],
        "p":["g","a","a"],"a":[{"f":f1,"a":[1],"g":[0]},{"f":f2,"a":[2],"g":[0]}]});
    let mut b = a.clone();
    b["s"] = json!("q");
    assert_eq!(
        input
            .compare_compact(&a.to_string(), &b.to_string())
            .unwrap(),
        ScopedConsistencyV1::AgreedUnverified
    );
    let mut missing = a.clone();
    missing["a"].as_array_mut().unwrap().pop();
    let mut mb = missing.clone();
    mb["s"] = json!("q");
    assert_eq!(
        input
            .compare_compact(&missing.to_string(), &mb.to_string())
            .unwrap(),
        ScopedConsistencyV1::Unresolved
    );
    let mut conflict = a.clone();
    let mut f = conflict["a"][1].clone();
    f["f"]["v"] = json!("prior version");
    conflict["a"].as_array_mut().unwrap().push(f);
    let mut cb = conflict.clone();
    cb["s"] = json!("q");
    assert_eq!(
        input
            .compare_compact(&conflict.to_string(), &cb.to_string())
            .unwrap(),
        ScopedConsistencyV1::Unresolved
    );
    let mut invalid = a.clone();
    invalid["a"][0]["f"].as_object_mut().unwrap().remove("v");
    assert!(
        input
            .compare_compact(&invalid.to_string(), &b.to_string())
            .is_err()
    );
}

#[test]
fn compact_schema_requires_identity_roles_and_explicit_unknown_scope() {
    use reasoning_harness_core::ModelOutputFormat;
    let (p, e) = (policy(), evidence());
    let l = layout(&e);
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let r = input
        .request_compact(ScopedAdviceStageV1::Binding, Some(7))
        .unwrap();
    let ModelOutputFormat::JsonSchema { name, schema } = &r.output_format else {
        panic!("native schema missing")
    };
    assert_eq!(name, SCOPED_COMPACT_ADVICE_V2_CONTRACT_ID);
    assert_eq!(schema["additionalProperties"], json!(false));
    for field in ["h", "s", "q", "c", "d", "r", "p", "a"] {
        assert!(
            schema["required"]
                .as_array()
                .unwrap()
                .contains(&json!(field))
        );
    }
    for (object, fields) in [
        ("Facet", vec!["i", "r", "t", "p", "m", "d", "v"]),
        ("Dimension", vec!["k", "v"]),
        ("Assertion", vec!["f", "a", "g"]),
    ] {
        let s = &schema["$defs"][object];
        assert_eq!(s["additionalProperties"], json!(false));
        for field in fields {
            assert!(
                s["required"].as_array().unwrap().contains(&json!(field)),
                "{object}.{field}"
            );
        }
    }
}

#[test]
fn owned_scope_ceiling_cannot_be_erased_or_expanded_by_matching_advice() {
    let (p, mut e) = (policy(), evidence());
    e.metadata.scope = Some(scope("jp"));
    let l = layout(&e);
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let a = compact_sample(&input, ScopedAdviceStageV1::Binding);
    let mut b = a.clone();
    b["s"] = json!("q");
    assert_eq!(
        input
            .compare_compact(&a.to_string(), &b.to_string())
            .unwrap(),
        ScopedConsistencyV1::AgreedUnverified
    );
    for table in [
        json!([[]]),
        json!([[{"k":"platform","v":["nimbus"]}]]),
        json!([[{"k":"platform","v":["nimbus"]},{"k":"region","v":null}]]),
        json!([[{"k":"platform","v":["nimbus"]},{"k":"region","v":["us"]}]]),
    ] {
        let mut x = a.clone();
        x["d"] = table;
        let mut y = x.clone();
        y["s"] = json!("q");
        assert_eq!(
            input
                .compare_compact(&x.to_string(), &y.to_string())
                .unwrap(),
            ScopedConsistencyV1::Unresolved
        );
    }
}

#[test]
fn unordered_distinct_facets_and_assertions_compare_but_duplicates_are_invalid() {
    let (p, e) = (policy(), evidence());
    let l = layout(&e);
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let mut a = advice(&input, ScopedAdviceStageV1::Binding);
    a.requirements.push(facet(AvailabilityRelation::Supported));
    let mut assertion = a.assertions[0].clone();
    assertion.facet.relation = ScopedRelationV1::Availability {
        relation: AvailabilityRelation::Available,
    };
    a.assertions.push(assertion);
    let mut b = a.clone();
    b.stage = ScopedAdviceStageV1::Qualification;
    b.requirements.reverse();
    b.assertions.reverse();
    assert_eq!(
        input.compare(&a, &b).unwrap(),
        ScopedConsistencyV1::AgreedUnverified
    );
    let mut dup = a.clone();
    dup.assertions.push(a.assertions[0].clone());
    assert!(input.compare(&dup, &b).is_err());
}

#[test]
fn structured_caller_requirements_remain_an_independent_constraint() {
    let (p, e) = (policy(), evidence());
    let l = layout(&e);
    let req = [
        facet(AvailabilityRelation::Available),
        facet(AvailabilityRelation::Supported),
    ];
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, Some(&req)).unwrap();
    let mut a = advice(&input, ScopedAdviceStageV1::Binding);
    a.requirements = req.iter().cloned().rev().collect();
    let mut b = a.clone();
    b.stage = ScopedAdviceStageV1::Qualification;
    b.requirements.reverse();
    assert_eq!(
        input.compare(&a, &b).unwrap(),
        ScopedConsistencyV1::AgreedUnverified
    );
    a.requirements.pop();
    b.requirements = a.requirements.clone();
    assert_eq!(
        input.compare(&a, &b).unwrap(),
        ScopedConsistencyV1::Unresolved
    );
}

#[test]
fn matching_unanchored_misinterpretation_is_explicitly_unverified() {
    let (p, e) = (policy(), evidence());
    let l = layout(&e);
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let mut a = compact_sample(&input, ScopedAdviceStageV1::Binding);
    a["d"] = json!([[]]);
    let mut b = a.clone();
    b["s"] = json!("q");
    // Both advisors lie in exactly the same way. This comparison has no
    // independent semantics; never interpret this outcome as authorization.
    assert_eq!(
        input
            .compare_compact(&a.to_string(), &b.to_string())
            .unwrap(),
        ScopedConsistencyV1::AgreedUnverified
    );
}

#[test]
fn independently_owned_source_roles_and_assertions_cannot_be_reinterpreted() {
    let (p, e) = (policy(), evidence());
    let l = layout(&e);
    let split = "Japan only.\n".len();
    let known = SourceScopeLayoutV1::capture(
        &e,
        vec![
            SourceScopePartV1 {
                span: SourceTextSpan {
                    start_byte: 0,
                    end_byte: split,
                },
                role: SourceScopeRoleV1::GoverningContext,
            },
            SourceScopePartV1 {
                span: SourceTextSpan {
                    start_byte: split,
                    end_byte: e.observation.len(),
                },
                role: SourceScopeRoleV1::Assertion,
            },
        ],
    )
    .unwrap();
    let unanchored = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let req = [facet(AvailabilityRelation::Available)];
    let expected = [ScopedAssertionV1 {
        facet: facet(AvailabilityRelation::GenerallyAvailable),
        assertion_parts: vec![1],
        governing_parts: vec![0],
    }];
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, Some(&req))
        .unwrap()
        .with_owned_source(ScopedOwnedSourceConstraintsV1 {
            layout: &known,
            assertions: &expected,
        })
        .unwrap();
    assert_ne!(input.input_sha256(), unanchored.input_sha256());
    let a = compact_sample(&input, ScopedAdviceStageV1::Binding);
    let mut b = a.clone();
    b["s"] = json!("q");
    assert_eq!(
        input
            .compare_compact(&a.to_string(), &b.to_string())
            .unwrap(),
        ScopedConsistencyV1::AgreedUnverified
    );
    for change in 0..3 {
        let mut x = a.clone();
        match change {
            0 => {
                x["p"] = json!(["a", "a"]);
                x["a"][0]["a"] = json!([0, 1]);
                x["a"][0]["g"] = json!([]);
            }
            1 => {
                x["d"] = json!([[],[{"k":"platform","v":["nimbus"]},{"k":"region","v":["jp"]}]]);
                x["r"][0]["d"] = json!(1);
            }
            _ => {
                x["a"][0]["f"]["r"] = json!("a");
            }
        }
        let mut y = x.clone();
        y["s"] = json!("q");
        assert_eq!(
            input
                .compare_compact(&x.to_string(), &y.to_string())
                .unwrap(),
            ScopedConsistencyV1::Unresolved,
            "{change}"
        );
    }
    let stale = compact_sample(&unanchored, ScopedAdviceStageV1::Binding);
    assert!(
        input
            .compare_compact(&stale.to_string(), &b.to_string())
            .is_err()
    );
    let request = input
        .request_compact(ScopedAdviceStageV1::Binding, None)
        .unwrap();
    assert!(!request.task.contains("owned_source"));
    let other = SourceScopeLayoutV1::unclassified(&e).unwrap();
    assert!(
        ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None)
            .unwrap()
            .with_owned_source(ScopedOwnedSourceConstraintsV1 {
                layout: &other,
                assertions: &expected
            })
            .is_err()
    );
}
