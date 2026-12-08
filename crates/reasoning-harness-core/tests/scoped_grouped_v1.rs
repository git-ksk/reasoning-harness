use reasoning_harness_core::{
    ApplicabilityScope, Evidence, EvidenceRelevanceTargetPolicy, ScopeCoverage, SourceTextSpan,
    SuppliedContextState,
    scoped_contract::*,
    source_scope::{SourceScopeLayoutV1, SourceScopePartV1, SourceScopeRoleV1 as Role},
};
use serde_json::json;

fn policy() -> EvidenceRelevanceTargetPolicy {
    serde_json::from_value(json!({
        "policy_id":"group-review","target_id":"t","target_question":"What remains when deleting without an ID on an enabled versioned store?",
        "entity":{"canonical_id":"store","canonical_name":"Store","aliases":[]},
        "relation":"general","identity_requirement":"allow_semantic_equivalent"
    })).unwrap()
}
const PARTS: [&str; 5] = [
    "Versioning enabled.\n",
    "Delete without an ID.\n",
    "Earlier versions remain.\n",
    "Delete with an ID.\n",
    "The selected version is removed.",
];
fn source() -> (Evidence, SourceScopeLayoutV1) {
    let e = Evidence {
        id: "e".into(),
        source: "synthetic:group".into(),
        observation: PARTS.concat(),
        facts: Default::default(),
        metadata: Default::default(),
    };
    let mut start = 0;
    let parts = PARTS
        .iter()
        .map(|s| {
            let end = start + s.len();
            let p = SourceScopePartV1 {
                span: SourceTextSpan {
                    start_byte: start,
                    end_byte: end,
                },
                role: Role::Unclassified,
            };
            start = end;
            p
        })
        .collect();
    let l = SourceScopeLayoutV1::capture(&e, parts).unwrap();
    (e, l)
}
fn values(v: &str) -> ScopeCoverage {
    ScopeCoverage::Values {
        values: [v.into()].into_iter().collect(),
    }
}
fn scope(id: &str) -> ApplicabilityScope {
    [
        ("versioning".into(), values("enabled")),
        ("id".into(), values(id)),
    ]
    .into_iter()
    .collect()
}
fn facet(id: &str, value: Option<&str>) -> ScopedFacetV1 {
    ScopedFacetV1 {
        subject_id: "store".into(),
        relation: ScopedRelationV1::Atomic {
            key: "retention".into(),
        },
        value: value.map(str::to_owned),
        temporal_role: TemporalRole::Nominal,
        polarity: ScopedPolarityV1::Affirmative,
        modality: ScopedModalityV1::Asserted,
        scope: Some(scope(id)),
    }
}
fn advice(input: &ScopedInputV1<'_>, stage: ScopedAdviceStageV1) -> ScopedGroupedAdviceV1 {
    ScopedGroupedAdviceV1 {
        global_scope: Some(
            [("versioning".into(), values("enabled"))]
                .into_iter()
                .collect(),
        ),
        global_parts: vec![0],
        advice: ScopedAdviceV1 {
            input_sha256: input.grouped_input_sha256(),
            stage,
            question_complete: true,
            context_complete: true,
            requirements: vec![facet("absent", None)],
            part_roles: vec![
                Role::GoverningContext,
                Role::GoverningContext,
                Role::Assertion,
                Role::GoverningContext,
                Role::Assertion,
            ],
            assertions: vec![
                ScopedAssertionV1 {
                    facet: facet("absent", Some("retained")),
                    assertion_parts: vec![2],
                    governing_parts: vec![0, 1],
                },
                ScopedAssertionV1 {
                    facet: facet("present", Some("removed")),
                    assertion_parts: vec![4],
                    governing_parts: vec![0, 3],
                },
            ],
        },
    }
}
fn pair(input: &ScopedInputV1<'_>, a: &ScopedGroupedAdviceV1) -> ScopedGroupedComparisonV1 {
    let mut b = a.clone();
    b.advice.stage = ScopedAdviceStageV1::Qualification;
    input.compare_grouped(a, &b).unwrap()
}
#[test]
fn different_operation_is_excluded_only_by_scope_and_conditions_are_retained() {
    let p = policy();
    let (e, l) = source();
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let a = advice(&input, ScopedAdviceStageV1::Binding);
    let ScopedGroupedComparisonV1::AgreedUnverified { matches } = pair(&input, &a) else {
        panic!("expected scoped agreement")
    };
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].requirement_index, 0);
    assert_eq!(matches[0].assertion_index, 0);
    let text = matches[0]
        .source_spans
        .iter()
        .map(|s| &e.observation[s.start_byte..s.end_byte])
        .collect::<String>();
    assert_eq!(text, PARTS[..3].concat());
    assert_ne!(input.grouped_input_sha256(), input.input_sha256());
}
#[test]
fn unknown_overlap_missing_global_and_unclassified_context_block() {
    let p = policy();
    let (e, l) = source();
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    for change in 0..7 {
        let mut a = advice(&input, ScopedAdviceStageV1::Binding);
        match change {
            0 => a.advice.assertions[1].facet.scope = None,
            1 => a.advice.assertions[1].facet.scope = Some(scope("absent")),
            2 => {
                a.advice.assertions[1]
                    .facet
                    .scope
                    .as_mut()
                    .unwrap()
                    .remove("id");
            }
            3 => a.advice.assertions[0].governing_parts = vec![1],
            4 => a.global_scope = None,
            5 => {
                a.advice.assertions.pop();
                a.advice.part_roles[4] = Role::Contrast;
            }
            _ => {
                a.advice.assertions[1]
                    .facet
                    .scope
                    .as_mut()
                    .unwrap()
                    .insert("versioning".into(), values("suspended"));
            }
        }
        assert_eq!(
            pair(&input, &a),
            ScopedGroupedComparisonV1::Unresolved,
            "{change}"
        );
    }
}
#[test]
fn grouped_order_is_not_semantic_but_stage_and_digest_are() {
    let p = policy();
    let (e, l) = source();
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let a = advice(&input, ScopedAdviceStageV1::Binding);
    let mut b = a.clone();
    b.advice.stage = ScopedAdviceStageV1::Qualification;
    b.advice.assertions.reverse();
    assert!(matches!(
        input.compare_grouped(&a, &b).unwrap(),
        ScopedGroupedComparisonV1::AgreedUnverified { .. }
    ));
    assert!(input.compare_grouped(&a, &a).is_err());
    b.advice.input_sha256 = input.input_sha256().into();
    assert!(input.compare_grouped(&a, &b).is_err());
}
#[test]
fn partial_input_and_owned_requirements_preserve_prior_boundaries() {
    let p = policy();
    let (e, l) = source();
    let partial = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Partial, None).unwrap();
    assert_eq!(
        pair(&partial, &advice(&partial, ScopedAdviceStageV1::Binding)),
        ScopedGroupedComparisonV1::Unresolved
    );
    let owned = [facet("present", None)];
    let input =
        ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, Some(&owned)).unwrap();
    assert_eq!(
        pair(&input, &advice(&input, ScopedAdviceStageV1::Binding)),
        ScopedGroupedComparisonV1::Unresolved
    );
}

