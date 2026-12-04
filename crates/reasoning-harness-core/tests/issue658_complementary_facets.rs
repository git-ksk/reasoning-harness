//! Prospective #658 controls, separate from the frozen historical runner.
use reasoning_harness_core::{
    Evidence, EvidenceMetadata, ReasoningArtifact, SourceAttributionAuthorityCeiling,
    SourceAttributionBinding, SourceAttributionProposal, SourceAttributionState,
    SourceAttributionTargetPolicy, SourceAttributionTransformKind, SourceReconciliationStatus,
    SourceTextSpan, append_source_attributed_claim, finalize_source_attributed_answer,
    materialize_source_attributed_claim, reconcile_source_attributed_targets,
    validate_source_attribution_state,
};

fn build(pairs: &[(&str, &str, &str)]) -> ReasoningArtifact {
    let mut artifact = ReasoningArtifact {
        task: "Quote only two fictional feature statements for each target.".into(),
        ..Default::default()
    };
    artifact.source_attribution = SourceAttributionState {
        targets: ["alpha", "beta"]
            .into_iter()
            .map(|id| SourceAttributionTargetPolicy {
                target_id: id.into(),
                policy_id: format!("frozen-target-{id}"),
                target_question: format!("What do admitted sources say about {id}?"),
                authority_ceiling: SourceAttributionAuthorityCeiling::SourceLocal,
                hard_verification_required: false,
            })
            .collect(),
        ..Default::default()
    };
    for (index, (target, _kind, statement)) in pairs.iter().enumerate() {
        let evidence_id = format!("e-{index}");
        let source_id = format!("s-{index}");
        let binding_id = format!("b-{index}");
        artifact.evidence.push(Evidence {
            id: evidence_id.clone(),
            source: source_id.clone(),
            observation: (*statement).into(),
            facts: Default::default(),
            metadata: EvidenceMetadata::default(),
        });
        artifact
            .source_attribution
            .bindings
            .push(SourceAttributionBinding {
                id: binding_id.clone(),
                target_id: (*target).into(),
                evidence_id,
                source_id,
                source_url: None,
                locator: None,
                retrieved_at_unix_seconds: Some(1_800_000_000),
                source_version: Some("fictional-r1".into()),
                span: SourceTextSpan {
                    start_byte: 0,
                    end_byte: statement.len(),
                },
            });
        let (_, claim) = materialize_source_attributed_claim(
            &artifact,
            format!("c-{index}"),
            None,
            &SourceAttributionProposal {
                target_id: (*target).into(),
                binding_ids: vec![binding_id],
                transform_kind: SourceAttributionTransformKind::ExactQuote,
                transformed_statement: None,
                source_language: Some("en".into()),
                output_language: Some("en".into()),
            },
            None,
        )
        .unwrap();
        append_source_attributed_claim(&mut artifact, None, claim).unwrap();
    }
    assert!(validate_source_attribution_state(&artifact).is_empty());
    artifact
}
// #658 successor contrast; the frozen 14-case report remains unchanged.
#[test]
fn issue658_complementary_source_facets_preserve_coverage_and_authority() {
    let data = [
        (
            "alpha",
            "fiction",
            "Nimbus Relay retains earlier object versions.",
        ),
        (
            "beta",
            "fiction",
            "Nimbus Relay creates a marker as the current version.",
        ),
    ];
    let targets = vec!["alpha".to_string(), "beta".to_string()];
    for count in [1, 2] {
        let artifact = build(&data[..count]);
        let bytes = serde_json::to_vec(&artifact).unwrap();
        for selection in [targets.clone(), targets.iter().rev().cloned().collect()] {
            let view =
                reconcile_source_attributed_targets(&artifact, &selection, None, &[]).unwrap();
            assert_eq!(view.target_answers.len(), 2);
            assert_eq!(view.original.citations.len(), count);
            assert_eq!(
                view.original,
                finalize_source_attributed_answer(&artifact, &selection).unwrap()
            );
            for answer in &view.target_answers {
                let index = usize::from(answer.target_id == "beta");
                if index >= count {
                    assert_eq!(answer.status, SourceReconciliationStatus::Unresolved);
                    assert!(answer.original.citations.is_empty());
                    assert!(answer.original.text.is_none());
                } else {
                    assert_eq!(answer.status, SourceReconciliationStatus::Qualified);
                    assert_eq!(answer.original.citations.len(), 1);
                    assert_eq!(answer.original.citations[0].source_id, format!("s-{index}"));
                    assert_eq!(
                        answer.original.citations[0].evidence_id,
                        format!("e-{index}")
                    );
                    assert!(
                        answer
                            .original
                            .text
                            .as_ref()
                            .unwrap()
                            .contains(data[index].2)
                    );
                }
            }
            assert_eq!(bytes, serde_json::to_vec(&artifact).unwrap());
            assert!(artifact.claims.is_empty());
            assert!(artifact.verification_receipts.is_empty());
        }
    }
    for (statement, expected) in [
        (data[1].2, SourceReconciliationStatus::Conflict),
        (
            "Harbor Relay creates a marker as the current version.",
            SourceReconciliationStatus::Conflict,
        ),
        (data[0].2, SourceReconciliationStatus::Qualified),
    ] {
        let artifact = build(&[data[0], ("alpha", "fiction", statement)]);
        let view = reconcile_source_attributed_targets(&artifact, &targets, None, &[]).unwrap();
        assert_eq!(view.target_answers[0].status, expected);
        assert_eq!(view.target_answers[0].original.citations.len(), 2);
        assert_eq!(
            view.target_answers[1].status,
            SourceReconciliationStatus::Unresolved
        );
        assert!(view.target_answers[1].original.citations.is_empty());
        assert!(artifact.verification_receipts.is_empty());
    }
}
