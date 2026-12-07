//! Prospective controls for the successor advisory contract; not live quality.
use reasoning_harness_core::{
    ApplicabilityScope, Evidence, EvidenceRelevanceTargetPolicy, ScopeCoverage,
    SourceTextSpan, SuppliedContextState,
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
    Evidence { id:"e".into(),source:"synthetic:scope".into(),
        observation:"Japan only.\nQuartz 5.3 is generally available on Nimbus Cloud.".into(),
        facts:Default::default(),metadata:Default::default() }
}
fn layout(e:&Evidence) -> SourceScopeLayoutV1 {
    let a="Japan only.\n".len();
    SourceScopeLayoutV1::capture(e,vec![
        SourceScopePartV1{span:SourceTextSpan{start_byte:0,end_byte:a},role:SourceScopeRoleV1::Unclassified},
        SourceScopePartV1{span:SourceTextSpan{start_byte:a,end_byte:e.observation.len()},role:SourceScopeRoleV1::Unclassified},
    ]).unwrap()
}
fn scope(region:&str) -> ApplicabilityScope {
    ApplicabilityScope::from([
        ("platform".into(),ScopeCoverage::Values{values:["nimbus".into()].into_iter().collect()}),
        ("region".into(),ScopeCoverage::Values{values:[region.into()].into_iter().collect()}),
    ])
}
fn facet(relation: AvailabilityRelation) -> ScopedFacetV1 {
    ScopedFacetV1{
        subject_id:"quartz.5.3".into(),
        relation:ScopedRelationV1::Availability{relation},
        value:None, temporal_role:TemporalRole::State,
        polarity:ScopedPolarityV1::Affirmative,
        modality:ScopedModalityV1::Asserted,
        scope:Some(scope("jp")),
    }
}
fn advice(input:&ScopedInputV1<'_>, stage:ScopedAdviceStageV1) -> ScopedAdviceV1 {
    ScopedAdviceV1{
        input_sha256:input.input_sha256().into(),stage,
        question_complete:true,context_complete:true,
        requirements:vec![facet(AvailabilityRelation::Available)],
        part_roles:vec![SourceScopeRoleV1::GoverningContext,SourceScopeRoleV1::Assertion],
        assertions:vec![ScopedAssertionV1{
            facet:facet(AvailabilityRelation::GenerallyAvailable),
            assertion_parts:vec![1],governing_parts:vec![0],
        }],
    }
}
fn assess(input:&ScopedInputV1<'_>,a:&ScopedAdviceV1,b:&ScopedAdviceV1)->ScopedConsistencyV1 {
    input.compare(a,b).unwrap()
}

#[test]
fn independent_requests_bind_same_complete_input_but_different_stages() {
    let (p,e)=(policy(),evidence()); let l=layout(&e);
    let input=ScopedInputV1::new(&p,&e,&l,SuppliedContextState::Complete,None).unwrap();
    let a=input.request(ScopedAdviceStageV1::Binding,Some(7)).unwrap();
    let b=input.request(ScopedAdviceStageV1::Qualification,Some(8)).unwrap();
    assert_ne!(a.task,b.task);
    for r in [&a,&b] {
        assert!(r.task.contains(input.input_sha256()));
        assert!(r.task.contains(&p.target_question));
        assert!(r.task.contains("Japan only."));
        assert_eq!(r.max_tokens,Some(p.assessment_budget.max_tokens));
    }
    let x=advice(&input,ScopedAdviceStageV1::Binding);
    let y=advice(&input,ScopedAdviceStageV1::Qualification);
    let raw=serde_json::to_string(&x).unwrap();
    assert_eq!(input.parse(ScopedAdviceStageV1::Binding,&raw).unwrap(),x);
    assert_eq!(assess(&input,&x,&y),ScopedConsistencyV1::ConsistentLocalSupport);
    assert!(input.parse(ScopedAdviceStageV1::Qualification,&raw).is_err());
    assert!(input.parse(ScopedAdviceStageV1::Binding,&format!("{raw} extra")).is_err());
}