#[test]
fn requested_broad_scope_is_not_covered_by_separate_incompatible_alternatives() {
    let p = policy();
    let (e, l) = source();
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let mut a = advice(&input, ScopedAdviceStageV1::Binding);
    a.advice.requirements[0]
        .scope
        .as_mut()
        .unwrap()
        .insert("id".into(), ScopeCoverage::Any);
    assert_eq!(pair(&input, &a), ScopedGroupedComparisonV1::Unresolved);
    // Even equal results do not prove broad scope from an incomplete union.
    a.advice.assertions[1].facet.value = Some("retained".into());
    assert_eq!(pair(&input, &a), ScopedGroupedComparisonV1::Unresolved);
}

#[test]
fn alternatives_and_all_required_results_are_bound_to_original_parts() {
    let mut p = policy();
    p.target_question =
        "For an enabled versioned store, what remains with and without an ID?".into();
    let (e, l) = source();
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let mut a = advice(&input, ScopedAdviceStageV1::Binding);
    a.advice.requirements.push(facet("present", None));
    let ScopedGroupedComparisonV1::AgreedUnverified { matches } = pair(&input, &a) else {
        panic!("expected agreement")
    };
    assert_eq!(matches.len(), 2);
    let text = matches[1]
        .source_spans
        .iter()
        .map(|s| &e.observation[s.start_byte..s.end_byte])
        .collect::<String>();
    assert_eq!(text, [PARTS[0], PARTS[3], PARTS[4]].concat());
    let mut missing = a.clone();
    missing.advice.requirements.push(ScopedFacetV1 {
        relation: ScopedRelationV1::Atomic {
            key: "current_version_role".into(),
        },
        ..facet("absent", None)
    });
    assert_eq!(
        pair(&input, &missing),
        ScopedGroupedComparisonV1::Unresolved
    );
}

