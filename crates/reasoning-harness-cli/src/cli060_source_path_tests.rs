// Provider-free characterization of captured evidence and a test-only Core bridge.
// Included inside candidate_json_tests to reuse its private scripted adapter.
// Test-only bridge from actual acquisition output to the already released Core.
// The explicit target policy is a host fixture, never derived from the model plan.
fn cli060_admitted_source_prototype(
    output: &NaturalOutput,
    policy: &reasoning_harness_core::EvidenceRelevanceTargetPolicy,
    hard_verification_required: bool,
    translation: Option<&str>,
) -> Result<reasoning_harness_core::ComposedQualifiedFinalization, String> {
    use reasoning_harness_core::*;
    let mut artifact = output.final_outcome.artifact.clone();
    let view = output
        .acquisition_coverage
        .as_ref()
        .ok_or("missing ledger")?;
    view.ledger.validate()?;
    if hard_verification_required
        || output.final_outcome.verdict == Verdict::Reject
        || !artifact.source_attribution.is_empty()
        || artifact.task != policy.target_question
        || !view.ledger.plan_admitted
    {
        return Err("ineligible target".into());
    }
    let [obligation] = view.ledger.targets.as_slice() else {
        return Err("single target required".into());
    };
    if obligation.target.id != policy.target_id
        || obligation.target.question != policy.target_question
    {
        return Err("target mismatch".into());
    }
    let [binding] = obligation.bindings.as_slice() else {
        return Err("single admitted binding required".into());
    };
    let mut matching = artifact
        .evidence
        .iter()
        .filter(|e| e.id == binding.evidence_id);
    let evidence = matching.next().ok_or("missing evidence")?;
    if matching.next().is_some() || answer_context::evidence_hash(evidence) != binding.evidence_sha256
        || !evidence.facts.is_empty() || evidence.metadata.provenance_class.as_deref().is_none_or(|p| matches!(p, "untrusted" | "untrusted_context"))
        || !output.resolution_rounds.iter().flat_map(|r| &r.attempts).any(|attempt| {
            attempt.status == ResolutionAttemptStatus::AppliedEvidence
                && attempt.admitted_evidence_ids.contains(&evidence.id)
                && matches!(&attempt.request.target, ResolutionTarget::InvestigationQuestion { target_id, question, .. } if target_id == &policy.target_id && question == &policy.target_question)
        }) {
        return Err("unbound or unadmitted evidence".into());
    }
    let candidate = EvidenceRelevanceCandidate {
        evidence_id: evidence.id.clone(),
        source_id: evidence.source.clone(),
        signals: vec![EvidenceRelevanceSignal {
            kind: EvidenceRelevanceSignalKind::Excerpt,
            text: evidence.observation.clone(),
        }],
    };
    // Simulated semantic output is intentionally overoptimistic even for wrong-platform
    // evidence. The real Core, not the fixture, decides disposition.
    let binding_request =
        build_evidence_relevance_binding_proposal_v5_request(policy, &candidate, Some(1))
            .map_err(|e| e.to_string())?;
    let qualification_request =
        build_evidence_local_qualification_v8_request(policy, &candidate, Some(2))
            .map_err(|e| e.to_string())?;
    assert!(binding_request.task.contains(&evidence.observation));
    assert!(qualification_request.task.contains(&evidence.observation));
    let binding_proposal = parse_evidence_relevance_binding_proposal(
        r#"{"target_binding":"exact","relation_binding":"exact"}"#,
    )
    .map_err(|e| e.to_string())?;
    let qualification = parse_evidence_local_qualification_v8(r#"{"identity_scope":"exact_target","relation_scope":"requested_relation","scope_risk":"none"}"#).map_err(|e|e.to_string())?;
    let assessment = materialize_evidence_relevance_v30(
        policy,
        &candidate,
        Some(&binding_proposal),
        Some(&qualification),
    )
    .map_err(|e| e.to_string())?;
    let target_ids = vec![policy.target_id.clone()];
    let binding_ids = vec!["admitted-source".to_string()];
    let source_binding = SourceAttributionBinding {
        id: binding_ids[0].clone(),
        target_id: policy.target_id.clone(),
        evidence_id: evidence.id.clone(),
        source_id: evidence.source.clone(),
        // Normalized Evidence has no source version / retrieval timestamp. Do not invent them.
        source_url: None,
        locator: None,
        retrieved_at_unix_seconds: None,
        source_version: None,
        span: SourceTextSpan {
            start_byte: 0,
            end_byte: evidence.observation.len(),
        },
    };
    artifact
        .source_attribution
        .targets
        .push(SourceAttributionTargetPolicy {
            policy_id: policy.policy_id.clone(),
            target_id: policy.target_id.clone(),
            target_question: policy.target_question.clone(),
            authority_ceiling: SourceAttributionAuthorityCeiling::ContextLocal,
            hard_verification_required,
        });
    if assessment.disposition == EvidenceRelevanceDisposition::Relevant {
        artifact.source_attribution.bindings.push(source_binding);
        let (proposal, review) = if let Some(statement) = translation {
            let allowed = [SourceAttributionTransformKind::Translation];
            build_source_attribution_proposal_request(
                &artifact,
                &policy.target_id,
                &binding_ids,
                &allowed,
                Some("ja"),
                Some(1024),
                Some(3),
            )
            .map_err(|e| e.to_string())?;
            let raw = serde_json::json!({"transform_kind":"translation","transformed_statement":statement,"source_language":"en"}).to_string();
            let proposal = parse_source_attribution_proposal(
                &raw,
                &policy.target_id,
                &binding_ids,
                &allowed,
                Some("ja"),
            )
            .map_err(|e| e.to_string())?;
            build_source_attribution_transform_assessment_request(
                &artifact,
                &proposal,
                Some(1024),
                Some(4),
            )
            .map_err(|e| e.to_string())?;
            let review = parse_source_attribution_transform_assessment(r#"{"binding_attributions":["attributable"],"support":"fully_supported","disposition":"preserved"}"#, &proposal).map_err(|e|e.to_string())?;
            (proposal, Some(review))
        } else {
            (
                SourceAttributionProposal {
                    target_id: policy.target_id.clone(),
                    binding_ids,
                    transform_kind: SourceAttributionTransformKind::ExactQuote,
                    transformed_statement: None,
                    source_language: None,
                    output_language: None,
                },
                None,
            )
        };
        let (accepted, claim) = materialize_source_attributed_claim(
            &artifact,
            "admitted-claim",
            review.as_ref().map(|_| "admitted-assessment"),
            &proposal,
            review.as_ref(),
        )
        .map_err(|e| e.to_string())?;
        append_source_attributed_claim(&mut artifact, accepted, claim)
            .map_err(|e| e.to_string())?;
    }
    // Exact ordinary artifact data remain unchanged; source lane adds no hard claim.
    assert_eq!(artifact.evidence, output.final_outcome.artifact.evidence);
    assert_eq!(artifact.claims, output.final_outcome.artifact.claims);
    assert_eq!(
        artifact.verification_receipts,
        output.final_outcome.artifact.verification_receipts
    );
    assert!(validate_source_attribution_state(&artifact).is_empty());
    let source =
        finalize_source_attributed_answer(&artifact, &target_ids).map_err(|e| e.to_string())?;
    // Test explicit source-only target. Do NOT replace ordinary finalization or hard verdict.
    let composed = compose_qualified_finalization(None, source);
    let replay: ReasoningArtifact =
        serde_json::from_slice(&serde_json::to_vec(&artifact).unwrap()).unwrap();
    assert_eq!(
        composed,
        compose_qualified_finalization(
            None,
            finalize_source_attributed_answer(&replay, &target_ids).unwrap()
        )
    );
    Ok(composed)
}

#[tokio::test]
async fn cli060_captured_prose_ordinary_acquisition() {
    use reasoning_harness_core::ResolutionAttemptStatus;
    use reasoning_harness_core::{
        EvidenceRelevanceAssessmentBudget, EvidenceRelevanceIdentityRequirement,
        EvidenceRelevanceRelationKind, EvidenceRelevanceTargetPolicy,
        EvidenceTargetEntityIdentity,
    };
    let availability = "Is Quartz 5.3 generally available on Nimbus Cloud?";
    let operation = "Nimbus Vaultバージョニングが有効なバケットでversionIdを指定せずDELETEを実行すると、過去バージョンと削除マーカーはどう扱われますか？";
    let translation = "Nimbus Vaultのバージョニングが有効な場合、バージョンIDを指定しない削除リクエストでは、すべてのオブジェクトバージョンが保持されます。Nimbus Vaultは削除マーカーを挿入します。削除マーカーがオブジェクトの現在のバージョンになります。";
    for (label, question, source, observation, time, admitted, relevant, translated) in [
        (
            "applicable",
            availability,
            "fixture:manual",
            "Quartz 5.3 by Z.ai is now generally available on Nimbus Cloud.",
            1000,
            true,
            true,
            None,
        ),
        (
            "wrong-platform",
            availability,
            "fixture:manual",
            "Quartz 5.3 by Z.ai is now generally available on Harbor Cloud.",
            1000,
            true,
            false,
            None,
        ),
        (
            "stale",
            availability,
            "fixture:manual",
            "Quartz 5.3 by Z.ai is now generally available on Nimbus Cloud.",
            800,
            false,
            false,
            None,
        ),
        (
            "unknown-source",
            availability,
            "fixture:other",
            "Quartz 5.3 by Z.ai is now generally available on Nimbus Cloud.",
            1000,
            false,
            false,
            None,
        ),
        (
            "operation",
            operation,
            "fixture:manual",
            "With Nimbus Vault Versioning enabled, a delete request without a version ID retains all object versions. Nimbus Vault inserts a delete marker. The delete marker becomes the current version of the object.",
            1000,
            true,
            true,
            Some(translation),
        ),
        (
            "wrong-operation-owner",
            operation,
            "fixture:manual",
            "With Nimbus Vault Versioning enabled, a delete request without a version ID retains all object versions. Harbor Vault inserts a delete marker. The delete marker becomes the current version of the object.",
            1000,
            true,
            false,
            Some(translation),
        ),
    ] {
        let fact_key = if translated.is_some() { "vault.delete_without_version" } else { "quartz.ga" };
        let config = serde_json::json!({
            "schema_version": CLI_CONFIG_CONTRACT_ID,
            "resolution": {"investigation": {
                "max_targets":1, "max_rounds":1, "max_actions":1, "max_no_progress_rounds":1,
                "capabilities":[{
                    "id":"manual", "kind":"captured_evidence", "read_only":true,
                    "supported_fact_keys":[fact_key],
                    "evidence":[{"id":"snapshot-1", "source":source, "observation":observation, "facts":{},
                        "acquisition_metadata":{"observed_at_unix_seconds":time,"retrieved_at_unix_seconds":time,"claimed_authority_class":"primary"}}],
                    "admission":{"evaluation_time_unix_seconds":1010,"authority_ranks":{"primary":20},"minimum_authority_class":"primary",
                        "sources":{"fixture:manual":{"authority_class":"primary","max_age_seconds":60}}}
                }]
            }}
        });
        let path = synthetic_session_path("cli060-captured-prose");
        fs::write(&path, serde_json::to_vec(&config).unwrap()).unwrap();
        let candidate = r#"{"claims":[],"inferences":[]}"#;
        let plan = serde_json::json!({"targets":[{"id":"availability","question":question,"expected_fact_key":fact_key}]}).to_string();
        let render = r#"{"text":"No verified answer.","factual_claims":[]}"#;
        let mut responses = vec![
            metered_response(candidate, 10, 5),
            metered_response(&plan, 10, 5),
        ];
        if admitted {
            responses.push(metered_response(candidate, 10, 5));
        }
        responses.push(metered_response(render, 10, 5));
        let adapter = StructuredCapabilityFallbackAdapter::with_responses(responses);
        let requests = adapter.requests.clone();
        let result = execute_natural_inner(
            NaturalArgs {
                task: Some(question.into()),
                config: Some(path.clone()),
                evaluation_isolated_config: true,
                provider: Some(Provider::Google),
                model: Some("test-model".into()),
                format: Some(OutputFormat::Json),
                ..Default::default()
            },
            None,
            SubprocessCancellation::default(),
            Arc::default(),
            |_, _| {
                Ok(LiveGenerator::Test(DiagnosticTestAdapter(Box::new(
                    adapter,
                ))))
            },
        )
        .await;
        fs::remove_file(path).unwrap();
        let mut output = result.unwrap();
        let seen = requests.lock().unwrap();
        let artifact = &output.final_outcome.artifact;
        let attempts = output
            .resolution_rounds
            .iter()
            .flat_map(|r| &r.attempts)
            .collect::<Vec<_>>();
        let view = output.acquisition_coverage.as_ref().unwrap();
        eprintln!(
            "captured_prose {label}: status={:?}, hard={:?}, calls={}, attempts={:?}, coverage={:?}",
            output.finalization.status,
            output.final_outcome.verdict,
            seen.len(),
            attempts.iter().map(|a| a.status).collect::<Vec<_>>(),
            view.targets
        );
        assert_eq!(attempts.len(), 1);
        assert_eq!(
            attempts[0].status == ResolutionAttemptStatus::AppliedEvidence,
            admitted
        );
        assert_eq!(seen.len(), if admitted { 4 } else { 3 });
        assert_eq!(output.final_outcome.verdict, Verdict::Unknown);
        assert_eq!(output.finalization.status, FinalizationStatus::Unresolved);
        assert!(artifact.source_attribution.is_empty());
        assert!(view.selected_claims.is_empty());
        assert!(!view.plan_answer_complete);
        assert_eq!(view.ledger.targets[0].bindings.len(), usize::from(admitted));
        if admitted {
            let evidence = artifact
                .evidence
                .iter()
                .find(|e| e.id == "snapshot-1")
                .unwrap();
            assert_eq!(evidence.observation, observation);
            assert_eq!(evidence.source, source);
            assert!(evidence.facts.is_empty());
            assert_eq!(
                evidence.metadata.provenance_class.as_deref(),
                Some("primary")
            );
            assert_eq!(
                view.ledger.targets[0].bindings[0].evidence_sha256,
                answer_context::evidence_hash(evidence)
            );
            assert_eq!(
                view.targets[0].disposition,
                acquisition_coverage::Disposition::Unverified
            );
        } else {
            assert!(artifact.evidence.iter().all(|e| e.id != "snapshot-1"));
            assert_eq!(
                view.targets[0].disposition,
                acquisition_coverage::Disposition::NotAcquired
            );
        }
        let policy = EvidenceRelevanceTargetPolicy {
            policy_id: "cli060-prototype-v1".into(),
            target_id: "availability".into(),
            target_question: question.into(),
            entity: Some(EvidenceTargetEntityIdentity {
                canonical_id: "fixture-target".into(),
                canonical_name: if translated.is_some() {
                    "Nimbus Vault Versioning"
                } else {
                    "Quartz 5.3"
                }
                .into(),
                aliases: if translated.is_some() {
                    vec![]
                } else {
                    vec!["Nimbus Cloud Quartz 5.3".into()]
                },
            }),
            relation: if translated.is_some() {
                EvidenceRelevanceRelationKind::General
            } else {
                EvidenceRelevanceRelationKind::ChangeOrLaunch
            },
            identity_requirement: EvidenceRelevanceIdentityRequirement::AllowSemanticEquivalent,
            assessment_budget: EvidenceRelevanceAssessmentBudget {
                max_model_attempts: 2,
                max_tokens: 1024,
                max_elapsed_ms: 720000,
            },
        };
        let result = cli060_admitted_source_prototype(&output, &policy, false, translated);
        if admitted {
            let composed = result.unwrap();
            eprintln!(
                "captured_prose bridge {label}: {:?}, citations={}",
                composed.status,
                composed.source_attribution.citations.len()
            );
            assert_eq!(
                composed.status,
                if relevant {
                    FinalizationStatus::QualifiedPartialAnswer
                } else {
                    FinalizationStatus::Unresolved
                }
            );
            assert_eq!(
                composed.source_attribution.citations.len(),
                usize::from(relevant)
            );
            if relevant {
                let citation = &composed.source_attribution.citations[0];
                assert_eq!(citation.evidence_id, "snapshot-1");
                assert_eq!(citation.source_id, source);
                assert!(citation.source_version.is_none());
                assert!(citation.retrieved_at_unix_seconds.is_none());
                assert!(
                    composed
                        .text
                        .as_deref()
                        .unwrap()
                        .contains(translated.unwrap_or(observation))
                );
            }
            assert!(
                cli060_admitted_source_prototype(&output, &policy, true, translated).is_err()
            );
            let mut wrong_policy = policy.clone();
            wrong_policy.target_question.push_str(" changed");
            assert!(
                cli060_admitted_source_prototype(&output, &wrong_policy, false, translated)
                    .is_err()
            );
            if relevant && translated.is_some() {
                assert!(cli060_admitted_source_prototype(&output, &policy, false, Some("100個のバージョンが保持されます。")).is_err());
            }
            // A mismatched ledger hash cannot be repaired by the model or by source semantics.
            let hash = &mut output.acquisition_coverage.as_mut().unwrap().ledger.targets[0].bindings[0].evidence_sha256;
            let original = std::mem::replace(hash, "0".repeat(64));
            assert!(cli060_admitted_source_prototype(&output, &policy, false, translated).is_err());
            output.acquisition_coverage.as_mut().unwrap().ledger.targets[0].bindings[0].evidence_sha256 = original;
            // Same bytes under a different target or source ID remain inadmissible.
            output.final_outcome.artifact.evidence.iter_mut().find(|e|e.id=="snapshot-1").unwrap().source.push_str(":changed");
            assert!(cli060_admitted_source_prototype(&output, &policy, false, translated).is_err());
        } else {
            assert!(result.is_err());
        }
    }
}
