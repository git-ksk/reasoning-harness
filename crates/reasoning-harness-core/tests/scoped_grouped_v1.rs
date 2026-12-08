use reasoning_harness_core::{
    Evidence, EvidenceRelevanceTargetPolicy, SourceTextSpan, SuppliedContextState,
    ApplicabilityScope, ScopeCoverage, scoped_contract::*,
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
const PARTS: [&str;5] = [
    "Versioning enabled.\n", "Delete without an ID.\n",
    "Earlier versions remain.\n", "Delete with an ID.\n", "The selected version is removed.",
];
fn source() -> (Evidence,SourceScopeLayoutV1) {
    let e=Evidence{id:"e".into(),source:"synthetic:group".into(),observation:PARTS.concat(),facts:Default::default(),metadata:Default::default()};
    let mut start=0;
    let parts=PARTS.iter().map(|s| {let end=start+s.len();let p=SourceScopePartV1{span:SourceTextSpan{start_byte:start,end_byte:end},role:Role::Unclassified};start=end;p}).collect();
    let l=SourceScopeLayoutV1::capture(&e,parts).unwrap();(e,l)
}
fn values(v:&str)->ScopeCoverage { ScopeCoverage::Values{values:[v.into()].into_iter().collect()} }
fn scope(id:&str)->ApplicabilityScope {
    [("versioning".into(),values("enabled")),("id".into(),values(id))].into_iter().collect()
}
fn facet(id:&str,value:Option<&str>)->ScopedFacetV1 {
    ScopedFacetV1{subject_id:"store".into(),relation:ScopedRelationV1::Atomic{key:"retention".into()},value:value.map(str::to_owned),
        temporal_role:TemporalRole::Nominal,polarity:ScopedPolarityV1::Affirmative,modality:ScopedModalityV1::Asserted,scope:Some(scope(id))}
}
fn advice(input:&ScopedInputV1<'_>,stage:ScopedAdviceStageV1)->ScopedGroupedAdviceV1 {
    ScopedGroupedAdviceV1{
        global_scope:Some([("versioning".into(),values("enabled"))].into_iter().collect()),
        global_parts:vec![0],
        advice:ScopedAdviceV1{input_sha256:input.grouped_input_sha256(),stage,question_complete:true,context_complete:true,
            requirements:vec![facet("absent",None)],part_roles:vec![Role::GoverningContext,Role::GoverningContext,Role::Assertion,Role::GoverningContext,Role::Assertion],
            assertions:vec![
                ScopedAssertionV1{facet:facet("absent",Some("retained")),assertion_parts:vec![2],governing_parts:vec![0,1]},
                ScopedAssertionV1{facet:facet("present",Some("removed")),assertion_parts:vec![4],governing_parts:vec![0,3]},
            ]}
    }
}
fn pair(input:&ScopedInputV1<'_>,a:&ScopedGroupedAdviceV1)->ScopedGroupedComparisonV1 {
    let mut b=a.clone();b.advice.stage=ScopedAdviceStageV1::Qualification;
    input.compare_grouped(a,&b).unwrap()
}
#[test]
fn different_operation_is_excluded_only_by_scope_and_conditions_are_retained() {
    let p=policy();let (e,l)=source();let input=ScopedInputV1::new(&p,&e,&l,SuppliedContextState::Complete,None).unwrap();
    let a=advice(&input,ScopedAdviceStageV1::Binding);
    let ScopedGroupedComparisonV1::AgreedUnverified{matches}=pair(&input,&a) else{panic!("expected scoped agreement")};
    assert_eq!(matches.len(),1);
    assert_eq!(matches[0].requirement_index,0);assert_eq!(matches[0].assertion_index,0);
    let text=matches[0].source_spans.iter().map(|s| &e.observation[s.start_byte..s.end_byte]).collect::<String>();
    assert_eq!(text,PARTS[..3].concat());
    assert_ne!(input.grouped_input_sha256(),input.input_sha256());
}
#[test]
fn unknown_overlap_missing_global_and_unclassified_context_block() {
    let p=policy();let (e,l)=source();let input=ScopedInputV1::new(&p,&e,&l,SuppliedContextState::Complete,None).unwrap();
    for change in 0..7 {
        let mut a=advice(&input,ScopedAdviceStageV1::Binding);
        match change {
            0=>a.advice.assertions[1].facet.scope=None,
            1=>a.advice.assertions[1].facet.scope=Some(scope("absent")),
            2=>{a.advice.assertions[1].facet.scope.as_mut().unwrap().remove("id");},
            3=>a.advice.assertions[0].governing_parts=vec![1],
            4=>a.global_scope=None,
            5=>{a.advice.assertions.pop();a.advice.part_roles[4]=Role::Contrast;},
            _=>{a.advice.assertions[1].facet.scope.as_mut().unwrap().insert("versioning".into(),values("suspended"));},
        }
        assert_eq!(pair(&input,&a),ScopedGroupedComparisonV1::Unresolved,"{change}");
    }
}
#[test]
fn grouped_order_is_not_semantic_but_stage_and_digest_are() {
    let p=policy();let(e,l)=source();let input=ScopedInputV1::new(&p,&e,&l,SuppliedContextState::Complete,None).unwrap();
    let a=advice(&input,ScopedAdviceStageV1::Binding);let mut b=a.clone();b.advice.stage=ScopedAdviceStageV1::Qualification;
    b.advice.assertions.reverse();
    assert!(matches!(input.compare_grouped(&a,&b).unwrap(),ScopedGroupedComparisonV1::AgreedUnverified{..}));
    assert!(input.compare_grouped(&a,&a).is_err());
    b.advice.input_sha256=input.input_sha256().into();
    assert!(input.compare_grouped(&a,&b).is_err());
}
#[test]
fn partial_input_and_owned_requirements_preserve_prior_boundaries() {
    let p=policy();let(e,l)=source();
    let partial=ScopedInputV1::new(&p,&e,&l,SuppliedContextState::Partial,None).unwrap();
    assert_eq!(pair(&partial,&advice(&partial,ScopedAdviceStageV1::Binding)),ScopedGroupedComparisonV1::Unresolved);
    let owned=[facet("present",None)];
    let input=ScopedInputV1::new(&p,&e,&l,SuppliedContextState::Complete,Some(&owned)).unwrap();
    assert_eq!(pair(&input,&advice(&input,ScopedAdviceStageV1::Binding)),ScopedGroupedComparisonV1::Unresolved);
}