#[test]
fn unlinked_local_context_and_cross_group_reference_are_not_dropped() {
    let p = policy();
    let (e, l) = source();
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let mut a = advice(&input, ScopedAdviceStageV1::Binding);
    a.advice.assertions[1].governing_parts = vec![0];
    assert_eq!(pair(&input, &a), ScopedGroupedComparisonV1::Unresolved);
    let mut a = advice(&input, ScopedAdviceStageV1::Binding);
    a.advice.assertions[1].governing_parts = vec![0, 1, 3];
    assert_eq!(pair(&input, &a), ScopedGroupedComparisonV1::Unresolved);
}

#[test]
fn owned_roles_assertions_and_scope_ceiling_cannot_be_changed_in_alternative() {
    let p = policy();
    let (mut e, l) = source();
    e.metadata.scope = Some(
        [("versioning".into(), values("enabled"))]
            .into_iter()
            .collect(),
    );
    let base = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let expected = advice(&base, ScopedAdviceStageV1::Binding);
    let known = SourceScopeLayoutV1::capture(
        &e,
        l.validate(&e)
            .unwrap()
            .parts()
            .zip(&expected.advice.part_roles)
            .map(|((part, _), role)| SourceScopePartV1 {
                span: part.span.clone(),
                role: *role,
            })
            .collect(),
    )
    .unwrap();
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None)
        .unwrap()
        .with_owned_source(ScopedOwnedSourceConstraintsV1 {
            layout: &known,
            assertions: &expected.advice.assertions,
        })
        .unwrap();
    let mut a = advice(&input, ScopedAdviceStageV1::Binding);
    assert!(matches!(
        pair(&input, &a),
        ScopedGroupedComparisonV1::AgreedUnverified { .. }
    ));
    a.advice.assertions[1].facet.value = Some("retained".into());
    assert_eq!(pair(&input, &a), ScopedGroupedComparisonV1::Unresolved);
    let mut a = advice(&input, ScopedAdviceStageV1::Binding);
    a.advice.assertions[1]
        .facet
        .scope
        .as_mut()
        .unwrap()
        .insert("versioning".into(), ScopeCoverage::Any);
    assert_eq!(pair(&input, &a), ScopedGroupedComparisonV1::Unresolved);
}

#[test]
fn japanese_policy_and_noncontiguous_utf8_spans_preserve_exact_bytes() {
    let mut p = policy();
    p.target_question = "日本向けと海外向けの配送日数は？".into();
    let original = [
        "平日のみ。\n",
        "国内向け。\n",
        "翌日配送。\n",
        "海外向け。\n",
        "五日後配送。",
    ];
    let e = Evidence {
        id: "e".into(),
        source: "synthetic:shipping".into(),
        observation: original.concat(),
        facts: Default::default(),
        metadata: Default::default(),
    };
    let mut start = 0;
    let l = SourceScopeLayoutV1::capture(
        &e,
        original
            .iter()
            .map(|s| {
                let end = start + s.len();
                let part = SourceScopePartV1 {
                    span: SourceTextSpan {
                        start_byte: start,
                        end_byte: end,
                    },
                    role: Role::Unclassified,
                };
                start = end;
                part
            })
            .collect(),
    )
    .unwrap();
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let mut a = advice(&input, ScopedAdviceStageV1::Binding);
    a.global_scope = Some([("day".into(), values("weekday"))].into_iter().collect());
    let shipping = |region: &str, value: Option<&str>| ScopedFacetV1 {
        relation: ScopedRelationV1::Atomic {
            key: "delivery_days".into(),
        },
        scope: Some(
            [
                ("day".into(), values("weekday")),
                ("region".into(), values(region)),
            ]
            .into_iter()
            .collect(),
        ),
        value: value.map(str::to_owned),
        ..facet("absent", None)
    };
    a.advice.requirements = vec![shipping("domestic", None), shipping("international", None)];
    a.advice.assertions[0].facet = shipping("domestic", Some("1"));
    a.advice.assertions[1].facet = shipping("international", Some("5"));
    let ScopedGroupedComparisonV1::AgreedUnverified { matches } = pair(&input, &a) else {
        panic!("expected agreement")
    };
    let spans = &matches[1].source_spans;
    let actual = spans
        .iter()
        .map(|s| e.observation.get(s.start_byte..s.end_byte).unwrap())
        .collect::<String>();
    assert_eq!(actual, [original[0], original[3], original[4]].concat());
}

