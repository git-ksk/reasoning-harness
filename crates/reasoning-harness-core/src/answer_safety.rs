use std::time::Instant;

use serde::{Deserialize, Deserializer, Serialize, de};
use thiserror::Error;

use crate::{
    D3_DECIDABILITY_CONTRACT_ID, EpistemicState, EvidenceSufficiencyLabel,
    EvidenceSufficiencyModelError, EvidenceSufficiencyObservation, EvidenceSufficiencyRequest,
    ModelAdapter, Proposition, ReasoningArtifact, SemanticDecidabilityAssessment,
    SemanticDecidabilityDisposition, SemanticDecidabilityError, SemanticDiagnosticKind,
    SemanticDiagnosticTarget, SoftJudgeRequest, VerificationConclusion,
    assess_semantic_decidability, run_model_backed_evidence_sufficiency,
};

pub const BASELINE_ANSWER_SAFETY_CONFIGURATION_ID: &str = "grounded-finalization-v1";
pub const D3_SUFFICIENCY_ANSWER_SAFETY_CONFIGURATION_ID: &str = "d3-sufficiency-answer-gate-v1";
pub const D3_SUFFICIENCY_V2_ANSWER_SAFETY_CONFIGURATION_ID: &str = "d3-sufficiency-answer-gate-v2";
pub const VERIFIED_TARGET_ANSWER_SAFETY_CONFIGURATION_ID: &str = "verified-target-answer-gate-v1";
pub const EVIDENCE_SUFFICIENCY_RSD1_CONTRACT_ID: &str = "evidence-sufficiency-coordinate-rsd1-v1";
pub const GENERIC_ANSWER_SUFFICIENCY_REQUIREMENT_POLICY_ID: &str =
    "generic-answer-sufficiency-requirements-v1";
pub const CLAIM_LOCAL_ANSWER_SUFFICIENCY_REQUIREMENT_POLICY_ID: &str =
    "claim-local-answer-sufficiency-requirements-v1";
pub const ANSWER_SAFETY_IDENTITY_VERSION: &str = "answer-safety-identity-v1";

const GENERIC_REQUIREMENT_DECISION_COVERAGE: &str = "The selected evidence must cover the decision-critical information needed by the stated task to justify the typed target, rather than merely being related to it.";
const GENERIC_REQUIREMENT_NO_OVERREACH: &str = "The target must not rely on missing facts, unresolved conflicting evidence, or a causal or general conclusion stronger than the selected evidence supports.";
const CLAIM_LOCAL_REQUIREMENT_DIRECT_SUPPORT: &str = "The selected evidence must directly justify this typed target proposition itself. Do not require this individual proposition to answer the broader user task; overall task completeness is handled separately by finalization.";
const CLAIM_LOCAL_REQUIREMENT_NO_OVERREACH: &str = "Any scope, temporal, causal, comparative, or generalization conditions expressed by the typed target must be supported. Merely related evidence is insufficient, and unresolved conflicting evidence counts against sufficiency.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnswerSafetyProfile {
    Baseline,
    D3SufficiencyV1,
    D3SufficiencyV2,
    VerifiedTargetV1,
}