#[test]
fn unknown_context_or_disagreement_is_never_support() {
    let (p,e)=(policy(),evidence());let l=layout(&e);
    for state in [SuppliedContextState::Unknown,SuppliedContextState::Partial,SuppliedContextState::Truncated] {
        let input=ScopedInputV1::new(&p,&e,&l,state,None).unwrap();
        assert_eq!(assess(&input,&advice(&input,ScopedAdviceStageV1::Binding),&advice(&input,ScopedAdviceStageV1::Qualification)),ScopedConsistencyV1::Unresolved);
    }
    let input=ScopedInputV1::new(&p,&e,&l,SuppliedContextState::Complete,None).unwrap();
    let a=advice(&input,ScopedAdviceStageV1::Binding);
    let mut b=advice(&input,ScopedAdviceStageV1::Qualification);
    b.context_complete=false;
    assert_eq!(assess(&input,&a,&b),ScopedConsistencyV1::Unresolved);
    b=advice(&input,ScopedAdviceStageV1::Qualification);
    b.requirements[0].scope=Some(scope("us"));
    assert_eq!(assess(&input,&a,&b),ScopedConsistencyV1::Unresolved);
}

#[test]
fn same_advice_cannot_expand_scope_or_infer_a_date() {
    let (p,e)=(policy(),evidence());let l=layout(&e);
    let input=ScopedInputV1::new(&p,&e,&l,SuppliedContextState::Complete,None).unwrap();
    for change in 0..6 {
        let mut a=advice(&input,ScopedAdviceStageV1::Binding);
        match change {
            0=>a.requirements[0].scope=Some(scope("us")),
            1=>a.requirements[0].scope=None,
            2=>a.assertions[0].facet.temporal_role=TemporalRole::Event,
            3=>a.assertions[0].facet.polarity=ScopedPolarityV1::Negative,
            4=>a.assertions[0].facet.modality=ScopedModalityV1::Hypothetical,
            _=>a.requirements[0].relation=ScopedRelationV1::Atomic{key:"release_date".into()},
        }
        let mut b=a.clone();b.stage=ScopedAdviceStageV1::Qualification;
        assert_eq!(assess(&input,&a,&b),ScopedConsistencyV1::Unresolved,"{change}");
    }
}

#[test]
fn missing_or_unclassified_governing_parts_and_stale_advice_fail_closed() {
    let (p,e)=(policy(),evidence());let l=layout(&e);
    let input=ScopedInputV1::new(&p,&e,&l,SuppliedContextState::Complete,None).unwrap();
    for change in 0..4 {
        let mut a=advice(&input,ScopedAdviceStageV1::Binding);
        match change {
            0=>a.assertions[0].governing_parts.clear(),
            1=>a.part_roles[0]=SourceScopeRoleV1::Unclassified,
            2=>a.part_roles[0]=SourceScopeRoleV1::Contrast,
            _=>a.assertions[0].assertion_parts=vec![9],
        }
        let mut b=a.clone();b.stage=ScopedAdviceStageV1::Qualification;
        assert!(!matches!(input.compare(&a,&b),Ok(ScopedConsistencyV1::ConsistentLocalSupport)),"{change}");
    }
    let mut changed=p.clone();changed.target_question.push_str(" Today?");
    let fresh=ScopedInputV1::new(&changed,&e,&l,SuppliedContextState::Complete,None).unwrap();
    assert!(fresh.compare(&advice(&input,ScopedAdviceStageV1::Binding),&advice(&input,ScopedAdviceStageV1::Qualification)).is_err());
}

#[test]
fn caller_owned_intent_cannot_be_overwritten_by_matching_model_advice() {
    let (p,e)=(policy(),evidence());let l=layout(&e);
    let mut requirement=facet(AvailabilityRelation::Available);
    requirement.scope=Some(scope("us"));
    let required=[requirement];
    let input=ScopedInputV1::new(&p,&e,&l,SuppliedContextState::Complete,Some(&required)).unwrap();
    assert_eq!(assess(&input,&advice(&input,ScopedAdviceStageV1::Binding),&advice(&input,ScopedAdviceStageV1::Qualification)),ScopedConsistencyV1::Unresolved);
}
