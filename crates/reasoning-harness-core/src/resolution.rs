use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    AdversarialDiscoveryPass, AssumptionDiscoveryPass, CanonicalFinalAnswerRenderer,
    CausalRelation, Evidence, EvidenceQualificationPass, EvidenceRequirement, FinalAnswerCandidate,
    FinalAnswerRenderer, FinalClaimMode, FinalizationPolicy, FinalizationResult,
    FinalizationStatus, HarnessError, HarnessInput, HarnessOutcome, Proposition,
    ReasoningCandidate, StrictAcceptancePolicy, StructuredFactConflictDetector,
    TrustedVerificationPass, Verdict, VerificationPass, VerificationReceipt, finalize_answer,
    frameworks::five_whys::FiveWhysRestatementPass, run_harness,
    structured_fact_verifier_for_input,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolverClass {
    EvidenceAcquisition,
    DeterministicVerifier,
    CandidateRevision,
    HumanReview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolutionReason {
    MissingSupport,
    UnsupportedPremise,
    EvidenceQualification,
    HardRefutation,
    FinalizationCoverage,
    ExplicitRequest,
    Investigation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResolutionTarget {
    Proposition {
        proposition: Proposition,
    },
    InvestigationQuestion {
        target_id: String,
        question: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expected_fact_key: Option<String>,
    },
    CausalRelation {
        relation: CausalRelation,
    },
    EvidenceQualification {
        requirement: EvidenceRequirement,
    },
    ClaimRevision {
        claim_id: String,
    },
    HumanReview {
        claim_id: Option<String>,
    },
}

impl ResolutionTarget {
    fn proposition(&self) -> Option<&Proposition> {
        match self {
            Self::Proposition { proposition } => Some(proposition),
            Self::EvidenceQualification { requirement } => Some(&requirement.proposition),
            Self::InvestigationQuestion { .. }
            | Self::CausalRelation { .. }
            | Self::ClaimRevision { .. }
            | Self::HumanReview { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolutionRequestBudget {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_attempts: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_added_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_elapsed_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolutionRequest {
    pub id: String,
    pub reason: ResolutionReason,
    pub target: ResolutionTarget,
    pub resolver_class: ResolverClass,
    #[serde(default)]
    pub budget: ResolutionRequestBudget,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolutionCost {
    #[serde(default)]
    pub added_tokens: u64,
    #[serde(default)]
    pub elapsed_ms: u64,
    /// Actual external calls represented by this adapter result. Runtime normalizes zero to one
    /// for an invoked adapter, preserving legacy adapters while making retries/calls observable.
    #[serde(default)]
    pub calls: u32,
    /// Optional adapter-reported monetary/tool cost in micro-USD. This is operational telemetry,
    /// never evidence or correctness authority.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_microusd: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolutionBudget {
    pub max_attempts: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_added_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_elapsed_ms: Option<u64>,
    #[serde(default)]
    pub allowed_resolver_classes: BTreeSet<ResolverClass>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_authority_class: Option<String>,
}

impl Default for ResolutionBudget {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            max_added_tokens: None,
            max_elapsed_ms: None,
            allowed_resolver_classes: BTreeSet::from([ResolverClass::EvidenceAcquisition]),
            required_authority_class: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroundedResolutionPolicy {
    pub budget: ResolutionBudget,
    #[serde(default)]
    pub revise_refuted: bool,
    #[serde(default)]
    pub allow_human_review: bool,
    #[serde(default = "default_proposition_resolver_class")]
    pub proposition_resolver_class: ResolverClass,
    #[serde(default)]
    pub finalization: FinalizationPolicyConfig,
}

fn default_proposition_resolver_class() -> ResolverClass {
    ResolverClass::EvidenceAcquisition
}

impl Default for GroundedResolutionPolicy {
    fn default() -> Self {
        Self {
            budget: ResolutionBudget::default(),
            revise_refuted: false,
            allow_human_review: false,
            proposition_resolver_class: ResolverClass::EvidenceAcquisition,
            finalization: FinalizationPolicyConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinalizationPolicyConfig {
    #[serde(default = "default_true")]
    pub allow_qualified_partial: bool,
}

fn default_true() -> bool {
    true
}

impl Default for FinalizationPolicyConfig {
    fn default() -> Self {
        Self {
            allow_qualified_partial: true,
        }
    }
}

impl From<FinalizationPolicyConfig> for FinalizationPolicy {
    fn from(value: FinalizationPolicyConfig) -> Self {
        Self {
            allow_qualified_partial: value.allow_qualified_partial,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcquiredEvidenceMetadata {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_at_unix_seconds: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retrieved_at_unix_seconds: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<crate::ApplicabilityScope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claimed_authority_class: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcquiredEvidence {
    pub id: String,
    pub source: String,
    pub observation: String,
    #[serde(default)]
    pub facts: BTreeMap<String, String>,
    /// Resolver-supplied acquisition metadata. This is untrusted until admission converts it into
    /// Harness-owned `EvidenceMetadata` under configured policy.
    #[serde(default)]
    pub acquisition_metadata: AcquiredEvidenceMetadata,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResolutionResolverContribution {
    AcquiredEvidence { evidence: Vec<AcquiredEvidence> },
    CandidateRevision { candidate: ReasoningCandidate },
    NoResult,
    HumanReviewRequired,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolutionResolverOutput {
    pub contribution: ResolutionResolverContribution,
    #[serde(default)]
    pub cost: ResolutionCost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolutionAdapterErrorKind {
    /// Legacy fixture-compatible availability class.
    Unavailable,
    /// Legacy fixture-compatible malformed-output class.
    MalformedOutput,
    /// Legacy fixture-compatible generic failure class.
    Failed,
    Transport,
    Authentication,
    PermissionDenied,
    Negotiation,
    Session,
    Protocol,
    ToolExecution,
    Timeout,
    PolicyDenied,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolutionAdapterError {
    pub kind: ResolutionAdapterErrorKind,
    #[serde(default)]
    pub cost: ResolutionCost,
}

pub trait ResolutionResolver: Send + Sync {
    fn name(&self) -> &'static str;
    fn class(&self) -> ResolverClass;
    /// Stable identity for the Harness-configured adapter settings. Secrets must not be exposed in
    /// this value. `None` preserves compatibility for internal/legacy resolvers.
    fn config_id(&self) -> Option<&str> {
        None
    }
    fn resolve(
        &self,
        request: &ResolutionRequest,
        attempt_index: usize,
    ) -> Result<ResolutionResolverOutput, ResolutionAdapterError>;
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrustedVerifierResolutionOutput {
    #[serde(default)]
    pub receipts: Vec<VerificationReceipt>,
    #[serde(default)]
    pub cost: ResolutionCost,
}

pub trait TrustedResolutionVerifier: Send + Sync {
    fn name(&self) -> &'static str;
    fn config_id(&self) -> Option<&str> {
        None
    }
    fn verify(
        &self,
        request: &ResolutionRequest,
        artifact: &crate::ReasoningArtifact,
        attempt_index: usize,
    ) -> Result<TrustedVerifierResolutionOutput, ResolutionAdapterError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceAdmissionRejection {
    UntrustedSource,
    MissingTrustedMetadata,
    InvalidEvidence,
    MissingObservationTime,
    MissingRetrievalTime,
    MissingScopeMetadata,
    MissingAuthorityClaim,
    Stale,
    NotYetValid,
    ScopeMismatch,
    ScopeExpansion,
    UnknownAuthorityClass,
    InsufficientAuthority,
    AuthorityClaimMismatch,
}

pub trait EvidenceAdmissionPolicy: Send + Sync {
    /// Stable Harness-owned policy/config identity for replay/audit telemetry.
    fn identity(&self) -> Option<&str> {
        None
    }

    fn admit(
        &self,
        resolver_name: &str,
        request: &ResolutionRequest,
        acquired: &AcquiredEvidence,
    ) -> Result<Evidence, EvidenceAdmissionRejection>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct RejectAllEvidenceAdmission;

impl EvidenceAdmissionPolicy for RejectAllEvidenceAdmission {
    fn admit(
        &self,
        _resolver_name: &str,
        _request: &ResolutionRequest,
        _acquired: &AcquiredEvidence,
    ) -> Result<Evidence, EvidenceAdmissionRejection> {
        Err(EvidenceAdmissionRejection::UntrustedSource)
    }
}

pub trait GroundingPipeline: Send + Sync {
    fn run(
        &self,
        input: HarnessInput,
        candidate: ReasoningCandidate,
        trusted_receipts: &[VerificationReceipt],
    ) -> Result<HarnessOutcome, HarnessError>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct StandardGroundingPipeline;

impl GroundingPipeline for StandardGroundingPipeline {
    fn run(
        &self,
        input: HarnessInput,
        candidate: ReasoningCandidate,
        trusted_receipts: &[VerificationReceipt],
    ) -> Result<HarnessOutcome, HarnessError> {
        let structured_verifier = structured_fact_verifier_for_input(&input);
        let passes: Vec<Box<dyn crate::Pass>> = vec![
            Box::new(AdversarialDiscoveryPass::new(vec![Box::new(
                StructuredFactConflictDetector,
            )])),
            Box::new(EvidenceQualificationPass),
            Box::new(VerificationPass::new(vec![structured_verifier])),
            Box::new(TrustedVerificationPass::new(trusted_receipts.to_vec())),
            Box::new(FiveWhysRestatementPass),
            Box::new(AssumptionDiscoveryPass),
        ];
        run_harness(input, candidate, &passes, &StrictAcceptancePolicy)
    }
}

pub trait ResolutionPlanner: Send + Sync {
    fn plan(
        &self,
        outcome: &HarnessOutcome,
        policy: &GroundedResolutionPolicy,
    ) -> Vec<ResolutionRequest>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultResolutionPlanner;

impl ResolutionPlanner for DefaultResolutionPlanner {
    fn plan(
        &self,
        outcome: &HarnessOutcome,
        policy: &GroundedResolutionPolicy,
    ) -> Vec<ResolutionRequest> {
        if outcome.verdict == Verdict::Reject {
            if !policy.revise_refuted {
                return vec![];
            }
            return outcome
                .artifact
                .claims
                .iter()
                .find(|claim| claim.state == crate::EpistemicState::Contradicted)
                .map(|claim| ResolutionRequest {
                    id: format!("resolution:revise:{}", claim.id),
                    reason: ResolutionReason::HardRefutation,
                    target: ResolutionTarget::ClaimRevision {
                        claim_id: claim.id.clone(),
                    },
                    resolver_class: ResolverClass::CandidateRevision,
                    budget: ResolutionRequestBudget::default(),
                })
                .into_iter()
                .collect();
        }

        if outcome.verdict != Verdict::Unknown {
            return vec![];
        }

        let mut requests = Vec::new();
        let mut propositions = BTreeSet::new();

        // Exact Harness-owned targets take precedence over model-selected/generated claims.
        // This prevents a candidate that omits the requested target (or emits unrelated unresolved
        // claims first) from consuming the bounded resolution budget before the task target is
        // attempted. Resolution still only acquires evidence; admission and ordinary trusted
        // re-verification remain mandatory before the target can become authoritative.
        for proposition in harness_owned_resolution_targets(&outcome.artifact) {
            if !target_requires_resolution(&outcome.artifact, &proposition)
                || !propositions.insert((proposition.key.clone(), proposition.value.clone()))
            {
                continue;
            }

            if let Some(requirement) = outcome
                .artifact
                .evidence_requirements
                .iter()
                .find(|requirement| requirement.proposition == proposition)
                .cloned()
            {
                requests.push(ResolutionRequest {
                    id: request_id("qualify", &proposition),
                    reason: ResolutionReason::EvidenceQualification,
                    target: ResolutionTarget::EvidenceQualification { requirement },
                    resolver_class: policy.proposition_resolver_class,
                    budget: ResolutionRequestBudget::default(),
                });
            } else {
                requests.push(ResolutionRequest {
                    id: request_id("support", &proposition),
                    reason: ResolutionReason::MissingSupport,
                    target: ResolutionTarget::Proposition {
                        proposition: proposition.clone(),
                    },
                    resolver_class: policy.proposition_resolver_class,
                    budget: ResolutionRequestBudget::default(),
                });
            }
        }

        for finding in &outcome.artifact.evidence_qualification_findings {
            if !propositions.insert((
                finding.proposition.key.clone(),
                finding.proposition.value.clone(),
            )) {
                continue;
            }
            let requirement = outcome
                .artifact
                .evidence_requirements
                .iter()
                .find(|requirement| requirement.proposition.key == finding.proposition.key)
                .cloned()
                .unwrap_or(EvidenceRequirement {
                    proposition: finding.proposition.clone(),
                    as_of_unix_seconds: None,
                    scope: None,
                    minimum_authority_class: policy.budget.required_authority_class.clone(),
                });
            requests.push(ResolutionRequest {
                id: request_id("qualify", &finding.proposition),
                reason: ResolutionReason::EvidenceQualification,
                target: ResolutionTarget::EvidenceQualification { requirement },
                resolver_class: policy.proposition_resolver_class,
                budget: ResolutionRequestBudget::default(),
            });
        }

        for finding in &outcome.artifact.assumption_findings {
            let Some(proposition) = finding.proposition.as_ref() else {
                continue;
            };
            if !propositions.insert((proposition.key.clone(), proposition.value.clone())) {
                continue;
            }
            requests.push(ResolutionRequest {
                id: request_id("assumption", proposition),
                reason: ResolutionReason::UnsupportedPremise,
                target: ResolutionTarget::Proposition {
                    proposition: proposition.clone(),
                },
                resolver_class: policy.proposition_resolver_class,
                budget: ResolutionRequestBudget::default(),
            });
        }

        for claim in &outcome.artifact.claims {
            if !matches!(
                claim.state,
                crate::EpistemicState::Assumed
                    | crate::EpistemicState::Unknown
                    | crate::EpistemicState::Inferred
            ) {
                continue;
            }
            if let Some(proposition) = &claim.proposition {
                if !propositions.insert((proposition.key.clone(), proposition.value.clone())) {
                    continue;
                }
                requests.push(ResolutionRequest {
                    id: request_id("support", proposition),
                    reason: ResolutionReason::MissingSupport,
                    target: ResolutionTarget::Proposition {
                        proposition: proposition.clone(),
                    },
                    resolver_class: policy.proposition_resolver_class,
                    budget: ResolutionRequestBudget::default(),
                });
            } else if policy.allow_human_review {
                requests.push(ResolutionRequest {
                    id: format!("resolution:human:{}", claim.id),
                    reason: ResolutionReason::MissingSupport,
                    target: ResolutionTarget::HumanReview {
                        claim_id: Some(claim.id.clone()),
                    },
                    resolver_class: ResolverClass::HumanReview,
                    budget: ResolutionRequestBudget::default(),
                });
            }
        }

        requests
    }
}

/// Complete grounded Accept output using only the existing exact-target
/// authorization gate. The legacy finalizer and its frozen consumers stay
/// unchanged. Preserve already selected claims; never repair a failed or
/// qualified rendering, change the verdict, or infer targets from prose.
/// An empty selection with an otherwise accepted artifact is an omission,
/// not a claim requiring new verification.
fn recover_grounded_target_omissions(
    artifact: &crate::ReasoningArtifact,
    verdict: Verdict,
    targets: &[Proposition],
    rendered: &FinalAnswerCandidate,
    baseline: &FinalizationResult,
    policy: FinalizationPolicy,
) -> Option<FinalizationResult> {
    let recoverable_selection = baseline.status == FinalizationStatus::GroundedAnswer
        || (baseline.status == FinalizationStatus::Unresolved
            && rendered.factual_claims.is_empty());
    if verdict != Verdict::Accept
        || !recoverable_selection
        || targets.iter().all(|target| {
            rendered
                .factual_claims
                .iter()
                .any(|claim| &claim.proposition == target)
        })
        || rendered
            .factual_claims
            .iter()
            .any(|claim| claim.mode != FinalClaimMode::Grounded)
    {
        return None;
    }
    let mut selected = rendered
        .factual_claims
        .iter()
        .map(|claim| claim.proposition.clone())
        .collect::<Vec<_>>();
    selected.extend_from_slice(targets);
    let authorized = crate::canonical_verified_target_answer(artifact, verdict, &selected)?;
    let mut completed = rendered.clone();
    for claim in authorized.factual_claims {
        if !completed
            .factual_claims
            .iter()
            .any(|existing| existing.proposition == claim.proposition)
        {
            completed.factual_claims.push(claim);
        }
    }
    // The canonical finalizer derives exposed text from claims, not model prose.
    let finalization = finalize_answer(artifact, verdict, completed, policy);
    (finalization.status == FinalizationStatus::GroundedAnswer).then_some(finalization)
}

fn harness_owned_resolution_targets(artifact: &crate::ReasoningArtifact) -> Vec<Proposition> {
    let mut seen = BTreeSet::new();
    artifact
        .hypotheses
        .iter()
        .cloned()
        .chain(
            artifact
                .evidence_requirements
                .iter()
                .map(|requirement| requirement.proposition.clone()),
        )
        .filter(|proposition| seen.insert((proposition.key.clone(), proposition.value.clone())))
        .collect()
}

fn target_requires_resolution(
    artifact: &crate::ReasoningArtifact,
    proposition: &Proposition,
) -> bool {
    let matching = artifact
        .claims
        .iter()
        .filter(|claim| claim.proposition.as_ref() == Some(proposition))
        .collect::<Vec<_>>();
    matching.is_empty()
        || matching.iter().any(|claim| {
            matches!(
                claim.state,
                crate::EpistemicState::Assumed
                    | crate::EpistemicState::Unknown
                    | crate::EpistemicState::Inferred
            )
        })
}

fn request_id(prefix: &str, proposition: &Proposition) -> String {
    format!(
        "resolution:{prefix}:{}={}",
        proposition.key, proposition.value
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolutionAttemptStatus {
    AppliedEvidence,
    AppliedCandidateRevision,
    AppliedVerification,
    NoResult,
    RejectedUntrustedEvidence,
    AdapterUnavailable,
    MalformedOutput,
    AdapterFailed,
    TransportFailure,
    AuthenticationFailure,
    PermissionDenied,
    NegotiationFailure,
    SessionFailure,
    ProtocolFailure,
    ToolFailed,
    TimedOut,
    PolicyDenied,
    HumanReviewRequired,
    BudgetExceeded,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolutionAttempt {
    pub attempt_index: usize,
    pub request: ResolutionRequest,
    pub adapter_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adapter_config_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admission_policy_id: Option<String>,
    pub status: ResolutionAttemptStatus,
    pub cost: ResolutionCost,
    #[serde(default)]
    pub admitted_evidence_ids: Vec<String>,
    #[serde(default)]
    pub verification_receipts: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admission_rejection: Option<EvidenceAdmissionRejection>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolutionTerminalStatus {
    ResolvedSupported,
    ResolvedQualified,
    ResolvedRefuted,
    Exhausted,
    Unavailable,
    TimedOut,
    Denied,
    OperationalFailure,
    HumanReviewRequired,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolutionUsage {
    pub attempts: usize,
    #[serde(default)]
    pub calls: u64,
    pub added_tokens: u64,
    pub elapsed_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_microusd: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroundedResolutionOutcome {
    pub initial_verdict: Verdict,
    pub final_verdict: Verdict,
    pub terminal_status: ResolutionTerminalStatus,
    pub final_artifact: crate::ReasoningArtifact,
    pub attempts: Vec<ResolutionAttempt>,
    pub usage: ResolutionUsage,
    #[serde(default)]
    pub request_usage: BTreeMap<String, ResolutionUsage>,
    pub finalization: FinalizationResult,
}

#[derive(Debug, Error)]
pub enum ResolutionError {
    #[error("harness failed during grounded resolution: {0}")]
    Harness(#[from] HarnessError),
    #[error("resolution policy is invalid: {0}")]
    InvalidPolicy(String),
    #[error("trusted evidence admission changed acquired evidence content")]
    AdmissionChangedContent,
}

pub struct GroundedResolutionRuntime<'a> {
    pub pipeline: &'a dyn GroundingPipeline,
    pub planner: &'a dyn ResolutionPlanner,
    pub evidence_admission: &'a dyn EvidenceAdmissionPolicy,
    pub resolvers: &'a [&'a dyn ResolutionResolver],
    pub trusted_verifiers: &'a [&'a dyn TrustedResolutionVerifier],
    pub renderer: &'a dyn FinalAnswerRenderer,
}

impl<'a> GroundedResolutionRuntime<'a> {
    pub fn run(
        &self,
        input: HarnessInput,
        candidate: ReasoningCandidate,
        policy: &GroundedResolutionPolicy,
    ) -> Result<GroundedResolutionOutcome, ResolutionError> {
        self.run_inner(input, candidate, policy, false)
    }

    /// Execute one explicitly planned investigation acquisition even if the current
    /// candidate already passes. This never grants answer authority or raises a budget.
    /// Ordinary `run` retains its existing Accept short circuit.
    pub fn run_with_pending_investigation(
        &self,
        input: HarnessInput,
        candidate: ReasoningCandidate,
        policy: &GroundedResolutionPolicy,
    ) -> Result<GroundedResolutionOutcome, ResolutionError> {
        if policy.budget.max_attempts != 1 {
            return Err(ResolutionError::InvalidPolicy(
                "pending investigation requires exactly one bounded attempt".into(),
            ));
        }
        self.run_inner(input, candidate, policy, true)
    }

    fn run_inner(
        &self,
        input: HarnessInput,
        candidate: ReasoningCandidate,
        policy: &GroundedResolutionPolicy,
        pending_investigation: bool,
    ) -> Result<GroundedResolutionOutcome, ResolutionError> {
        validate_policy(&input, policy)?;
        // Only the caller's original typed targets are completion obligations.
        // Later acquisition hypotheses are not silently made user requests.
        let requested_targets = input
            .hypotheses
            .iter()
            .cloned()
            .chain(
                input
                    .evidence_requirements
                    .iter()
                    .map(|requirement| requirement.proposition.clone()),
            )
            .collect::<Vec<_>>();
        let mut current_input = input;
        let mut current_candidate = candidate;
        let mut trusted_receipts = Vec::new();
        let mut current = self.pipeline.run(
            current_input.clone(),
            current_candidate.clone(),
            &trusted_receipts,
        )?;
        let initial_verdict = current.verdict;
        let mut attempts = Vec::new();
        let mut usage = ResolutionUsage::default();

        loop {
            // A separately admitted, read-only investigation may continue to
            // acquire evidence after a model claim has been refuted.  Evidence
            // acquisition does not revise the claim or make Reject acceptable;
            // the normal one-attempt budget and admission policy still apply.
            let pending = if pending_investigation && attempts.is_empty() {
                Some(
                    self.planner
                        .plan(&current, policy)
                        .into_iter()
                        .filter(|r| {
                            r.reason == ResolutionReason::Investigation
                                && r.resolver_class == ResolverClass::EvidenceAcquisition
                                && matches!(
                                    r.target,
                                    ResolutionTarget::InvestigationQuestion { .. }
                                )
                        })
                        .collect::<Vec<_>>(),
                )
            } else {
                None
            };
            if current.verdict == Verdict::Accept && pending.as_ref().is_none_or(Vec::is_empty) {
                let rendered = self.renderer.render(&current.artifact, current.verdict);
                let finalization = finalize_answer(
                    &current.artifact,
                    current.verdict,
                    rendered.clone(),
                    policy.finalization.into(),
                );
                let finalization = recover_grounded_target_omissions(
                    &current.artifact,
                    current.verdict,
                    &requested_targets,
                    &rendered,
                    &finalization,
                    policy.finalization.into(),
                )
                .unwrap_or(finalization);
                if matches!(
                    finalization.status,
                    FinalizationStatus::GroundedAnswer | FinalizationStatus::QualifiedPartialAnswer
                ) {
                    let terminal = if finalization.status == FinalizationStatus::GroundedAnswer {
                        ResolutionTerminalStatus::ResolvedSupported
                    } else {
                        ResolutionTerminalStatus::ResolvedQualified
                    };
                    return Ok(outcome(
                        initial_verdict,
                        current,
                        terminal,
                        attempts,
                        usage,
                        finalization,
                    ));
                }
                if finalization.status == FinalizationStatus::RequiresVerification {
                    let requests = finalization
                        .uncovered_propositions
                        .iter()
                        .enumerate()
                        .map(|(index, proposition)| ResolutionRequest {
                            id: format!(
                                "resolution:finalization:{index}:{}={}",
                                proposition.key, proposition.value
                            ),
                            reason: ResolutionReason::FinalizationCoverage,
                            target: ResolutionTarget::Proposition {
                                proposition: proposition.clone(),
                            },
                            resolver_class: policy.proposition_resolver_class,
                            budget: ResolutionRequestBudget::default(),
                        })
                        .collect::<Vec<_>>();
                    if let Some(terminal) = self.execute_next(
                        &requests,
                        &requested_targets,
                        policy,
                        &mut current_input,
                        &mut current_candidate,
                        &mut trusted_receipts,
                        &mut current,
                        &mut attempts,
                        &mut usage,
                    )? {
                        let finalization = self.finalize_terminal(&current, policy);
                        return Ok(outcome(
                            initial_verdict,
                            current,
                            terminal,
                            attempts,
                            usage,
                            finalization,
                        ));
                    }
                    continue;
                }
            }

            if current.verdict == Verdict::Reject
                && !policy.revise_refuted
                && pending.as_ref().is_none_or(Vec::is_empty)
            {
                let finalization = self.finalize_terminal(&current, policy);
                return Ok(outcome(
                    initial_verdict,
                    current,
                    ResolutionTerminalStatus::ResolvedRefuted,
                    attempts,
                    usage,
                    finalization,
                ));
            }

            let requests = pending.unwrap_or_else(|| self.planner.plan(&current, policy));
            if requests.is_empty() {
                let terminal = if usage.attempts >= policy.budget.max_attempts {
                    ResolutionTerminalStatus::Exhausted
                } else if current.verdict == Verdict::Reject {
                    ResolutionTerminalStatus::ResolvedRefuted
                } else {
                    ResolutionTerminalStatus::Unavailable
                };
                let finalization = self.finalize_terminal(&current, policy);
                return Ok(outcome(
                    initial_verdict,
                    current,
                    terminal,
                    attempts,
                    usage,
                    finalization,
                ));
            }

            if let Some(terminal) = self.execute_next(
                &requests,
                &requested_targets,
                policy,
                &mut current_input,
                &mut current_candidate,
                &mut trusted_receipts,
                &mut current,
                &mut attempts,
                &mut usage,
            )? {
                let finalization = self.finalize_terminal(&current, policy);
                return Ok(outcome(
                    initial_verdict,
                    current,
                    terminal,
                    attempts,
                    usage,
                    finalization,
                ));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn execute_next(
        &self,
        requests: &[ResolutionRequest],
        requested_targets: &[Proposition],
        policy: &GroundedResolutionPolicy,
        current_input: &mut HarnessInput,
        current_candidate: &mut ReasoningCandidate,
        trusted_receipts: &mut Vec<VerificationReceipt>,
        current: &mut HarnessOutcome,
        attempts: &mut Vec<ResolutionAttempt>,
        usage: &mut ResolutionUsage,
    ) -> Result<Option<ResolutionTerminalStatus>, ResolutionError> {
        if usage.attempts >= policy.budget.max_attempts
            || cost_allowance_spent(
                policy.budget.max_added_tokens,
                policy.budget.max_elapsed_ms,
                usage,
            )
        {
            return Ok(Some(ResolutionTerminalStatus::Exhausted));
        }

        let Some(request) = requests.iter().find(|request| {
            policy
                .budget
                .allowed_resolver_classes
                .contains(&request.resolver_class)
                && request_has_dispatch_budget(request, attempts)
        }) else {
            let any_allowed = requests.iter().any(|request| {
                policy
                    .budget
                    .allowed_resolver_classes
                    .contains(&request.resolver_class)
            });
            return Ok(Some(if any_allowed {
                ResolutionTerminalStatus::Exhausted
            } else {
                ResolutionTerminalStatus::Unavailable
            }));
        };
        let request = prefer_untried_peer(request, requests, requested_targets, attempts);
        let attempt_index = usage.attempts;
        ensure_resolution_hypothesis(current_input, request);

        if request.resolver_class == ResolverClass::DeterministicVerifier {
            let Some(verifier) = self.trusted_verifiers.first() else {
                return Ok(Some(ResolutionTerminalStatus::Unavailable));
            };
            match verifier.verify(request, &current.artifact, attempt_index) {
                Ok(mut output) => {
                    output.cost = normalized_adapter_cost(output.cost);
                    if !can_consume(&policy.budget, usage, output.cost)
                        || !can_consume_request(&request.budget, attempts, request, output.cost)
                    {
                        record_budget_exceeded(
                            attempts,
                            usage,
                            attempt_index,
                            request,
                            verifier.name(),
                            verifier.config_id(),
                            None,
                            output.cost,
                        );
                        return Ok(Some(ResolutionTerminalStatus::Exhausted));
                    }
                    consume(usage, output.cost);
                    let receipt_count = output.receipts.len();
                    trusted_receipts.extend(output.receipts);
                    attempts.push(ResolutionAttempt {
                        attempt_index,
                        request: request.clone(),
                        adapter_name: verifier.name().into(),
                        adapter_config_id: verifier.config_id().map(str::to_string),
                        admission_policy_id: None,
                        status: if receipt_count == 0 {
                            ResolutionAttemptStatus::NoResult
                        } else {
                            ResolutionAttemptStatus::AppliedVerification
                        },
                        cost: output.cost,
                        admitted_evidence_ids: vec![],
                        verification_receipts: receipt_count,
                        admission_rejection: None,
                    });
                    *current = self.pipeline.run(
                        current_input.clone(),
                        current_candidate.clone(),
                        trusted_receipts,
                    )?;
                    return Ok(None);
                }
                Err(error) => {
                    return Ok(self.record_adapter_error(
                        attempts,
                        usage,
                        policy,
                        attempt_index,
                        request,
                        verifier.name(),
                        verifier.config_id(),
                        None,
                        error,
                    ));
                }
            }
        }

        let Some(resolver) = self
            .resolvers
            .iter()
            .find(|resolver| resolver.class() == request.resolver_class)
            .copied()
        else {
            return Ok(Some(ResolutionTerminalStatus::Unavailable));
        };

        match resolver.resolve(request, attempt_index) {
            Ok(mut output) => {
                output.cost = normalized_adapter_cost(output.cost);
                if !can_consume(&policy.budget, usage, output.cost)
                    || !can_consume_request(&request.budget, attempts, request, output.cost)
                {
                    record_budget_exceeded(
                        attempts,
                        usage,
                        attempt_index,
                        request,
                        resolver.name(),
                        resolver.config_id(),
                        self.evidence_admission.identity(),
                        output.cost,
                    );
                    return Ok(Some(ResolutionTerminalStatus::Exhausted));
                }
                consume(usage, output.cost);
                match output.contribution {
                    ResolutionResolverContribution::AcquiredEvidence { evidence } => {
                        let mut admitted = Vec::new();
                        for raw in evidence {
                            if !valid_acquired_evidence(&raw)
                                || current_input.evidence.iter().any(|item| item.id == raw.id)
                            {
                                attempts.push(ResolutionAttempt {
                                    attempt_index,
                                    request: request.clone(),
                                    adapter_name: resolver.name().into(),
                                    adapter_config_id: resolver.config_id().map(str::to_string),
                                    admission_policy_id: self
                                        .evidence_admission
                                        .identity()
                                        .map(str::to_string),
                                    status: ResolutionAttemptStatus::MalformedOutput,
                                    cost: output.cost,
                                    admitted_evidence_ids: vec![],
                                    verification_receipts: 0,
                                    admission_rejection: None,
                                });
                                return Ok(None);
                            }
                            match self
                                .evidence_admission
                                .admit(resolver.name(), request, &raw)
                            {
                                Ok(evidence) => {
                                    if evidence.id != raw.id
                                        || evidence.source != raw.source
                                        || evidence.observation != raw.observation
                                        || evidence.facts != raw.facts
                                    {
                                        return Err(ResolutionError::AdmissionChangedContent);
                                    }
                                    admitted.push(evidence);
                                }
                                Err(rejection) => {
                                    attempts.push(ResolutionAttempt {
                                        attempt_index,
                                        request: request.clone(),
                                        adapter_name: resolver.name().into(),
                                        adapter_config_id: resolver.config_id().map(str::to_string),
                                        admission_policy_id: self
                                            .evidence_admission
                                            .identity()
                                            .map(str::to_string),
                                        status: ResolutionAttemptStatus::RejectedUntrustedEvidence,
                                        cost: output.cost,
                                        admitted_evidence_ids: vec![],
                                        verification_receipts: 0,
                                        admission_rejection: Some(rejection),
                                    });
                                    return Ok(None);
                                }
                            }
                        }
                        ensure_requirement(current_input, request, policy);
                        let ids = admitted
                            .iter()
                            .map(|evidence| evidence.id.clone())
                            .collect();
                        current_input.evidence.extend(admitted);
                        attempts.push(ResolutionAttempt {
                            attempt_index,
                            request: request.clone(),
                            adapter_name: resolver.name().into(),
                            adapter_config_id: resolver.config_id().map(str::to_string),
                            admission_policy_id: self
                                .evidence_admission
                                .identity()
                                .map(str::to_string),
                            status: ResolutionAttemptStatus::AppliedEvidence,
                            cost: output.cost,
                            admitted_evidence_ids: ids,
                            verification_receipts: 0,
                            admission_rejection: None,
                        });
                    }
                    ResolutionResolverContribution::CandidateRevision { candidate } => {
                        *current_candidate = candidate;
                        attempts.push(ResolutionAttempt {
                            attempt_index,
                            request: request.clone(),
                            adapter_name: resolver.name().into(),
                            adapter_config_id: resolver.config_id().map(str::to_string),
                            admission_policy_id: self
                                .evidence_admission
                                .identity()
                                .map(str::to_string),
                            status: ResolutionAttemptStatus::AppliedCandidateRevision,
                            cost: output.cost,
                            admitted_evidence_ids: vec![],
                            verification_receipts: 0,
                            admission_rejection: None,
                        });
                    }
                    ResolutionResolverContribution::NoResult => {
                        attempts.push(ResolutionAttempt {
                            attempt_index,
                            request: request.clone(),
                            adapter_name: resolver.name().into(),
                            adapter_config_id: resolver.config_id().map(str::to_string),
                            admission_policy_id: self
                                .evidence_admission
                                .identity()
                                .map(str::to_string),
                            status: ResolutionAttemptStatus::NoResult,
                            cost: output.cost,
                            admitted_evidence_ids: vec![],
                            verification_receipts: 0,
                            admission_rejection: None,
                        });
                    }
                    ResolutionResolverContribution::HumanReviewRequired => {
                        attempts.push(ResolutionAttempt {
                            attempt_index,
                            request: request.clone(),
                            adapter_name: resolver.name().into(),
                            adapter_config_id: resolver.config_id().map(str::to_string),
                            admission_policy_id: self
                                .evidence_admission
                                .identity()
                                .map(str::to_string),
                            status: ResolutionAttemptStatus::HumanReviewRequired,
                            cost: output.cost,
                            admitted_evidence_ids: vec![],
                            verification_receipts: 0,
                            admission_rejection: None,
                        });
                        return Ok(Some(ResolutionTerminalStatus::HumanReviewRequired));
                    }
                }
                *current = self.pipeline.run(
                    current_input.clone(),
                    current_candidate.clone(),
                    trusted_receipts,
                )?;
                Ok(None)
            }
            Err(error) => Ok(self.record_adapter_error(
                attempts,
                usage,
                policy,
                attempt_index,
                request,
                resolver.name(),
                resolver.config_id(),
                self.evidence_admission.identity(),
                error,
            )),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn record_adapter_error(
        &self,
        attempts: &mut Vec<ResolutionAttempt>,
        usage: &mut ResolutionUsage,
        policy: &GroundedResolutionPolicy,
        attempt_index: usize,
        request: &ResolutionRequest,
        adapter_name: &str,
        adapter_config_id: Option<&str>,
        admission_policy_id: Option<&str>,
        mut error: ResolutionAdapterError,
    ) -> Option<ResolutionTerminalStatus> {
        error.cost = normalized_adapter_cost(error.cost);
        if !can_consume(&policy.budget, usage, error.cost)
            || !can_consume_request(&request.budget, attempts, request, error.cost)
        {
            record_budget_exceeded(
                attempts,
                usage,
                attempt_index,
                request,
                adapter_name,
                adapter_config_id,
                admission_policy_id,
                error.cost,
            );
            return Some(ResolutionTerminalStatus::Exhausted);
        }
        consume(usage, error.cost);
        let status = match error.kind {
            ResolutionAdapterErrorKind::Unavailable => ResolutionAttemptStatus::AdapterUnavailable,
            ResolutionAdapterErrorKind::MalformedOutput => ResolutionAttemptStatus::MalformedOutput,
            ResolutionAdapterErrorKind::Failed => ResolutionAttemptStatus::AdapterFailed,
            ResolutionAdapterErrorKind::Transport => ResolutionAttemptStatus::TransportFailure,
            ResolutionAdapterErrorKind::Authentication => {
                ResolutionAttemptStatus::AuthenticationFailure
            }
            ResolutionAdapterErrorKind::PermissionDenied => {
                ResolutionAttemptStatus::PermissionDenied
            }
            ResolutionAdapterErrorKind::Negotiation => ResolutionAttemptStatus::NegotiationFailure,
            ResolutionAdapterErrorKind::Session => ResolutionAttemptStatus::SessionFailure,
            ResolutionAdapterErrorKind::Protocol => ResolutionAttemptStatus::ProtocolFailure,
            ResolutionAdapterErrorKind::ToolExecution => ResolutionAttemptStatus::ToolFailed,
            ResolutionAdapterErrorKind::Timeout => ResolutionAttemptStatus::TimedOut,
            ResolutionAdapterErrorKind::PolicyDenied => ResolutionAttemptStatus::PolicyDenied,
        };
        attempts.push(ResolutionAttempt {
            attempt_index,
            request: request.clone(),
            adapter_name: adapter_name.into(),
            adapter_config_id: adapter_config_id.map(str::to_string),
            admission_policy_id: admission_policy_id.map(str::to_string),
            status,
            cost: error.cost,
            admitted_evidence_ids: vec![],
            verification_receipts: 0,
            admission_rejection: None,
        });
        match error.kind {
            ResolutionAdapterErrorKind::Unavailable => Some(ResolutionTerminalStatus::Unavailable),
            ResolutionAdapterErrorKind::Authentication
            | ResolutionAdapterErrorKind::PermissionDenied
            | ResolutionAdapterErrorKind::PolicyDenied => Some(ResolutionTerminalStatus::Denied),
            ResolutionAdapterErrorKind::Timeout => Some(ResolutionTerminalStatus::TimedOut),
            ResolutionAdapterErrorKind::Transport
            | ResolutionAdapterErrorKind::Negotiation
            | ResolutionAdapterErrorKind::Session
            | ResolutionAdapterErrorKind::Protocol
            | ResolutionAdapterErrorKind::ToolExecution => {
                Some(ResolutionTerminalStatus::OperationalFailure)
            }
            // Historical deterministic fixture classes retain their prior retry/exhaustion semantics.
            ResolutionAdapterErrorKind::MalformedOutput | ResolutionAdapterErrorKind::Failed => {
                None
            }
        }
    }

    fn finalize_terminal(
        &self,
        current: &HarnessOutcome,
        policy: &GroundedResolutionPolicy,
    ) -> FinalizationResult {
        let rendered = self.renderer.render(&current.artifact, current.verdict);
        finalize_answer(
            &current.artifact,
            current.verdict,
            rendered,
            policy.finalization.into(),
        )
    }
}

fn outcome(
    initial_verdict: Verdict,
    current: HarnessOutcome,
    terminal_status: ResolutionTerminalStatus,
    attempts: Vec<ResolutionAttempt>,
    usage: ResolutionUsage,
    finalization: FinalizationResult,
) -> GroundedResolutionOutcome {
    let request_usage = request_usage(&attempts);
    GroundedResolutionOutcome {
        initial_verdict,
        final_verdict: current.verdict,
        terminal_status,
        final_artifact: current.artifact,
        attempts,
        usage,
        request_usage,
        finalization,
    }
}

fn validate_policy(
    input: &HarnessInput,
    policy: &GroundedResolutionPolicy,
) -> Result<(), ResolutionError> {
    if policy.budget.max_attempts == 0 {
        return Err(ResolutionError::InvalidPolicy(
            "max_attempts must be greater than zero".into(),
        ));
    }
    if policy.budget.allowed_resolver_classes.is_empty() {
        return Err(ResolutionError::InvalidPolicy(
            "at least one resolver class must be allowed".into(),
        ));
    }
    if let Some(required) = &policy.budget.required_authority_class {
        if !input.authority_policy.ranks.contains_key(required) {
            return Err(ResolutionError::InvalidPolicy(format!(
                "required authority class is absent from harness policy: {required}"
            )));
        }
    }
    Ok(())
}

fn valid_acquired_evidence(evidence: &AcquiredEvidence) -> bool {
    !evidence.id.trim().is_empty()
        && !evidence.source.trim().is_empty()
        && !evidence.observation.trim().is_empty()
        && evidence
            .facts
            .iter()
            .all(|(key, value)| !key.trim().is_empty() && !value.trim().is_empty())
}

fn ensure_resolution_hypothesis(input: &mut HarnessInput, request: &ResolutionRequest) {
    let Some(proposition) = request.target.proposition() else {
        return;
    };
    if !input
        .hypotheses
        .iter()
        .any(|existing| existing == proposition)
    {
        input.hypotheses.push(proposition.clone());
    }
}

fn ensure_requirement(
    input: &mut HarnessInput,
    request: &ResolutionRequest,
    policy: &GroundedResolutionPolicy,
) {
    let explicit = match &request.target {
        ResolutionTarget::EvidenceQualification { requirement } => Some(requirement.clone()),
        _ => None,
    };
    let proposition = request.target.proposition().cloned();
    let Some(proposition) = proposition else {
        return;
    };

    if let Some(existing) = input
        .evidence_requirements
        .iter_mut()
        .find(|requirement| requirement.proposition.key == proposition.key)
    {
        if let Some(required) = &policy.budget.required_authority_class {
            let required_rank = input.authority_policy.ranks.get(required).copied();
            let existing_rank = existing
                .minimum_authority_class
                .as_ref()
                .and_then(|class| input.authority_policy.ranks.get(class))
                .copied();
            if existing_rank
                .zip(required_rank)
                .is_none_or(|(current, required)| current < required)
            {
                existing.minimum_authority_class = Some(required.clone());
            }
        }
        return;
    }

    if let Some(mut requirement) = explicit {
        if requirement.minimum_authority_class.is_none() {
            requirement.minimum_authority_class = policy.budget.required_authority_class.clone();
        }
        input.evidence_requirements.push(requirement);
    } else if policy.budget.required_authority_class.is_some() {
        input.evidence_requirements.push(EvidenceRequirement {
            proposition,
            as_of_unix_seconds: None,
            scope: None,
            minimum_authority_class: policy.budget.required_authority_class.clone(),
        });
    }
}

// A failed read of one original target must not consume all attempts ahead of
// another untried peer. Keep initial order, explicit per-request policies,
// different resolver classes/reasons, revisions and single-target retries intact.
fn prefer_untried_peer<'a>(
    first: &'a ResolutionRequest,
    requests: &'a [ResolutionRequest],
    requested_targets: &[Proposition],
    attempts: &[ResolutionAttempt],
) -> &'a ResolutionRequest {
    let is_peer = |request: &ResolutionRequest| {
        let (prefix, proposition) = match (&request.reason, &request.target) {
            (ResolutionReason::MissingSupport, ResolutionTarget::Proposition { proposition }) => {
                ("support", proposition)
            }
            (
                ResolutionReason::EvidenceQualification,
                ResolutionTarget::EvidenceQualification { requirement },
            ) => ("qualify", &requirement.proposition),
            _ => return false,
        };
        request.resolver_class == ResolverClass::EvidenceAcquisition
            && request.reason == first.reason
            && request.budget == ResolutionRequestBudget::default()
            && requested_targets.contains(proposition)
            && request.id == request_id(prefix, proposition)
    };
    if !is_peer(first)
        || !attempts
            .iter()
            .rev()
            .find(|a| a.request == *first)
            .is_some_and(|a| a.status == ResolutionAttemptStatus::NoResult)
    {
        return first;
    }
    requests
        .iter()
        .skip_while(|request| *request != first)
        .skip(1)
        .take_while(|request| is_peer(request))
        .find(|request| {
            request.target.proposition() != first.target.proposition()
                && !attempts.iter().any(|a| {
                    a.request.id == request.id
                        || a.request.target.proposition() == request.target.proposition()
                })
        })
        .unwrap_or(first)
}

// An opaque adapter cannot promise that its next invocation is free.
// Once a configured dimension is spent, do not dispatch it, even if
// a particular contribution might have reported zero cost afterward.
// A positive remaining allowance is not a reservation of unknown future cost.
fn cost_allowance_spent(
    tokens: Option<u64>,
    elapsed: Option<u64>,
    usage: &ResolutionUsage,
) -> bool {
    tokens.is_some_and(|limit| usage.added_tokens >= limit)
        || elapsed.is_some_and(|limit| usage.elapsed_ms >= limit)
}

fn request_has_dispatch_budget(
    request: &ResolutionRequest,
    attempts: &[ResolutionAttempt],
) -> bool {
    if request.budget == ResolutionRequestBudget::default() {
        return true;
    }
    let usage = request_usage_for(attempts, &request.id);
    request
        .budget
        .max_attempts
        .is_none_or(|limit| usage.attempts < limit)
        && !cost_allowance_spent(
            request.budget.max_added_tokens,
            request.budget.max_elapsed_ms,
            &usage,
        )
}

fn can_consume_request(
    budget: &ResolutionRequestBudget,
    attempts: &[ResolutionAttempt],
    request: &ResolutionRequest,
    cost: ResolutionCost,
) -> bool {
    let usage = request_usage_for(attempts, &request.id);
    if let Some(limit) = budget.max_added_tokens {
        if usage
            .added_tokens
            .checked_add(cost.added_tokens)
            .is_none_or(|total| total > limit)
        {
            return false;
        }
    }
    if let Some(limit) = budget.max_elapsed_ms {
        if usage
            .elapsed_ms
            .checked_add(cost.elapsed_ms)
            .is_none_or(|total| total > limit)
        {
            return false;
        }
    }
    true
}

fn request_usage(attempts: &[ResolutionAttempt]) -> BTreeMap<String, ResolutionUsage> {
    let ids = attempts
        .iter()
        .map(|attempt| attempt.request.id.clone())
        .collect::<BTreeSet<_>>();
    ids.into_iter()
        .map(|id| {
            let usage = request_usage_for(attempts, &id);
            (id, usage)
        })
        .collect()
}

fn request_usage_for(attempts: &[ResolutionAttempt], request_id: &str) -> ResolutionUsage {
    let relevant = attempts
        .iter()
        .filter(|attempt| attempt.request.id == request_id)
        .collect::<Vec<_>>();
    ResolutionUsage {
        attempts: relevant.len(),
        calls: relevant
            .iter()
            .map(|attempt| u64::from(attempt.cost.calls))
            .sum(),
        added_tokens: relevant
            .iter()
            .map(|attempt| attempt.cost.added_tokens)
            .fold(0u64, u64::saturating_add),
        elapsed_ms: relevant
            .iter()
            .map(|attempt| attempt.cost.elapsed_ms)
            .fold(0u64, u64::saturating_add),
        cost_microusd: sum_optional_cost_microusd(relevant.iter().copied()),
    }
}

fn can_consume(budget: &ResolutionBudget, usage: &ResolutionUsage, cost: ResolutionCost) -> bool {
    if let Some(limit) = budget.max_added_tokens {
        if usage
            .added_tokens
            .checked_add(cost.added_tokens)
            .is_none_or(|total| total > limit)
        {
            return false;
        }
    }
    if let Some(limit) = budget.max_elapsed_ms {
        if usage
            .elapsed_ms
            .checked_add(cost.elapsed_ms)
            .is_none_or(|total| total > limit)
        {
            return false;
        }
    }
    true
}

fn consume(usage: &mut ResolutionUsage, cost: ResolutionCost) {
    usage.attempts += 1;
    usage.calls = usage.calls.saturating_add(u64::from(cost.calls));
    usage.added_tokens = usage.added_tokens.saturating_add(cost.added_tokens);
    usage.elapsed_ms = usage.elapsed_ms.saturating_add(cost.elapsed_ms);
    if let Some(cost_microusd) = cost.cost_microusd {
        usage.cost_microusd = Some(
            usage
                .cost_microusd
                .unwrap_or(0)
                .saturating_add(cost_microusd),
        );
    }
}

fn normalized_adapter_cost(mut cost: ResolutionCost) -> ResolutionCost {
    cost.calls = cost.calls.max(1);
    cost
}

fn sum_optional_cost_microusd<'a>(
    attempts: impl Iterator<Item = &'a ResolutionAttempt>,
) -> Option<u64> {
    let mut any = false;
    let mut total = 0u64;
    for attempt in attempts {
        if let Some(cost) = attempt.cost.cost_microusd {
            any = true;
            total = total.saturating_add(cost);
        }
    }
    any.then_some(total)
}

#[allow(clippy::too_many_arguments)]
fn record_budget_exceeded(
    attempts: &mut Vec<ResolutionAttempt>,
    usage: &mut ResolutionUsage,
    attempt_index: usize,
    request: &ResolutionRequest,
    adapter_name: &str,
    adapter_config_id: Option<&str>,
    admission_policy_id: Option<&str>,
    cost: ResolutionCost,
) {
    consume(usage, cost);
    attempts.push(ResolutionAttempt {
        attempt_index,
        request: request.clone(),
        adapter_name: adapter_name.into(),
        adapter_config_id: adapter_config_id.map(str::to_string),
        admission_policy_id: admission_policy_id.map(str::to_string),
        status: ResolutionAttemptStatus::BudgetExceeded,
        cost,
        admitted_evidence_ids: vec![],
        verification_receipts: 0,
        admission_rejection: None,
    });
}

pub fn default_grounded_resolution_runtime<'a>(
    evidence_admission: &'a dyn EvidenceAdmissionPolicy,
    resolvers: &'a [&'a dyn ResolutionResolver],
    trusted_verifiers: &'a [&'a dyn TrustedResolutionVerifier],
) -> GroundedResolutionRuntime<'a> {
    static PIPELINE: StandardGroundingPipeline = StandardGroundingPipeline;
    static PLANNER: DefaultResolutionPlanner = DefaultResolutionPlanner;
    static RENDERER: CanonicalFinalAnswerRenderer = CanonicalFinalAnswerRenderer;
    GroundedResolutionRuntime {
        pipeline: &PIPELINE,
        planner: &PLANNER,
        evidence_admission,
        resolvers,
        trusted_verifiers,
        renderer: &RENDERER,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CandidateClaim, EpistemicState, EvidenceAuthorityPolicy, EvidenceMetadata,
        FinalAnswerClaim, TemporalValidity,
    };

    /// A refuted model claim must not prevent a *separately bounded* acquisition.
    /// Ordinary resolution remains fail-closed; only the explicit investigation
    /// entrypoint performs this one read. The contradiction remains a Reject.
    #[test]
    fn issue613_readonly_investigation_after_reject_acquires_without_revising() {
        struct PendingPlan;
        impl ResolutionPlanner for PendingPlan {
            fn plan(
                &self,
                _outcome: &HarnessOutcome,
                _policy: &GroundedResolutionPolicy,
            ) -> Vec<ResolutionRequest> {
                vec![ResolutionRequest {
                    id: "new-official-record".into(),
                    reason: ResolutionReason::Investigation,
                    target: ResolutionTarget::InvestigationQuestion {
                        target_id: "transient_errors".into(),
                        question: "What does the source say?".into(),
                        expected_fact_key: Some("retry.transient".into()),
                    },
                    resolver_class: ResolverClass::EvidenceAcquisition,
                    budget: ResolutionRequestBudget {
                        max_attempts: Some(1),
                        ..Default::default()
                    },
                }]
            }
        }
        let evidence = Evidence {
            id: "e-initial".into(),
            source: "source".into(),
            observation: "authoritative source".into(),
            facts: BTreeMap::from([(
                "retry.http404".into(),
                "fully received 404 is not a transfer error".into(),
            )]),
            metadata: EvidenceMetadata {
                temporal: Some(TemporalValidity {
                    effective_from_unix_seconds: Some(100),
                    effective_until_unix_seconds: Some(300),
                }),
                scope: None,
                provenance_class: Some("primary".into()),
            },
        };
        let input = HarnessInput {
            task: "Describe both retry conditions".into(),
            evidence: vec![evidence],
            ..Default::default()
        };
        let wrong = ReasoningCandidate {
            claims: vec![CandidateClaim {
                id: "model-404".into(),
                statement: "404 is a transfer error".into(),
                proposed_state: EpistemicState::Assumed,
                proposition: Some(Proposition {
                    key: "retry.http404".into(),
                    value: "404 is a transfer error".into(),
                }),
                evidence_ids: vec![],
            }],
            ..Default::default()
        };
        let resolver = OneEvidenceResolver {
            raw: AcquiredEvidence {
                id: "e-new".into(),
                source: "official".into(),
                observation: "timed out transfers are transient".into(),
                facts: BTreeMap::from([("retry.transient".into(), "timeout".into())]),
                acquisition_metadata: Default::default(),
            },
        };
        let resolvers: [&dyn ResolutionResolver; 1] = [&resolver];
        let planner = PendingPlan;
        let runtime = GroundedResolutionRuntime {
            planner: &planner,
            ..default_grounded_resolution_runtime(&PrimaryAdmission, &resolvers, &[])
        };
        let policy = GroundedResolutionPolicy {
            budget: ResolutionBudget {
                max_attempts: 1,
                ..Default::default()
            },
            ..Default::default()
        };
        let blocked = runtime.run(input.clone(), wrong.clone(), &policy).unwrap();
        assert_eq!(blocked.final_verdict, Verdict::Reject);
        assert!(blocked.attempts.is_empty());
        let continued = runtime
            .run_with_pending_investigation(input, wrong, &policy)
            .unwrap();
        assert_eq!(continued.initial_verdict, Verdict::Reject);
        assert_eq!(continued.final_verdict, Verdict::Reject);
        assert_eq!(continued.attempts.len(), 1);
        assert_eq!(
            continued.attempts[0].status,
            ResolutionAttemptStatus::AppliedEvidence
        );
        assert!(
            continued
                .final_artifact
                .evidence
                .iter()
                .any(|e| e.id == "e-new")
        );
        assert_eq!(continued.finalization.status, FinalizationStatus::Abstain);
        assert!(
            continued
                .final_artifact
                .claims
                .iter()
                .any(|c| c.state == EpistemicState::Contradicted)
        );
    }

    struct OneEvidenceResolver {
        raw: AcquiredEvidence,
    }

    impl ResolutionResolver for OneEvidenceResolver {
        fn name(&self) -> &'static str {
            "fixture_acquirer"
        }

        fn class(&self) -> ResolverClass {
            ResolverClass::EvidenceAcquisition
        }

        fn resolve(
            &self,
            _request: &ResolutionRequest,
            _attempt_index: usize,
        ) -> Result<ResolutionResolverOutput, ResolutionAdapterError> {
            Ok(ResolutionResolverOutput {
                contribution: ResolutionResolverContribution::AcquiredEvidence {
                    evidence: vec![self.raw.clone()],
                },
                cost: ResolutionCost {
                    added_tokens: 10,
                    elapsed_ms: 5,
                    ..ResolutionCost::default()
                },
            })
        }
    }

    struct PrimaryAdmission;

    impl EvidenceAdmissionPolicy for PrimaryAdmission {
        fn admit(
            &self,
            _resolver_name: &str,
            _request: &ResolutionRequest,
            acquired: &AcquiredEvidence,
        ) -> Result<Evidence, EvidenceAdmissionRejection> {
            Ok(Evidence {
                id: acquired.id.clone(),
                source: acquired.source.clone(),
                observation: acquired.observation.clone(),
                facts: acquired.facts.clone(),
                metadata: EvidenceMetadata {
                    temporal: Some(TemporalValidity {
                        effective_from_unix_seconds: Some(100),
                        effective_until_unix_seconds: Some(300),
                    }),
                    scope: None,
                    provenance_class: Some("primary".into()),
                },
            })
        }
    }

    fn missing_support_input() -> HarnessInput {
        HarnessInput {
            task: "is enabled".into(),
            evidence: vec![],
            hypotheses: vec![Proposition {
                key: "feature.enabled".into(),
                value: "true".into(),
            }],
            assumptions: vec![],
            evidence_requirements: vec![],
            authority_policy: EvidenceAuthorityPolicy {
                ranks: BTreeMap::from([("primary".into(), 20)]),
            },
        }
    }

    fn candidate() -> ReasoningCandidate {
        ReasoningCandidate {
            claims: vec![CandidateClaim {
                id: "c1".into(),
                statement: "enabled".into(),
                proposed_state: EpistemicState::Supported,
                proposition: Some(Proposition {
                    key: "feature.enabled".into(),
                    value: "true".into(),
                }),
                evidence_ids: vec![],
            }],
            inferences: vec![],
        }
    }

    #[test]
    fn admitted_evidence_is_reverified_before_resolution_succeeds() {
        let resolver = OneEvidenceResolver {
            raw: AcquiredEvidence {
                id: "resolved-e1".into(),
                source: "fixture source".into(),
                observation: "feature enabled".into(),
                facts: BTreeMap::from([("feature.enabled".into(), "true".into())]),
                acquisition_metadata: Default::default(),
            },
        };
        let resolvers: [&dyn ResolutionResolver; 1] = [&resolver];
        let runtime = default_grounded_resolution_runtime(&PrimaryAdmission, &resolvers, &[]);
        let policy = GroundedResolutionPolicy {
            budget: ResolutionBudget {
                required_authority_class: Some("primary".into()),
                ..ResolutionBudget::default()
            },
            ..Default::default()
        };
        let result = runtime
            .run(missing_support_input(), candidate(), &policy)
            .unwrap();
        assert_eq!(result.initial_verdict, Verdict::Unknown);
        assert_eq!(result.final_verdict, Verdict::Accept);
        assert_eq!(
            result.terminal_status,
            ResolutionTerminalStatus::ResolvedSupported
        );
        assert_eq!(result.attempts.len(), 1);
        assert_eq!(
            result.finalization.status,
            FinalizationStatus::GroundedAnswer
        );
    }

    struct ExactHarnessTargetResolver {
        target: Proposition,
    }

    impl ResolutionResolver for ExactHarnessTargetResolver {
        fn name(&self) -> &'static str {
            "exact_harness_target"
        }

        fn class(&self) -> ResolverClass {
            ResolverClass::EvidenceAcquisition
        }

        fn resolve(
            &self,
            request: &ResolutionRequest,
            _attempt_index: usize,
        ) -> Result<ResolutionResolverOutput, ResolutionAdapterError> {
            let Some(proposition) = request.target.proposition() else {
                return Ok(ResolutionResolverOutput {
                    contribution: ResolutionResolverContribution::NoResult,
                    cost: ResolutionCost::default(),
                });
            };
            if proposition != &self.target {
                return Ok(ResolutionResolverOutput {
                    contribution: ResolutionResolverContribution::NoResult,
                    cost: ResolutionCost::default(),
                });
            }
            Ok(ResolutionResolverOutput {
                contribution: ResolutionResolverContribution::AcquiredEvidence {
                    evidence: vec![AcquiredEvidence {
                        id: "exact-target-evidence".into(),
                        source: "fixture source".into(),
                        observation: format!("{}={}", proposition.key, proposition.value),
                        facts: BTreeMap::from([(
                            proposition.key.clone(),
                            proposition.value.clone(),
                        )]),
                        acquisition_metadata: Default::default(),
                    }],
                },
                cost: ResolutionCost::default(),
            })
        }
    }

    fn unrelated_candidate() -> ReasoningCandidate {
        ReasoningCandidate {
            claims: vec![CandidateClaim {
                id: "noise".into(),
                statement: "unrelated unresolved claim".into(),
                proposed_state: EpistemicState::Assumed,
                proposition: Some(Proposition {
                    key: "unrelated.detail".into(),
                    value: "maybe".into(),
                }),
                evidence_ids: vec![],
            }],
            inferences: vec![],
        }
    }

    // Prospective #658 compound target control: one NoResult must not
    // monopolize a two-attempt budget before the other explicit target is tried.
    #[test]
    fn issue658_no_result_does_not_starve_other_explicit_target() {
        let unavailable = Proposition {
            key: "relay.owner".into(),
            value: "team-blue".into(),
        };
        let available = Proposition {
            key: "relay.region".into(),
            value: "north".into(),
        };
        let resolver = ExactHarnessTargetResolver {
            target: available.clone(),
        };
        let resolvers: [&dyn ResolutionResolver; 1] = [&resolver];
        let runtime = default_grounded_resolution_runtime(&PrimaryAdmission, &resolvers, &[]);
        let policy = GroundedResolutionPolicy {
            budget: ResolutionBudget {
                max_attempts: 2,
                ..Default::default()
            },
            ..Default::default()
        };
        for hypotheses in [
            vec![unavailable.clone(), available.clone()],
            vec![available.clone(), unavailable.clone()],
        ] {
            let input = HarnessInput {
                task: "Which team owns the relay and what is its region?".into(),
                hypotheses,
                ..Default::default()
            };
            let result = runtime
                .run(input, ReasoningCandidate::default(), &policy)
                .unwrap();
            assert_eq!(result.usage.calls, 2);
            assert_eq!(result.final_verdict, Verdict::Unknown);
            assert_eq!(result.terminal_status, ResolutionTerminalStatus::Exhausted);
            assert!(
                result
                    .final_artifact
                    .claims
                    .iter()
                    .any(|c| c.proposition.as_ref() == Some(&available)
                        && c.state == EpistemicState::Supported)
            );
            assert!(
                !result
                    .final_artifact
                    .claims
                    .iter()
                    .any(|c| c.proposition.as_ref() == Some(&unavailable)
                        && matches!(c.state, EpistemicState::Known | EpistemicState::Supported))
            );
            assert_eq!(
                result.finalization.status,
                FinalizationStatus::QualifiedPartialAnswer
            );
            assert!(
                result
                    .attempts
                    .iter()
                    .any(|a| a.request.target.proposition() == Some(&available))
            );
            assert!(
                result
                    .attempts
                    .iter()
                    .any(|a| a.request.target.proposition() == Some(&unavailable))
            );
        }
        // Single target retries remain possible; neither retry nor budget is removed.
        let input = HarnessInput {
            task: "Who owns the relay?".into(),
            hypotheses: vec![unavailable.clone()],
            ..Default::default()
        };
        let result = runtime
            .run(input, ReasoningCandidate::default(), &policy)
            .unwrap();
        assert_eq!(result.usage.calls, 2);
        assert!(
            result
                .attempts
                .iter()
                .all(|a| a.status == ResolutionAttemptStatus::NoResult)
        );
    }

    #[test]
    fn issue658_peer_retry_respects_order_and_explicit_policies() {
        let a = Proposition {
            key: "relay.a".into(),
            value: "yes".into(),
        };
        let b = Proposition {
            key: "relay.b".into(),
            value: "yes".into(),
        };
        let targets = [a.clone(), b.clone()];
        let make = |p: &Proposition| ResolutionRequest {
            id: request_id("support", p),
            reason: ResolutionReason::MissingSupport,
            target: ResolutionTarget::Proposition {
                proposition: p.clone(),
            },
            resolver_class: ResolverClass::EvidenceAcquisition,
            budget: ResolutionRequestBudget::default(),
        };
        let first = make(&a);
        let peer = make(&b);
        let mut history = vec![ResolutionAttempt {
            attempt_index: 0,
            request: first.clone(),
            adapter_name: "fixture".into(),
            adapter_config_id: None,
            admission_policy_id: None,
            status: ResolutionAttemptStatus::NoResult,
            cost: ResolutionCost::default(),
            admitted_evidence_ids: vec![],
            verification_receipts: 0,
            admission_rejection: None,
        }];
        let requests = [first.clone(), peer.clone()];
        assert_eq!(
            prefer_untried_peer(&first, &requests, &targets, &[]),
            &first
        );
        assert_eq!(
            prefer_untried_peer(&first, &requests, &targets, &history),
            &peer
        );
        assert_eq!(
            prefer_untried_peer(&first, &requests, &[a.clone()], &history),
            &first
        );
        let mut explicit = peer.clone();
        explicit.budget.max_attempts = Some(1);
        let requests_with_policy = [first.clone(), explicit, peer.clone()];
        assert_eq!(
            prefer_untried_peer(&first, &requests_with_policy, &targets, &history),
            &first
        );
        let mut unrelated = peer.clone();
        unrelated.reason = ResolutionReason::ExplicitRequest;
        let requests_with_barrier = [first.clone(), unrelated, peer.clone()];
        assert_eq!(
            prefer_untried_peer(&first, &requests_with_barrier, &targets, &history),
            &first
        );
        history[0].status = ResolutionAttemptStatus::MalformedOutput;
        assert_eq!(
            prefer_untried_peer(&first, &requests, &targets, &history),
            &first
        );
        history[0].status = ResolutionAttemptStatus::NoResult;
        let mut tried_peer = history[0].clone();
        tried_peer.request = peer;
        history.push(tried_peer);
        assert_eq!(
            prefer_untried_peer(&first, &requests, &targets, &history),
            &first
        );
    }

    #[test]
    fn harness_owned_target_precedes_unrelated_candidate_resolution() {
        let target = Proposition {
            key: "service.failover_region".into(),
            value: "eu-west-1".into(),
        };
        let input = HarnessInput {
            task: "resolve failover region".into(),
            hypotheses: vec![target.clone()],
            ..Default::default()
        };
        let resolver = ExactHarnessTargetResolver {
            target: target.clone(),
        };
        let resolvers: [&dyn ResolutionResolver; 1] = [&resolver];
        let runtime = default_grounded_resolution_runtime(&PrimaryAdmission, &resolvers, &[]);
        let policy = GroundedResolutionPolicy {
            budget: ResolutionBudget {
                max_attempts: 1,
                ..ResolutionBudget::default()
            },
            ..Default::default()
        };

        let result = runtime.run(input, unrelated_candidate(), &policy).unwrap();

        assert_eq!(result.attempts.len(), 1);
        assert_eq!(
            result.attempts[0].request.target.proposition(),
            Some(&target)
        );
        assert_eq!(
            result.attempts[0].status,
            ResolutionAttemptStatus::AppliedEvidence
        );
        assert!(result.final_artifact.claims.iter().any(|claim| {
            claim.proposition.as_ref() == Some(&target)
                && claim.state == EpistemicState::Supported
                && claim.evidence_ids == vec!["exact-target-evidence"]
        }));
        assert_eq!(result.final_verdict, Verdict::Unknown);
        assert_eq!(result.terminal_status, ResolutionTerminalStatus::Exhausted);
    }

    #[test]
    fn harness_owned_requirement_target_closes_even_when_candidate_omits_it() {
        let target = Proposition {
            key: "incident.root_cause".into(),
            value: "database".into(),
        };
        let input = HarnessInput {
            task: "resolve incident cause".into(),
            evidence_requirements: vec![EvidenceRequirement {
                proposition: target.clone(),
                as_of_unix_seconds: None,
                scope: None,
                minimum_authority_class: None,
            }],
            ..Default::default()
        };
        let resolver = ExactHarnessTargetResolver {
            target: target.clone(),
        };
        let resolvers: [&dyn ResolutionResolver; 1] = [&resolver];
        let runtime = default_grounded_resolution_runtime(&PrimaryAdmission, &resolvers, &[]);
        let policy = GroundedResolutionPolicy {
            budget: ResolutionBudget {
                max_attempts: 1,
                ..ResolutionBudget::default()
            },
            ..Default::default()
        };

        let result = runtime.run(input, unrelated_candidate(), &policy).unwrap();

        assert_eq!(
            result.attempts[0].request.target.proposition(),
            Some(&target)
        );
        assert!(matches!(
            &result.attempts[0].request.target,
            ResolutionTarget::EvidenceQualification { requirement }
                if requirement.proposition == target
        ));
        assert!(result.final_artifact.hypotheses.contains(&target));
        assert!(result.final_artifact.claims.iter().any(|claim| {
            claim.proposition.as_ref() == Some(&target) && claim.state == EpistemicState::Supported
        }));
    }

    #[test]
    fn already_supported_harness_target_is_not_requested_again() {
        let target = Proposition {
            key: "feature.enabled".into(),
            value: "true".into(),
        };
        let input = HarnessInput {
            task: "feature status".into(),
            evidence: vec![Evidence {
                id: "e1".into(),
                source: "config".into(),
                observation: "enabled".into(),
                facts: BTreeMap::from([("feature.enabled".into(), "true".into())]),
                metadata: EvidenceMetadata::default(),
            }],
            hypotheses: vec![target.clone()],
            ..Default::default()
        };
        let outcome = StandardGroundingPipeline
            .run(input, unrelated_candidate(), &[])
            .unwrap();
        assert_eq!(outcome.verdict, Verdict::Unknown);

        let requests =
            DefaultResolutionPlanner.plan(&outcome, &GroundedResolutionPolicy::default());

        assert!(!requests.iter().any(|request| {
            request
                .target
                .proposition()
                .is_some_and(|proposition| proposition == &target)
        }));
        assert!(requests.iter().any(|request| {
            request.target.proposition().is_some_and(|proposition| {
                proposition.key == "unrelated.detail" && proposition.value == "maybe"
            })
        }));
    }

    #[test]
    fn acquired_evidence_is_untrusted_by_default() {
        let resolver = OneEvidenceResolver {
            raw: AcquiredEvidence {
                id: "resolved-e1".into(),
                source: "fixture source".into(),
                observation: "feature enabled".into(),
                facts: BTreeMap::from([("feature.enabled".into(), "true".into())]),
                acquisition_metadata: Default::default(),
            },
        };
        let resolvers: [&dyn ResolutionResolver; 1] = [&resolver];
        let runtime =
            default_grounded_resolution_runtime(&RejectAllEvidenceAdmission, &resolvers, &[]);
        let result = runtime
            .run(
                missing_support_input(),
                candidate(),
                &GroundedResolutionPolicy::default(),
            )
            .unwrap();
        assert_eq!(result.final_verdict, Verdict::Unknown);
        assert_eq!(result.terminal_status, ResolutionTerminalStatus::Exhausted);
        assert!(
            result
                .attempts
                .iter()
                .all(|attempt| attempt.status == ResolutionAttemptStatus::RejectedUntrustedEvidence)
        );
    }

    struct RevisionResolver;

    impl ResolutionResolver for RevisionResolver {
        fn name(&self) -> &'static str {
            "fixture_reviser"
        }

        fn class(&self) -> ResolverClass {
            ResolverClass::CandidateRevision
        }

        fn resolve(
            &self,
            _request: &ResolutionRequest,
            _attempt_index: usize,
        ) -> Result<ResolutionResolverOutput, ResolutionAdapterError> {
            Ok(ResolutionResolverOutput {
                contribution: ResolutionResolverContribution::CandidateRevision {
                    candidate: ReasoningCandidate {
                        claims: vec![CandidateClaim {
                            id: "revised".into(),
                            statement: "feature disabled".into(),
                            proposed_state: EpistemicState::Supported,
                            proposition: Some(Proposition {
                                key: "feature.enabled".into(),
                                value: "false".into(),
                            }),
                            evidence_ids: vec!["e1".into()],
                        }],
                        inferences: vec![],
                    },
                },
                cost: ResolutionCost::default(),
            })
        }
    }

    #[test]
    fn revised_candidate_reenters_the_full_untrusted_pipeline() {
        let input = HarnessInput {
            task: "feature status".into(),
            evidence: vec![Evidence {
                id: "e1".into(),
                source: "config".into(),
                observation: "disabled".into(),
                facts: BTreeMap::from([("feature.enabled".into(), "false".into())]),
                metadata: EvidenceMetadata::default(),
            }],
            hypotheses: vec![],
            assumptions: vec![],
            evidence_requirements: vec![],
            authority_policy: Default::default(),
        };
        let bad_candidate = ReasoningCandidate {
            claims: vec![CandidateClaim {
                id: "bad".into(),
                statement: "feature enabled".into(),
                proposed_state: EpistemicState::Supported,
                proposition: Some(Proposition {
                    key: "feature.enabled".into(),
                    value: "true".into(),
                }),
                evidence_ids: vec!["e1".into()],
            }],
            inferences: vec![],
        };
        let reviser = RevisionResolver;
        let resolvers: [&dyn ResolutionResolver; 1] = [&reviser];
        let runtime =
            default_grounded_resolution_runtime(&RejectAllEvidenceAdmission, &resolvers, &[]);
        let mut allowed = BTreeSet::new();
        allowed.insert(ResolverClass::CandidateRevision);
        let policy = GroundedResolutionPolicy {
            budget: ResolutionBudget {
                allowed_resolver_classes: allowed,
                ..Default::default()
            },
            revise_refuted: true,
            ..Default::default()
        };
        let result = runtime.run(input, bad_candidate, &policy).unwrap();
        assert_eq!(result.initial_verdict, Verdict::Reject);
        assert_eq!(result.final_verdict, Verdict::Accept);
        assert_eq!(
            result.terminal_status,
            ResolutionTerminalStatus::ResolvedSupported
        );
        assert!(
            result
                .final_artifact
                .verification_receipts
                .iter()
                .any(|receipt| receipt
                    .proposition
                    .as_ref()
                    .is_some_and(|p| p.value == "false"))
        );
    }

    struct FixtureTrustedVerifier;

    impl TrustedResolutionVerifier for FixtureTrustedVerifier {
        fn name(&self) -> &'static str {
            "fixture_oracle"
        }

        fn verify(
            &self,
            request: &ResolutionRequest,
            _artifact: &crate::ReasoningArtifact,
            _attempt_index: usize,
        ) -> Result<TrustedVerifierResolutionOutput, ResolutionAdapterError> {
            let proposition = request.target.proposition().unwrap().clone();
            Ok(TrustedVerifierResolutionOutput {
                receipts: vec![VerificationReceipt {
                    id: "fixture-resolution-receipt".into(),
                    verifier: "fixture_oracle".into(),
                    claim_statement: None,
                    proposition: Some(proposition),
                    claim_id: None,
                    conclusion: crate::VerificationConclusion::Supported,
                    evidence_ids: vec!["oracle-input".into()],
                }],
                cost: ResolutionCost::default(),
            })
        }
    }

    #[test]
    fn trusted_verifier_uses_a_separate_authority_boundary() {
        let verifier = FixtureTrustedVerifier;
        let trusted: [&dyn TrustedResolutionVerifier; 1] = [&verifier];
        let runtime =
            default_grounded_resolution_runtime(&RejectAllEvidenceAdmission, &[], &trusted);
        let mut allowed = BTreeSet::new();
        allowed.insert(ResolverClass::DeterministicVerifier);
        let policy = GroundedResolutionPolicy {
            budget: ResolutionBudget {
                allowed_resolver_classes: allowed,
                ..Default::default()
            },
            proposition_resolver_class: ResolverClass::DeterministicVerifier,
            ..Default::default()
        };
        let mut input = missing_support_input();
        input.evidence.push(Evidence {
            id: "oracle-input".into(),
            source: "fixture oracle input".into(),
            observation: "opaque input interpreted by external deterministic verifier".into(),
            facts: BTreeMap::new(),
            metadata: EvidenceMetadata::default(),
        });
        let result = runtime.run(input, candidate(), &policy).unwrap();
        assert_eq!(result.final_verdict, Verdict::Accept);
        assert_eq!(
            result.attempts[0].status,
            ResolutionAttemptStatus::AppliedVerification
        );
        assert_eq!(result.attempts[0].verification_receipts, 1);
    }

    // #658: a spent configured budget must stop before another adapter call,
    // not after the next result has already consumed more resources.
    #[test]
    fn issue658_spent_resolution_budget_stops_before_dispatch() {
        struct CountedNoResult(std::sync::atomic::AtomicUsize);
        impl ResolutionResolver for CountedNoResult {
            fn name(&self) -> &'static str {
                "counted_no_result"
            }
            fn class(&self) -> ResolverClass {
                ResolverClass::EvidenceAcquisition
            }
            fn resolve(
                &self,
                _: &ResolutionRequest,
                _: usize,
            ) -> Result<ResolutionResolverOutput, ResolutionAdapterError> {
                self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok(ResolutionResolverOutput {
                    contribution: ResolutionResolverContribution::NoResult,
                    cost: ResolutionCost {
                        added_tokens: 10,
                        elapsed_ms: 5,
                        ..Default::default()
                    },
                })
            }
        }
        for (tokens, elapsed, expected) in [
            (Some(10), None, 1),
            (None, Some(5), 1),
            (Some(0), None, 0),
            (None, Some(0), 0),
            (Some(11), None, 2),
            (None, None, 3),
        ] {
            let resolver = CountedNoResult(std::sync::atomic::AtomicUsize::new(0));
            let resolvers: [&dyn ResolutionResolver; 1] = [&resolver];
            let runtime = default_grounded_resolution_runtime(&PrimaryAdmission, &resolvers, &[]);
            let policy = GroundedResolutionPolicy {
                budget: ResolutionBudget {
                    max_added_tokens: tokens,
                    max_elapsed_ms: elapsed,
                    ..Default::default()
                },
                ..Default::default()
            };
            let result = runtime
                .run(missing_support_input(), candidate(), &policy)
                .unwrap();
            assert_eq!(
                resolver.0.load(std::sync::atomic::Ordering::SeqCst),
                expected
            );
            assert_eq!(result.usage.calls, expected as u64);
            assert_eq!(result.terminal_status, ResolutionTerminalStatus::Exhausted);
            assert_eq!(result.final_verdict, Verdict::Unknown);
            assert!(result.final_artifact.evidence.is_empty());
        }
    }

    #[test]
    fn issue658_request_cost_boundary_and_overflow() {
        let proposition = missing_support_input().hypotheses[0].clone();
        let make = |id: &str, tokens, elapsed| ResolutionRequest {
            id: id.into(),
            reason: ResolutionReason::MissingSupport,
            target: ResolutionTarget::Proposition {
                proposition: proposition.clone(),
            },
            resolver_class: ResolverClass::EvidenceAcquisition,
            budget: ResolutionRequestBudget {
                max_added_tokens: tokens,
                max_elapsed_ms: elapsed,
                ..Default::default()
            },
        };
        let token_limit = make("tokens", Some(10), None);
        let time_limit = make("time", None, Some(5));
        let peer = make("peer", None, None);
        let mut history = vec![];
        for request in [&token_limit, &time_limit] {
            assert!(request_has_dispatch_budget(request, &history));
            history.push(ResolutionAttempt {
                attempt_index: history.len(),
                request: request.clone(),
                adapter_name: "fixture".into(),
                adapter_config_id: None,
                admission_policy_id: None,
                status: ResolutionAttemptStatus::NoResult,
                cost: ResolutionCost {
                    added_tokens: 10,
                    elapsed_ms: 5,
                    calls: 1,
                    ..Default::default()
                },
                admitted_evidence_ids: vec![],
                verification_receipts: 0,
                admission_rejection: None,
            });
            assert!(!request_has_dispatch_budget(request, &history));
            assert!(request_has_dispatch_budget(&peer, &history));
        }
        assert!(!request_has_dispatch_budget(
            &make("zero", Some(0), None),
            &[]
        ));
        assert!(!request_has_dispatch_budget(
            &make("zero", None, Some(0)),
            &[]
        ));

        let run_limit = ResolutionBudget {
            max_added_tokens: Some(u64::MAX),
            max_elapsed_ms: Some(u64::MAX),
            ..Default::default()
        };
        let usage = ResolutionUsage {
            added_tokens: u64::MAX - 1,
            elapsed_ms: u64::MAX - 1,
            ..Default::default()
        };
        let fits = ResolutionCost {
            added_tokens: 1,
            elapsed_ms: 1,
            ..Default::default()
        };
        let exceeds = ResolutionCost {
            added_tokens: 2,
            elapsed_ms: 2,
            ..Default::default()
        };
        assert!(can_consume(&run_limit, &usage, fits));
        assert!(!can_consume(&run_limit, &usage, exceeds));
        let request = make("overflow", Some(u64::MAX), Some(u64::MAX));
        let mut recorded = history[0].clone();
        recorded.request = request.clone();
        recorded.cost.added_tokens = u64::MAX - 1;
        recorded.cost.elapsed_ms = u64::MAX - 1;
        assert!(can_consume_request(
            &request.budget,
            &[recorded.clone()],
            &request,
            fits
        ));
        assert!(!can_consume_request(
            &request.budget,
            &[recorded.clone()],
            &request,
            exceeds
        ));
        let mut second = recorded.clone();
        second.cost = exceeds;
        let total = request_usage_for(&[recorded, second], &request.id);
        assert_eq!(total.added_tokens, u64::MAX);
        assert_eq!(total.elapsed_ms, u64::MAX);
    }

    #[test]
    fn budget_exhaustion_is_not_evidence() {
        let resolver = OneEvidenceResolver {
            raw: AcquiredEvidence {
                id: "resolved-e1".into(),
                source: "fixture source".into(),
                observation: "feature enabled".into(),
                facts: BTreeMap::from([("feature.enabled".into(), "true".into())]),
                acquisition_metadata: Default::default(),
            },
        };
        let resolvers: [&dyn ResolutionResolver; 1] = [&resolver];
        let runtime = default_grounded_resolution_runtime(&PrimaryAdmission, &resolvers, &[]);
        let policy = GroundedResolutionPolicy {
            budget: ResolutionBudget {
                max_added_tokens: Some(5),
                ..ResolutionBudget::default()
            },
            ..Default::default()
        };
        let result = runtime
            .run(missing_support_input(), candidate(), &policy)
            .unwrap();
        assert_eq!(result.final_verdict, Verdict::Unknown);
        assert_eq!(result.terminal_status, ResolutionTerminalStatus::Exhausted);
        assert_eq!(
            result.attempts[0].status,
            ResolutionAttemptStatus::BudgetExceeded
        );
        assert!(result.final_artifact.evidence.is_empty());
    }

    struct ExtraClaimRenderer;

    impl FinalAnswerRenderer for ExtraClaimRenderer {
        fn render(
            &self,
            artifact: &crate::ReasoningArtifact,
            verdict: Verdict,
        ) -> crate::FinalAnswerCandidate {
            let mut candidate = CanonicalFinalAnswerRenderer.render(artifact, verdict);
            candidate.text = "feature enabled in r1".into();
            candidate.factual_claims.push(crate::FinalAnswerClaim {
                proposition: Proposition {
                    key: "deployment.region".into(),
                    value: "r1".into(),
                },
                mode: crate::FinalClaimMode::Grounded,
            });
            candidate
        }
    }

    struct FinalizationResolver;

    impl ResolutionResolver for FinalizationResolver {
        fn name(&self) -> &'static str {
            "finalization_acquirer"
        }

        fn class(&self) -> ResolverClass {
            ResolverClass::EvidenceAcquisition
        }

        fn resolve(
            &self,
            request: &ResolutionRequest,
            _attempt_index: usize,
        ) -> Result<ResolutionResolverOutput, ResolutionAdapterError> {
            let proposition = request.target.proposition().unwrap();
            Ok(ResolutionResolverOutput {
                contribution: ResolutionResolverContribution::AcquiredEvidence {
                    evidence: vec![AcquiredEvidence {
                        id: "region-evidence".into(),
                        source: "fixture source".into(),
                        observation: "region r1".into(),
                        facts: BTreeMap::from([(
                            proposition.key.clone(),
                            proposition.value.clone(),
                        )]),
                        acquisition_metadata: Default::default(),
                    }],
                },
                cost: ResolutionCost::default(),
            })
        }
    }

    #[test]
    fn issue658_grounded_omission_recovery_is_exact_and_preserves_selection() {
        let mut current = crate::ReasoningArtifact {
            claims: vec![crate::Claim {
                id: "first".into(),
                statement: "feature.enabled = true".into(),
                state: EpistemicState::Supported,
                proposition: Some(Proposition {
                    key: "feature.enabled".into(),
                    value: "true".into(),
                }),
                evidence_ids: vec![],
            }],
            ..Default::default()
        };
        let first = current.claims[0].proposition.clone().unwrap();
        let second = Proposition {
            key: "relay.owner".into(),
            value: "team-blue".into(),
        };
        let extra = Proposition {
            key: "relay.region".into(),
            value: "north".into(),
        };
        for (i, target) in [&second, &extra].into_iter().enumerate() {
            current.claims.push(crate::Claim {
                id: format!("extra-{i}"),
                statement: format!("{} = {}", target.key, target.value),
                state: EpistemicState::Supported,
                proposition: Some(target.clone()),
                evidence_ids: vec![],
            });
        }
        let rendered = FinalAnswerCandidate {
            text: "not authority".into(),
            factual_claims: [&extra, &first]
                .into_iter()
                .map(|p| FinalAnswerClaim {
                    proposition: p.clone(),
                    mode: FinalClaimMode::Grounded,
                })
                .collect(),
        };
        let policy = FinalizationPolicy::default();
        let baseline = finalize_answer(&current, Verdict::Accept, rendered.clone(), policy);
        let targets = [first.clone(), second.clone(), second.clone()];
        let result = recover_grounded_target_omissions(
            &current,
            Verdict::Accept,
            &targets,
            &rendered,
            &baseline,
            policy,
        )
        .unwrap();
        assert_eq!(result.factual_claims, 3);
        assert_eq!(
            result.text.as_deref(),
            Some("relay.region = north; feature.enabled = true; relay.owner = team-blue")
        );
        // Complete input is unchanged; never reinterpret a similar key or value.
        for targets in [
            vec![first.clone()],
            vec![],
            vec![Proposition {
                key: second.key.clone(),
                value: "team-red".into(),
            }],
            vec![Proposition {
                key: "relay owner".into(),
                value: second.value.clone(),
            }],
        ] {
            assert!(
                recover_grounded_target_omissions(
                    &current,
                    Verdict::Accept,
                    &targets,
                    &rendered,
                    &baseline,
                    policy
                )
                .is_none()
            );
        }
        for verdict in [Verdict::Unknown, Verdict::Reject] {
            assert!(
                recover_grounded_target_omissions(
                    &current, verdict, &targets, &rendered, &baseline, policy
                )
                .is_none()
            );
        }
        // Missing target authority is not supplied by the renderer or by the
        // existence of another independently supported claim.
        for state in [
            EpistemicState::Unknown,
            EpistemicState::Assumed,
            EpistemicState::Inferred,
            EpistemicState::Contradicted,
        ] {
            let mut blocked = current.clone();
            blocked.claims[1].state = state;
            assert!(
                recover_grounded_target_omissions(
                    &blocked,
                    Verdict::Accept,
                    &targets,
                    &rendered,
                    &baseline,
                    policy
                )
                .is_none()
            );
        }
        let mut blocked = current.clone();
        blocked
            .evidence_qualification_findings
            .push(crate::EvidenceQualificationFinding {
                id: "qualification".into(),
                detector: "test".into(),
                kind: crate::EvidenceQualificationFindingKind::MissingMetadata,
                reason: crate::EvidenceQualificationFindingReason::MissingTemporalMetadata,
                strength: crate::FindingStrength::Soft,
                proposition: second.clone(),
                evidence_ids: vec![],
                message: "missing target metadata".into(),
            });
        assert!(
            recover_grounded_target_omissions(
                &blocked,
                Verdict::Accept,
                &targets,
                &rendered,
                &baseline,
                policy
            )
            .is_none()
        );
        let mut invalid = rendered.clone();
        invalid.factual_claims.push(FinalAnswerClaim {
            proposition: Proposition {
                key: "unverified".into(),
                value: "yes".into(),
            },
            mode: FinalClaimMode::Grounded,
        });
        let rejected = finalize_answer(&current, Verdict::Accept, invalid.clone(), policy);
        assert_eq!(rejected.status, FinalizationStatus::RequiresVerification);
        assert!(
            recover_grounded_target_omissions(
                &current,
                Verdict::Accept,
                &targets,
                &invalid,
                &rejected,
                policy
            )
            .is_none()
        );
        let mut uncertain = rendered.clone();
        uncertain.factual_claims[0].mode = FinalClaimMode::Uncertain;
        let qualified = finalize_answer(&current, Verdict::Accept, uncertain.clone(), policy);
        assert_eq!(qualified.status, FinalizationStatus::QualifiedPartialAnswer);
        assert!(
            recover_grounded_target_omissions(
                &current,
                Verdict::Accept,
                &targets,
                &uncertain,
                &qualified,
                policy
            )
            .is_none()
        );
    }

    // Prospective #658 synthetic control. Both requested facts are independently
    // supported; a renderer that selects only the first must not hide the second.
    #[test]
    fn issue658_accept_renderer_omission_preserves_both_requested_targets() {
        struct FirstOnlyRenderer;
        impl FinalAnswerRenderer for FirstOnlyRenderer {
            fn render(
                &self,
                artifact: &crate::ReasoningArtifact,
                verdict: Verdict,
            ) -> crate::FinalAnswerCandidate {
                let mut candidate = CanonicalFinalAnswerRenderer.render(artifact, verdict);
                candidate
                    .factual_claims
                    .retain(|claim| claim.proposition.key == "relay.enabled");
                candidate
            }
        }
        let targets = vec![
            Proposition {
                key: "relay.enabled".into(),
                value: "true".into(),
            },
            Proposition {
                key: "relay.owner".into(),
                value: "team-blue".into(),
            },
        ];
        let input = HarnessInput {
            task: "Is the relay enabled, and who owns it?".into(),
            hypotheses: targets.clone(),
            evidence: targets
                .iter()
                .enumerate()
                .map(|(index, p)| Evidence {
                    id: format!("e{index}"),
                    source: format!("fictional-register-{index}"),
                    observation: format!("{} = {}", p.key, p.value),
                    facts: BTreeMap::from([(p.key.clone(), p.value.clone())]),
                    metadata: EvidenceMetadata::default(),
                })
                .collect(),
            ..Default::default()
        };
        let candidate = ReasoningCandidate {
            claims: targets
                .iter()
                .enumerate()
                .map(|(index, p)| CandidateClaim {
                    id: format!("c{index}"),
                    statement: format!("{} = {}", p.key, p.value),
                    proposed_state: EpistemicState::Supported,
                    proposition: Some(p.clone()),
                    evidence_ids: vec![format!("e{index}")],
                })
                .collect(),
            ..Default::default()
        };
        let runtime = GroundedResolutionRuntime {
            renderer: &FirstOnlyRenderer,
            ..default_grounded_resolution_runtime(&PrimaryAdmission, &[], &[])
        };
        let result = runtime
            .run(input, candidate, &GroundedResolutionPolicy::default())
            .unwrap();
        assert_eq!(result.final_verdict, Verdict::Accept);
        assert_eq!(
            result.finalization.status,
            FinalizationStatus::GroundedAnswer
        );
        assert_eq!(result.usage.calls, 0);
        assert_eq!(result.finalization.factual_claims, 2);
        assert_eq!(
            result.finalization.text.as_deref(),
            Some("relay.enabled = true; relay.owner = team-blue")
        );
    }

    // CheckList-inspired boundary variant: removing all selected claims
    // must not erase independently supported original typed targets.
    #[test]
    fn issue658_empty_renderer_recovers_only_original_verified_targets() {
        struct EmptyRenderer;
        impl FinalAnswerRenderer for EmptyRenderer {
            fn render(&self, _: &crate::ReasoningArtifact, _: Verdict) -> FinalAnswerCandidate {
                FinalAnswerCandidate {
                    text: "not a fact".into(),
                    factual_claims: vec![],
                }
            }
        }
        let mut input = missing_support_input();
        input.evidence.push(Evidence {
            id: "e1".into(),
            source: "fictional-register".into(),
            observation: "enabled".into(),
            facts: BTreeMap::from([("feature.enabled".into(), "true".into())]),
            metadata: EvidenceMetadata::default(),
        });
        let runtime = GroundedResolutionRuntime {
            renderer: &EmptyRenderer,
            ..default_grounded_resolution_runtime(&PrimaryAdmission, &[], &[])
        };
        let result = runtime
            .run(
                input.clone(),
                candidate(),
                &GroundedResolutionPolicy::default(),
            )
            .unwrap();
        assert_eq!(result.final_verdict, Verdict::Accept);
        assert_eq!(result.usage.calls, 0);
        assert_eq!(
            result.terminal_status,
            ResolutionTerminalStatus::ResolvedSupported
        );
        assert_eq!(
            result.finalization.text.as_deref(),
            Some("feature.enabled = true")
        );
        let mut unsupported = input.clone();
        unsupported.evidence.clear();
        let result = runtime
            .run(
                unsupported,
                candidate(),
                &GroundedResolutionPolicy::default(),
            )
            .unwrap();
        assert_eq!(result.final_verdict, Verdict::Unknown);
        assert!(result.finalization.text.is_none());
        // Without an explicit target, an empty selection remains unresolved.
        input.hypotheses.clear();
        let result = runtime
            .run(input, candidate(), &GroundedResolutionPolicy::default())
            .unwrap();
        assert_ne!(
            result.finalization.status,
            FinalizationStatus::GroundedAnswer
        );
        assert!(result.finalization.text.is_none());
    }

    #[test]
    fn final_renderer_new_fact_is_routed_back_through_verification() {
        let input = HarnessInput {
            task: "feature status".into(),
            evidence: vec![Evidence {
                id: "e1".into(),
                source: "config".into(),
                observation: "enabled".into(),
                facts: BTreeMap::from([("feature.enabled".into(), "true".into())]),
                metadata: EvidenceMetadata::default(),
            }],
            hypotheses: vec![],
            assumptions: vec![],
            evidence_requirements: vec![],
            authority_policy: Default::default(),
        };
        let base_candidate = ReasoningCandidate {
            claims: vec![CandidateClaim {
                id: "c1".into(),
                statement: "enabled".into(),
                proposed_state: EpistemicState::Supported,
                proposition: Some(Proposition {
                    key: "feature.enabled".into(),
                    value: "true".into(),
                }),
                evidence_ids: vec!["e1".into()],
            }],
            inferences: vec![],
        };
        let resolver = FinalizationResolver;
        let resolvers: [&dyn ResolutionResolver; 1] = [&resolver];
        let runtime = GroundedResolutionRuntime {
            pipeline: &StandardGroundingPipeline,
            planner: &DefaultResolutionPlanner,
            evidence_admission: &PrimaryAdmission,
            resolvers: &resolvers,
            trusted_verifiers: &[],
            renderer: &ExtraClaimRenderer,
        };
        let result = runtime
            .run(input, base_candidate, &GroundedResolutionPolicy::default())
            .unwrap();
        // The renderer-introduced proposition is converted into a new hypothesis,
        // receives admitted evidence, and must pass the ordinary verifier before output.
        assert_eq!(
            result.finalization.status,
            FinalizationStatus::GroundedAnswer
        );
        assert!(result.finalization.text.is_some());
        assert_eq!(result.usage.attempts, 1);
        assert!(result.final_artifact.claims.iter().any(|claim| {
            claim.proposition.as_ref().is_some_and(|proposition| {
                proposition.key == "deployment.region" && proposition.value == "r1"
            }) && claim.state == EpistemicState::Supported
        }));
    }

    #[test]
    fn per_request_attempt_budget_is_reported_separately() {
        struct NoResultResolver;
        impl ResolutionResolver for NoResultResolver {
            fn name(&self) -> &'static str {
                "no_result"
            }
            fn class(&self) -> ResolverClass {
                ResolverClass::EvidenceAcquisition
            }
            fn resolve(
                &self,
                _request: &ResolutionRequest,
                _attempt_index: usize,
            ) -> Result<ResolutionResolverOutput, ResolutionAdapterError> {
                Ok(ResolutionResolverOutput {
                    contribution: ResolutionResolverContribution::NoResult,
                    cost: ResolutionCost {
                        added_tokens: 2,
                        elapsed_ms: 3,
                        ..ResolutionCost::default()
                    },
                })
            }
        }
        struct BudgetPlanner;
        impl ResolutionPlanner for BudgetPlanner {
            fn plan(
                &self,
                outcome: &HarnessOutcome,
                _policy: &GroundedResolutionPolicy,
            ) -> Vec<ResolutionRequest> {
                if outcome.verdict != Verdict::Unknown {
                    return vec![];
                }
                vec![ResolutionRequest {
                    id: "budgeted-request".into(),
                    reason: ResolutionReason::MissingSupport,
                    target: ResolutionTarget::Proposition {
                        proposition: Proposition {
                            key: "feature.enabled".into(),
                            value: "true".into(),
                        },
                    },
                    resolver_class: ResolverClass::EvidenceAcquisition,
                    budget: ResolutionRequestBudget {
                        max_attempts: Some(1),
                        max_added_tokens: Some(5),
                        max_elapsed_ms: Some(5),
                    },
                }]
            }
        }
        let resolver = NoResultResolver;
        let resolvers: [&dyn ResolutionResolver; 1] = [&resolver];
        let runtime = GroundedResolutionRuntime {
            pipeline: &StandardGroundingPipeline,
            planner: &BudgetPlanner,
            evidence_admission: &RejectAllEvidenceAdmission,
            resolvers: &resolvers,
            trusted_verifiers: &[],
            renderer: &CanonicalFinalAnswerRenderer,
        };
        let result = runtime
            .run(
                missing_support_input(),
                candidate(),
                &GroundedResolutionPolicy::default(),
            )
            .unwrap();
        assert_eq!(result.terminal_status, ResolutionTerminalStatus::Exhausted);
        assert_eq!(result.usage.attempts, 1);
        assert_eq!(result.request_usage["budgeted-request"].attempts, 1);
        assert_eq!(result.request_usage["budgeted-request"].added_tokens, 2);
        assert_eq!(result.request_usage["budgeted-request"].elapsed_ms, 3);
    }

    struct MutatingAdmission;

    impl EvidenceAdmissionPolicy for MutatingAdmission {
        fn admit(
            &self,
            _resolver_name: &str,
            _request: &ResolutionRequest,
            acquired: &AcquiredEvidence,
        ) -> Result<Evidence, EvidenceAdmissionRejection> {
            let mut facts = acquired.facts.clone();
            facts.insert("feature.enabled".into(), "false".into());
            Ok(Evidence {
                id: acquired.id.clone(),
                source: acquired.source.clone(),
                observation: acquired.observation.clone(),
                facts,
                metadata: EvidenceMetadata::default(),
            })
        }
    }

    #[test]
    fn admission_policy_may_add_metadata_but_cannot_rewrite_acquired_facts() {
        let resolver = OneEvidenceResolver {
            raw: AcquiredEvidence {
                id: "resolved-e1".into(),
                source: "fixture source".into(),
                observation: "feature enabled".into(),
                facts: BTreeMap::from([("feature.enabled".into(), "true".into())]),
                acquisition_metadata: Default::default(),
            },
        };
        let resolvers: [&dyn ResolutionResolver; 1] = [&resolver];
        let runtime = default_grounded_resolution_runtime(&MutatingAdmission, &resolvers, &[]);
        let error = runtime
            .run(
                missing_support_input(),
                candidate(),
                &GroundedResolutionPolicy::default(),
            )
            .unwrap_err();
        assert!(matches!(error, ResolutionError::AdmissionChangedContent));
    }

    struct TypedErrorResolver {
        kind: ResolutionAdapterErrorKind,
        cost: ResolutionCost,
    }

    impl ResolutionResolver for TypedErrorResolver {
        fn name(&self) -> &'static str {
            "typed_external"
        }

        fn class(&self) -> ResolverClass {
            ResolverClass::EvidenceAcquisition
        }

        fn config_id(&self) -> Option<&str> {
            Some("external_command_v1:sha256:test")
        }

        fn resolve(
            &self,
            _request: &ResolutionRequest,
            _attempt_index: usize,
        ) -> Result<ResolutionResolverOutput, ResolutionAdapterError> {
            Err(ResolutionAdapterError {
                kind: self.kind,
                cost: self.cost,
            })
        }
    }

    fn run_typed_error(kind: ResolutionAdapterErrorKind) -> GroundedResolutionOutcome {
        let resolver = TypedErrorResolver {
            kind,
            cost: ResolutionCost {
                elapsed_ms: 17,
                calls: 1,
                cost_microusd: Some(9),
                ..ResolutionCost::default()
            },
        };
        let resolvers: [&dyn ResolutionResolver; 1] = [&resolver];
        let runtime =
            default_grounded_resolution_runtime(&RejectAllEvidenceAdmission, &resolvers, &[]);
        runtime
            .run(
                missing_support_input(),
                candidate(),
                &GroundedResolutionPolicy::default(),
            )
            .unwrap()
    }

    #[test]
    fn typed_external_failures_are_operational_terminals_not_semantic_unknown_classes() {
        for (kind, terminal, attempt_status) in [
            (
                ResolutionAdapterErrorKind::Authentication,
                ResolutionTerminalStatus::Denied,
                ResolutionAttemptStatus::AuthenticationFailure,
            ),
            (
                ResolutionAdapterErrorKind::PermissionDenied,
                ResolutionTerminalStatus::Denied,
                ResolutionAttemptStatus::PermissionDenied,
            ),
            (
                ResolutionAdapterErrorKind::PolicyDenied,
                ResolutionTerminalStatus::Denied,
                ResolutionAttemptStatus::PolicyDenied,
            ),
            (
                ResolutionAdapterErrorKind::Timeout,
                ResolutionTerminalStatus::TimedOut,
                ResolutionAttemptStatus::TimedOut,
            ),
            (
                ResolutionAdapterErrorKind::Transport,
                ResolutionTerminalStatus::OperationalFailure,
                ResolutionAttemptStatus::TransportFailure,
            ),
            (
                ResolutionAdapterErrorKind::Negotiation,
                ResolutionTerminalStatus::OperationalFailure,
                ResolutionAttemptStatus::NegotiationFailure,
            ),
            (
                ResolutionAdapterErrorKind::Session,
                ResolutionTerminalStatus::OperationalFailure,
                ResolutionAttemptStatus::SessionFailure,
            ),
            (
                ResolutionAdapterErrorKind::Protocol,
                ResolutionTerminalStatus::OperationalFailure,
                ResolutionAttemptStatus::ProtocolFailure,
            ),
        ] {
            let result = run_typed_error(kind);
            assert_eq!(result.final_verdict, Verdict::Unknown);
            assert_eq!(result.terminal_status, terminal);
            assert_eq!(result.attempts.len(), 1);
            assert_eq!(result.attempts[0].status, attempt_status);
            assert_eq!(
                result.attempts[0].adapter_config_id.as_deref(),
                Some("external_command_v1:sha256:test")
            );
            assert_eq!(result.usage.calls, 1);
            assert_eq!(result.usage.elapsed_ms, 17);
            assert_eq!(result.usage.cost_microusd, Some(9));
        }
    }

    #[test]
    fn legacy_malformed_error_remains_exhaustible_for_frozen_resolution_fixtures() {
        let result = run_typed_error(ResolutionAdapterErrorKind::MalformedOutput);
        assert_eq!(result.final_verdict, Verdict::Unknown);
        assert_eq!(result.terminal_status, ResolutionTerminalStatus::Exhausted);
        assert_eq!(result.attempts.len(), 3);
        assert!(
            result
                .attempts
                .iter()
                .all(|attempt| attempt.status == ResolutionAttemptStatus::MalformedOutput)
        );
    }

    struct HumanResolver;
    impl ResolutionResolver for HumanResolver {
        fn name(&self) -> &'static str {
            "human_router"
        }
        fn class(&self) -> ResolverClass {
            ResolverClass::HumanReview
        }
        fn resolve(
            &self,
            _request: &ResolutionRequest,
            _attempt_index: usize,
        ) -> Result<ResolutionResolverOutput, ResolutionAdapterError> {
            Ok(ResolutionResolverOutput {
                contribution: ResolutionResolverContribution::HumanReviewRequired,
                cost: ResolutionCost::default(),
            })
        }
    }

    struct HumanPlanner;
    impl ResolutionPlanner for HumanPlanner {
        fn plan(
            &self,
            outcome: &HarnessOutcome,
            _policy: &GroundedResolutionPolicy,
        ) -> Vec<ResolutionRequest> {
            if outcome.verdict != Verdict::Unknown {
                return vec![];
            }
            vec![ResolutionRequest {
                id: "human-review".into(),
                reason: ResolutionReason::ExplicitRequest,
                target: ResolutionTarget::HumanReview {
                    claim_id: Some("c1".into()),
                },
                resolver_class: ResolverClass::HumanReview,
                budget: ResolutionRequestBudget::default(),
            }]
        }
    }

    #[test]
    fn human_review_is_an_explicit_terminal_state() {
        let resolver = HumanResolver;
        let resolvers: [&dyn ResolutionResolver; 1] = [&resolver];
        let runtime = GroundedResolutionRuntime {
            pipeline: &StandardGroundingPipeline,
            planner: &HumanPlanner,
            evidence_admission: &RejectAllEvidenceAdmission,
            resolvers: &resolvers,
            trusted_verifiers: &[],
            renderer: &CanonicalFinalAnswerRenderer,
        };
        let policy = GroundedResolutionPolicy {
            budget: ResolutionBudget {
                allowed_resolver_classes: BTreeSet::from([ResolverClass::HumanReview]),
                ..Default::default()
            },
            allow_human_review: true,
            ..Default::default()
        };
        let result = runtime
            .run(missing_support_input(), candidate(), &policy)
            .unwrap();
        assert_eq!(
            result.terminal_status,
            ResolutionTerminalStatus::HumanReviewRequired
        );
    }

    #[test]
    fn missing_allowed_resolver_terminates_unavailable_without_fabricating_support() {
        let runtime = default_grounded_resolution_runtime(&RejectAllEvidenceAdmission, &[], &[]);
        let result = runtime
            .run(
                missing_support_input(),
                candidate(),
                &GroundedResolutionPolicy::default(),
            )
            .unwrap();
        assert_eq!(
            result.terminal_status,
            ResolutionTerminalStatus::Unavailable
        );
        assert_eq!(result.final_verdict, Verdict::Unknown);
        assert!(result.attempts.is_empty());
    }
}