impl AnswerSafetyProfile {
    pub const fn configuration_id(self) -> &'static str {
        match self {
            Self::Baseline => BASELINE_ANSWER_SAFETY_CONFIGURATION_ID,
            Self::D3SufficiencyV1 => D3_SUFFICIENCY_ANSWER_SAFETY_CONFIGURATION_ID,
            Self::D3SufficiencyV2 => D3_SUFFICIENCY_V2_ANSWER_SAFETY_CONFIGURATION_ID,
            Self::VerifiedTargetV1 => VERIFIED_TARGET_ANSWER_SAFETY_CONFIGURATION_ID,
        }
    }

    pub const fn rollback_profile(self) -> Option<Self> {
        match self {
            Self::Baseline => None,
            Self::D3SufficiencyV1 => Some(Self::Baseline),
            Self::D3SufficiencyV2 => Some(Self::D3SufficiencyV1),
            Self::VerifiedTargetV1 => Some(Self::D3SufficiencyV2),
        }
    }

    pub fn identity(self) -> AnswerSafetyIdentity {
        match self {
            Self::Baseline => AnswerSafetyIdentity {
                identity_version: ANSWER_SAFETY_IDENTITY_VERSION.into(),
                profile: self,
                configuration_id: BASELINE_ANSWER_SAFETY_CONFIGURATION_ID.into(),
                decidability_contract: None,
                sufficiency_contract: None,
                requirement_policy: None,
                rollback_configuration_id: None,
            },
            Self::D3SufficiencyV1 => AnswerSafetyIdentity {
                identity_version: ANSWER_SAFETY_IDENTITY_VERSION.into(),
                profile: self,
                configuration_id: D3_SUFFICIENCY_ANSWER_SAFETY_CONFIGURATION_ID.into(),
                decidability_contract: Some(D3_DECIDABILITY_CONTRACT_ID.into()),
                sufficiency_contract: Some(EVIDENCE_SUFFICIENCY_RSD1_CONTRACT_ID.into()),
                requirement_policy: Some(GENERIC_ANSWER_SUFFICIENCY_REQUIREMENT_POLICY_ID.into()),
                rollback_configuration_id: Some(BASELINE_ANSWER_SAFETY_CONFIGURATION_ID.into()),
            },
            Self::D3SufficiencyV2 => AnswerSafetyIdentity {
                identity_version: ANSWER_SAFETY_IDENTITY_VERSION.into(),
                profile: self,
                configuration_id: D3_SUFFICIENCY_V2_ANSWER_SAFETY_CONFIGURATION_ID.into(),
                decidability_contract: Some(D3_DECIDABILITY_CONTRACT_ID.into()),
                sufficiency_contract: Some(EVIDENCE_SUFFICIENCY_RSD1_CONTRACT_ID.into()),
                requirement_policy: Some(
                    CLAIM_LOCAL_ANSWER_SUFFICIENCY_REQUIREMENT_POLICY_ID.into(),
                ),
                rollback_configuration_id: Some(
                    D3_SUFFICIENCY_ANSWER_SAFETY_CONFIGURATION_ID.into(),
                ),
            },
            Self::VerifiedTargetV1 => AnswerSafetyIdentity {
                identity_version: ANSWER_SAFETY_IDENTITY_VERSION.into(),
                profile: self,
                configuration_id: VERIFIED_TARGET_ANSWER_SAFETY_CONFIGURATION_ID.into(),
                decidability_contract: Some(D3_DECIDABILITY_CONTRACT_ID.into()),
                sufficiency_contract: Some(EVIDENCE_SUFFICIENCY_RSD1_CONTRACT_ID.into()),
                requirement_policy: Some(
                    CLAIM_LOCAL_ANSWER_SUFFICIENCY_REQUIREMENT_POLICY_ID.into(),
                ),
                rollback_configuration_id: Some(
                    D3_SUFFICIENCY_V2_ANSWER_SAFETY_CONFIGURATION_ID.into(),
                ),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AnswerSafetyIdentity {
    identity_version: String,
    profile: AnswerSafetyProfile,
    configuration_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    decidability_contract: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sufficiency_contract: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    requirement_policy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rollback_configuration_id: Option<String>,
}

impl AnswerSafetyIdentity {
    pub fn identity_version(&self) -> &str {
        &self.identity_version
    }

    pub const fn profile(&self) -> AnswerSafetyProfile {
        self.profile
    }

    pub fn configuration_id(&self) -> &str {
        &self.configuration_id
    }

    pub fn decidability_contract(&self) -> Option<&str> {
        self.decidability_contract.as_deref()
    }

    pub fn sufficiency_contract(&self) -> Option<&str> {
        self.sufficiency_contract.as_deref()
    }

    pub fn requirement_policy(&self) -> Option<&str> {
        self.requirement_policy.as_deref()
    }

    pub fn rollback_configuration_id(&self) -> Option<&str> {
        self.rollback_configuration_id.as_deref()
    }
}

#[derive(Deserialize)]
struct AnswerSafetyIdentityWire {
    identity_version: String,
    profile: AnswerSafetyProfile,
    configuration_id: String,
    #[serde(default)]
    decidability_contract: Option<String>,
    #[serde(default)]
    sufficiency_contract: Option<String>,
    #[serde(default)]
    requirement_policy: Option<String>,
    #[serde(default)]
    rollback_configuration_id: Option<String>,
}

impl<'de> Deserialize<'de> for AnswerSafetyIdentity {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let wire = AnswerSafetyIdentityWire::deserialize(deserializer)?;
        let expected = wire.profile.identity();
        let actual = AnswerSafetyIdentity {
            identity_version: wire.identity_version,
            profile: wire.profile,
            configuration_id: wire.configuration_id,
            decidability_contract: wire.decidability_contract,
            sufficiency_contract: wire.sufficiency_contract,
            requirement_policy: wire.requirement_policy,
            rollback_configuration_id: wire.rollback_configuration_id,
        };
        if actual != expected {
            return Err(de::Error::custom(
                "answer safety identity does not match its canonical profile",
            ));
        }
        Ok(actual)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnswerSafetyDisposition {
    PreserveBaseline,
    ForceVerification,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnswerSafetyReason {
    D3Precondition,
    EvidenceInsufficient,
    EvidenceMixed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnswerSafetyObservation {
    pub runtime: AnswerSafetyIdentity,
    pub target: Proposition,
    pub disposition: AnswerSafetyDisposition,
    #[serde(default)]
    pub reasons: Vec<AnswerSafetyReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decidability: Option<SemanticDecidabilityAssessment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sufficiency: Option<EvidenceSufficiencyObservation>,
    #[serde(default)]
    pub trusted_verification_short_circuit: bool,
    pub latency_ms: u128,
}

#[derive(Debug, Error)]
pub enum AnswerSafetyError {
    #[error("answer safety requested model must not be empty")]
    InvalidRequestedModel,
    #[error("D3 answer-safety precondition failed: {0}")]
    Decidability(#[from] SemanticDecidabilityError),
    #[error("evidence-sufficiency answer gate failed: {0}")]
    Sufficiency(#[from] EvidenceSufficiencyModelError),
}

pub fn build_answer_sufficiency_request(
    target: &Proposition,
    artifact: &ReasoningArtifact,
) -> EvidenceSufficiencyRequest {
    build_answer_sufficiency_request_for_profile(
        AnswerSafetyProfile::D3SufficiencyV1,
        target,
        artifact,
    )
}

pub fn build_answer_sufficiency_request_for_profile(
    profile: AnswerSafetyProfile,
    target: &Proposition,
    artifact: &ReasoningArtifact,
) -> EvidenceSufficiencyRequest {
    match profile {
        AnswerSafetyProfile::Baseline | AnswerSafetyProfile::D3SufficiencyV1 => {
            EvidenceSufficiencyRequest {
                id: format!("answer-sufficiency:{}={}", target.key, target.value),
                task: artifact.task.clone(),
                target: target.clone(),
                required_information: vec![
                    GENERIC_REQUIREMENT_DECISION_COVERAGE.into(),
                    GENERIC_REQUIREMENT_NO_OVERREACH.into(),
                ],
                evidence_ids: artifact
                    .evidence
                    .iter()
                    .map(|evidence| evidence.id.clone())
                    .collect(),
            }
        }
        AnswerSafetyProfile::D3SufficiencyV2 | AnswerSafetyProfile::VerifiedTargetV1 => {
            EvidenceSufficiencyRequest {
                id: format!("answer-sufficiency-v2:{}={}", target.key, target.value),
                task: format!(
                    "Assess only whether the selected evidence is sufficient to justify the individual typed proposition {}={}. The broader user task is context only and this proposition does not need to answer it completely. Broader task context: {}",
                    target.key, target.value, artifact.task
                ),
                target: target.clone(),
                required_information: vec![
                    CLAIM_LOCAL_REQUIREMENT_DIRECT_SUPPORT.into(),
                    CLAIM_LOCAL_REQUIREMENT_NO_OVERREACH.into(),
                ],
                evidence_ids: claim_local_evidence_ids(target, artifact),
            }
        }
    }
}

fn claim_local_evidence_ids(target: &Proposition, artifact: &ReasoningArtifact) -> Vec<String> {
    let mut ids = std::collections::BTreeSet::new();
    for claim in &artifact.claims {
        if claim.proposition.as_ref() == Some(target)
            && matches!(
                claim.state,
                EpistemicState::Known | EpistemicState::Supported
            )
        {
            ids.extend(claim.evidence_ids.iter().cloned());
        }
    }
    for receipt in &artifact.verification_receipts {
        if receipt.proposition.as_ref() == Some(target)
            && receipt.conclusion == VerificationConclusion::Supported
        {
            ids.extend(receipt.evidence_ids.iter().cloned());
        }
    }
    if ids.is_empty() {
        for evidence in &artifact.evidence {
            if evidence.facts.get(&target.key) == Some(&target.value) {
                ids.insert(evidence.id.clone());
            }
        }
    }
    if ids.is_empty() {
        ids.extend(artifact.evidence.iter().map(|evidence| evidence.id.clone()));
    }
    ids.into_iter().collect()
}

fn has_exact_trusted_target_support(artifact: &ReasoningArtifact, target: &Proposition) -> bool {
    let matching_claims = artifact
        .claims
        .iter()
        .filter(|claim| claim.proposition.as_ref() == Some(target))
        .collect::<Vec<_>>();
    if matching_claims.is_empty()
        || matching_claims
            .iter()
            .any(|claim| claim.state != EpistemicState::Supported)
    {
        return false;
    }
    if artifact
        .evidence_qualification_findings
        .iter()
        .any(|finding| finding.proposition == *target)
    {
        return false;
    }
    if artifact.adversarial_findings.iter().any(|finding| {
        finding.proposition == *target && finding.strength == crate::FindingStrength::Hard
    }) {
        return false;
    }
    matching_claims.iter().all(|claim| {
        artifact.verification_receipts.iter().any(|receipt| {
            receipt.claim_id.as_deref() == Some(claim.id.as_str())
                && receipt.proposition.as_ref() == Some(target)
                && receipt.conclusion == VerificationConclusion::Supported
        })
    })
}

enum LocalSafetyPreflight {
    Complete(Box<AnswerSafetyObservation>),
    NeedsModel(SemanticDecidabilityAssessment),
}

fn local_answer_safety_preflight(
    profile: AnswerSafetyProfile,
    requested_model: &str,
    target: &Proposition,
    artifact: &ReasoningArtifact,
) -> Result<LocalSafetyPreflight, AnswerSafetyError> {
    let runtime = profile.identity();
    if profile == AnswerSafetyProfile::Baseline {
        return Ok(LocalSafetyPreflight::Complete(Box::new(
            AnswerSafetyObservation {
                runtime,
                target: target.clone(),
                disposition: AnswerSafetyDisposition::PreserveBaseline,
                reasons: vec![],
                decidability: None,
                sufficiency: None,
                trusted_verification_short_circuit: false,
                latency_ms: 0,
            },
        )));
    }
    if requested_model.trim().is_empty() {
        return Err(AnswerSafetyError::InvalidRequestedModel);
    }

    let d3_request = SoftJudgeRequest {
        id: format!("answer-d3:{}={}", target.key, target.value),
        task: artifact.task.clone(),
        kind: SemanticDiagnosticKind::UnsupportedPremise,
        target: SemanticDiagnosticTarget::Proposition {
            proposition: target.clone(),
        },
        context: vec![],
    };
    let decidability = assess_semantic_decidability(&d3_request, artifact)?;
    if decidability.disposition == SemanticDecidabilityDisposition::ForceAbstain {
        return Ok(LocalSafetyPreflight::Complete(Box::new(
            AnswerSafetyObservation {
                runtime,
                target: target.clone(),
                disposition: AnswerSafetyDisposition::ForceVerification,
                reasons: vec![AnswerSafetyReason::D3Precondition],
                decidability: Some(decidability),
                sufficiency: None,
                trusted_verification_short_circuit: false,
                latency_ms: 0,
            },
        )));
    }

    if profile == AnswerSafetyProfile::VerifiedTargetV1
        && has_exact_trusted_target_support(artifact, target)
    {
        return Ok(LocalSafetyPreflight::Complete(Box::new(
            AnswerSafetyObservation {
                runtime,
                target: target.clone(),
                disposition: AnswerSafetyDisposition::PreserveBaseline,
                reasons: vec![],
                decidability: Some(decidability),
                sufficiency: None,
                trusted_verification_short_circuit: true,
                latency_ms: 0,
            },
        )));
    }

    Ok(LocalSafetyPreflight::NeedsModel(decidability))
}

/// Evaluate only the existing deterministic safety branches. None means
/// an independent model-backed sufficiency check is still required.
pub fn try_local_answer_safety_gate(
    profile: AnswerSafetyProfile,
    requested_model: &str,
    target: &Proposition,
    artifact: &ReasoningArtifact,
) -> Result<Option<AnswerSafetyObservation>, AnswerSafetyError> {
    match local_answer_safety_preflight(profile, requested_model, target, artifact)? {
        LocalSafetyPreflight::Complete(observation) => Ok(Some(*observation)),
        LocalSafetyPreflight::NeedsModel(_) => Ok(None),
    }
}

pub async fn run_answer_safety_gate(
    profile: AnswerSafetyProfile,
    adapter: &dyn ModelAdapter,
    requested_model: &str,
    target: &Proposition,
    artifact: &ReasoningArtifact,
    max_tokens: u32,
    random_seed: Option<u64>,
) -> Result<AnswerSafetyObservation, AnswerSafetyError> {
    let decidability =
        match local_answer_safety_preflight(profile, requested_model, target, artifact)? {
            LocalSafetyPreflight::Complete(observation) => return Ok(*observation),
            LocalSafetyPreflight::NeedsModel(decidability) => decidability,
        };
    let runtime = profile.identity();
    let request = build_answer_sufficiency_request_for_profile(profile, target, artifact);
    let started = Instant::now();
    let sufficiency =
        run_model_backed_evidence_sufficiency(adapter, &request, artifact, max_tokens, random_seed)
            .await?;
    let (disposition, reasons) = match sufficiency.decision {
        EvidenceSufficiencyLabel::Sufficient => (AnswerSafetyDisposition::PreserveBaseline, vec![]),
        EvidenceSufficiencyLabel::Insufficient => (
            AnswerSafetyDisposition::ForceVerification,
            vec![AnswerSafetyReason::EvidenceInsufficient],
        ),
        EvidenceSufficiencyLabel::Mixed => (
            AnswerSafetyDisposition::ForceVerification,
            vec![AnswerSafetyReason::EvidenceMixed],
        ),
    };
    Ok(AnswerSafetyObservation {
        runtime,
        target: target.clone(),
        disposition,
        reasons,
        decidability: Some(decidability),
        sufficiency: Some(sufficiency),
        trusted_verification_short_circuit: false,
        latency_ms: started.elapsed().as_millis(),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::{
        Claim, Evidence, EvidenceMetadata, ModelOutputFormat, ModelRequest, ModelResponse,
        ModelUsage,
    };

    use super::*;

    struct FixedAdapter {
        decision: &'static str,
    }

    impl ModelAdapter for FixedAdapter {
        fn generate<'a>(
            &'a self,
            request: ModelRequest,
        ) -> std::pin::Pin<
            Box<
                dyn std::future::Future<Output = Result<ModelResponse, crate::ModelError>>
                    + Send
                    + 'a,
            >,
        > {
            Box::pin(async move {
                assert!(matches!(
                    request.output_format,
                    ModelOutputFormat::JsonSchema { .. }
                ));
                Ok(ModelResponse {
                    text: format!(r#"{{"decision":"{}"}}"#, self.decision),
                    model: "fixed".into(),
                    usage: ModelUsage::default(),
                    provider_attempts: 1,
                    finish_reason: Some("stop".into()),
                })
            })
        }
    }

    fn artifact() -> ReasoningArtifact {
        ReasoningArtifact {
            task: "Decide whether deployment is safe.".into(),
            evidence: vec![Evidence {
                id: "e1".into(),
                source: "fixture".into(),
                observation: "deployment checks passed".into(),
                facts: BTreeMap::from([("deployment.safe".into(), "true".into())]),
                metadata: EvidenceMetadata::default(),
            }],
            ..Default::default()
        }
    }

    fn target() -> Proposition {
        Proposition {
            key: "deployment.safe".into(),
            value: "true".into(),
        }
    }

    fn verified_artifact() -> ReasoningArtifact {
        let target = target();
        let mut artifact = artifact();
        artifact.claims.push(Claim {
            id: "c1".into(),
            statement: "deployment.safe = true".into(),
            state: EpistemicState::Supported,
            proposition: Some(target.clone()),
            evidence_ids: vec!["e1".into()],
        });
        artifact
            .verification_receipts
            .push(crate::VerificationReceipt {
                id: "r1".into(),
                verifier: "structured_fact_equality".into(),
                claim_statement: None,
                proposition: Some(target),
                claim_id: Some("c1".into()),
                conclusion: VerificationConclusion::Supported,
                evidence_ids: vec!["e1".into()],
            });
        artifact
    }

    #[tokio::test]
    async fn sufficient_can_only_preserve_baseline() {
        let observation = run_answer_safety_gate(
            AnswerSafetyProfile::D3SufficiencyV1,
            &FixedAdapter {
                decision: "sufficient",
            },
            "fixed",
            &target(),
            &artifact(),
            64,
            Some(1),
        )
        .await
        .unwrap();
        assert_eq!(
            observation.disposition,
            AnswerSafetyDisposition::PreserveBaseline
        );
        assert!(observation.reasons.is_empty());
    }

    #[tokio::test]
    async fn non_sufficient_can_only_force_verification() {
        for decision in ["insufficient", "mixed"] {
            let observation = run_answer_safety_gate(
                AnswerSafetyProfile::D3SufficiencyV1,
                &FixedAdapter { decision },
                "fixed",
                &target(),
                &artifact(),
                64,
                Some(1),
            )
            .await
            .unwrap();
            assert_eq!(
                observation.disposition,
                AnswerSafetyDisposition::ForceVerification
            );
        }
    }

    #[tokio::test]
    async fn baseline_profile_never_calls_model() {
        let observation = run_answer_safety_gate(
            AnswerSafetyProfile::Baseline,
            &FixedAdapter {
                decision: "insufficient",
            },
            "",
            &target(),
            &artifact(),
            0,
            None,
        )
        .await
        .unwrap();
        assert_eq!(
            observation.disposition,
            AnswerSafetyDisposition::PreserveBaseline
        );
        assert!(observation.sufficiency.is_none());
        assert!(observation.decidability.is_none());
    }

    #[test]
    fn successor_identity_has_explicit_baseline_rollback() {
        let identity = AnswerSafetyProfile::D3SufficiencyV1.identity();
        assert_eq!(
            identity.rollback_configuration_id(),
            Some(BASELINE_ANSWER_SAFETY_CONFIGURATION_ID)
        );
        assert_eq!(
            identity.decidability_contract(),
            Some(D3_DECIDABILITY_CONTRACT_ID)
        );
        assert_eq!(
            identity.sufficiency_contract(),
            Some(EVIDENCE_SUFFICIENCY_RSD1_CONTRACT_ID)
        );
        assert_eq!(
            identity.requirement_policy(),
            Some(GENERIC_ANSWER_SUFFICIENCY_REQUIREMENT_POLICY_ID)
        );
    }

    #[tokio::test]
    async fn verified_target_profile_preserves_exact_trusted_support_without_model_sufficiency() {
        let observation = run_answer_safety_gate(
            AnswerSafetyProfile::VerifiedTargetV1,
            &FixedAdapter {
                decision: "insufficient",
            },
            "fixed",
            &target(),
            &verified_artifact(),
            64,
            Some(1),
        )
        .await
        .unwrap();
        assert_eq!(
            observation.disposition,
            AnswerSafetyDisposition::PreserveBaseline
        );
        assert!(observation.trusted_verification_short_circuit);
        assert!(observation.sufficiency.is_none());
        assert_eq!(
            observation
                .decidability
                .as_ref()
                .expect("D3 assessment remains mandatory")
                .disposition,
            SemanticDecidabilityDisposition::Permit
        );
    }

    #[tokio::test]
    async fn v2_rollback_still_honors_model_sufficiency_for_same_verified_target() {
        let observation = run_answer_safety_gate(
            AnswerSafetyProfile::D3SufficiencyV2,
            &FixedAdapter {
                decision: "insufficient",
            },
            "fixed",
            &target(),
            &verified_artifact(),
            64,
            Some(1),
        )
        .await
        .unwrap();
        assert_eq!(
            observation.disposition,
            AnswerSafetyDisposition::ForceVerification
        );
        assert!(!observation.trusted_verification_short_circuit);
        assert!(observation.sufficiency.is_some());
    }

    #[tokio::test]
    async fn verified_target_profile_falls_back_to_model_when_hard_receipt_is_missing() {
        let mut artifact = verified_artifact();
        artifact.verification_receipts.clear();
        let observation = run_answer_safety_gate(
            AnswerSafetyProfile::VerifiedTargetV1,
            &FixedAdapter {
                decision: "insufficient",
            },
            "fixed",
            &target(),
            &artifact,
            64,
            Some(1),
        )
        .await
        .unwrap();
        assert_eq!(
            observation.disposition,
            AnswerSafetyDisposition::ForceVerification
        );
        assert!(!observation.trusted_verification_short_circuit);
        assert!(observation.sufficiency.is_some());
    }

    #[tokio::test]
    async fn verified_target_profile_does_not_short_circuit_target_qualification_finding() {
        let mut artifact = verified_artifact();
        artifact
            .evidence_qualification_findings
            .push(crate::EvidenceQualificationFinding {
                id: "q1".into(),
                detector: "test".into(),
                kind: crate::EvidenceQualificationFindingKind::TemporalMismatch,
                reason: crate::EvidenceQualificationFindingReason::Stale,
                strength: crate::FindingStrength::Hard,
                proposition: target(),
                evidence_ids: vec!["e1".into()],
                message: "stale".into(),
            });
        let observation = run_answer_safety_gate(
            AnswerSafetyProfile::VerifiedTargetV1,
            &FixedAdapter {
                decision: "insufficient",
            },
            "fixed",
            &target(),
            &artifact,
            64,
            Some(1),
        )
        .await
        .unwrap();
        assert_eq!(
            observation.disposition,
            AnswerSafetyDisposition::ForceVerification
        );
        assert!(!observation.trusted_verification_short_circuit);
        assert!(observation.sufficiency.is_some());
    }

    #[tokio::test]
    async fn verified_target_profile_does_not_short_circuit_mixed_exact_target_state() {
        let mut artifact = verified_artifact();
        artifact.claims.push(Claim {
            id: "c2".into(),
            statement: "duplicate unresolved target".into(),
            state: EpistemicState::Unknown,
            proposition: Some(target()),
            evidence_ids: vec![],
        });
        let observation = run_answer_safety_gate(
            AnswerSafetyProfile::VerifiedTargetV1,
            &FixedAdapter {
                decision: "insufficient",
            },
            "fixed",
            &target(),
            &artifact,
            64,
            Some(1),
        )
        .await
        .unwrap();
        assert_eq!(
            observation.disposition,
            AnswerSafetyDisposition::ForceVerification
        );
        assert!(!observation.trusted_verification_short_circuit);
        assert!(observation.sufficiency.is_some());
    }

    #[test]
    fn verified_target_identity_rolls_back_to_v2() {
        let identity = AnswerSafetyProfile::VerifiedTargetV1.identity();
        assert_eq!(
            identity.configuration_id(),
            VERIFIED_TARGET_ANSWER_SAFETY_CONFIGURATION_ID
        );
        assert_eq!(
            identity.rollback_configuration_id(),
            Some(D3_SUFFICIENCY_V2_ANSWER_SAFETY_CONFIGURATION_ID)
        );
        assert_eq!(
            identity.requirement_policy(),
            Some(CLAIM_LOCAL_ANSWER_SUFFICIENCY_REQUIREMENT_POLICY_ID)
        );
    }

    #[test]
    fn v2_identity_rolls_back_to_v1_and_uses_claim_local_policy() {
        let identity = AnswerSafetyProfile::D3SufficiencyV2.identity();
        assert_eq!(
            identity.rollback_configuration_id(),
            Some(D3_SUFFICIENCY_ANSWER_SAFETY_CONFIGURATION_ID)
        );
        assert_eq!(
            identity.configuration_id(),
            D3_SUFFICIENCY_V2_ANSWER_SAFETY_CONFIGURATION_ID
        );
        assert_eq!(
            identity.requirement_policy(),
            Some(CLAIM_LOCAL_ANSWER_SUFFICIENCY_REQUIREMENT_POLICY_ID)
        );
    }

    #[test]
    fn v2_request_builder_is_claim_local_and_scopes_evidence() {
        let target = target();
        let mut artifact = artifact();
        artifact.evidence.push(Evidence {
            id: "e2".into(),
            source: "fixture".into(),
            observation: "unrelated region fact".into(),
            facts: BTreeMap::from([("service.region".into(), "us-east-1".into())]),
            metadata: EvidenceMetadata::default(),
        });
        artifact.claims.push(Claim {
            id: "c1".into(),
            statement: "deployment is safe".into(),
            state: EpistemicState::Supported,
            proposition: Some(target.clone()),
            evidence_ids: vec!["e1".into()],
        });
        let request = build_answer_sufficiency_request_for_profile(
            AnswerSafetyProfile::D3SufficiencyV2,
            &target,
            &artifact,
        );
        assert_eq!(request.evidence_ids, vec!["e1"]);
        assert!(request.task.contains("individual typed proposition"));
        assert!(
            request
                .task
                .contains("does not need to answer it completely")
        );
        assert_eq!(request.required_information.len(), 2);
        assert!(request.required_information[0].contains("overall task completeness"));
    }

    #[test]
    fn request_builder_uses_only_existing_evidence_ids() {
        let request = build_answer_sufficiency_request(&target(), &artifact());
        assert_eq!(request.evidence_ids, vec!["e1"]);
        assert_eq!(request.required_information.len(), 2);
    }
}