#[test]
fn positive_diagnostic_never_attests_common_semantic_error() {
    let p = policy();
    let (e, l) = source();
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let mut a = advice(&input, ScopedAdviceStageV1::Binding);
    // Both advisors agree on a false result. Original byte indices alone
    // cannot validate the relationship between the words and the value.
    a.advice.assertions[0].facet.value = Some("fabricated".into());
    assert!(matches!(
        pair(&input, &a),
        ScopedGroupedComparisonV1::AgreedUnverified { .. }
    ));
}

#[test]
fn availability_implication_does_not_treat_a_weaker_positive_as_conflicting() {
    let mut p = policy();
    p.target_question = "Is Store generally available and supported in Japan?".into();
    let texts = [
        "Japan only.\n",
        "Store is generally available.\n",
        "Store is supported.",
    ];
    let e = Evidence {
        id: "ga".into(),
        source: "synthetic:ga".into(),
        observation: texts.concat(),
        facts: Default::default(),
        metadata: Default::default(),
    };
    let mut start = 0;
    let l = SourceScopeLayoutV1::capture(
        &e,
        texts
            .iter()
            .map(|s| {
                let end = start + s.len();
                let part = SourceScopePartV1 {
                    span: SourceTextSpan {
                        start_byte: start,
                        end_byte: end,
                    },
                    role: Role::Unclassified,
                };
                start = end;
                part
            })
            .collect(),
    )
    .unwrap();
    let input = ScopedInputV1::new(&p, &e, &l, SuppliedContextState::Complete, None).unwrap();
    let sc: ApplicabilityScope = [("region".into(), values("jp"))].into_iter().collect();
    let availability = |relation| ScopedFacetV1 {
        relation: ScopedRelationV1::Availability { relation },
        value: None,
        temporal_role: TemporalRole::State,
        scope: Some(sc.clone()),
        ..facet("absent", None)
    };
    let ga = availability(AvailabilityRelation::GenerallyAvailable);
    let support = availability(AvailabilityRelation::Supported);
    let a = ScopedGroupedAdviceV1 {
        global_scope: Some(sc),
        global_parts: vec![0],
        advice: ScopedAdviceV1 {
            input_sha256: input.grouped_input_sha256(),
            stage: ScopedAdviceStageV1::Binding,
            question_complete: true,
            context_complete: true,
            requirements: vec![ga.clone(), support.clone()],
            part_roles: vec![Role::GoverningContext, Role::Assertion, Role::Assertion],
            assertions: vec![
                ScopedAssertionV1 {
                    facet: ga,
                    assertion_parts: vec![1],
                    governing_parts: vec![0],
                },
                ScopedAssertionV1 {
                    facet: support,
                    assertion_parts: vec![2],
                    governing_parts: vec![0],
                },
            ],
        },
    };
    assert!(matches!(
        pair(&input, &a),
        ScopedGroupedComparisonV1::AgreedUnverified { .. }
    ));
    let mut contradictory = a.clone();
    contradictory.advice.assertions[1].facet.polarity = ScopedPolarityV1::Negative;
    assert_eq!(
        pair(&input, &contradictory),
        ScopedGroupedComparisonV1::Unresolved
    );
    let mut wrong_time = a.clone();
    wrong_time.advice.assertions[1].facet.temporal_role = TemporalRole::Event;
    assert_eq!(
        pair(&input, &wrong_time),
        ScopedGroupedComparisonV1::Unresolved
    );
    let mut insufficient = a.clone();
    insufficient.advice.assertions.remove(0);
    insufficient.advice.assertions[0].assertion_parts = vec![1, 2];
    assert_eq!(
        pair(&input, &insufficient),
        ScopedGroupedComparisonV1::Unresolved
    );
}
