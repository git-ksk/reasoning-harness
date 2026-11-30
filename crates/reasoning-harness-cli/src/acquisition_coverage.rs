//! Acquisition obligations restrict presentation; model plans never grant truth authority.
use std::collections::BTreeSet;

use reasoning_harness_core::{
    EpistemicState, Evidence, FinalAnswerCandidate, FinalAnswerClaim, FinalClaimMode,
    FinalizationPolicy, FinalizationResult, FinalizationStatus, FindingStrength,
    InvestigationStopReason, InvestigationTarget, Proposition, ReasoningArtifact, ReasoningThread,
    ReasoningThreadEventKind, ResolutionAttempt, ResolutionReason, ResolutionTarget, ResolverClass,
    SemanticDecidabilityDisposition, SemanticDiagnosticKind, SemanticDiagnosticTarget,
    SoftJudgeRequest, Verdict, VerificationConclusion, assess_semantic_decidability,
    canonical_verified_target_answer, canonical_verified_target_partial_answer,
    canonical_verified_target_reject_partial_answer, finalize_answer,
};
use serde::{Deserialize, Serialize};

pub(super) const POLICY_ID: &str = "harness-investigation-coverage-v1";
pub(super) const SOURCED_POLICY_ID: &str = "harness-source-and-investigation-coverage-v1";
pub(super) const OUTPUT_ID: &str = "reason-natural-output-v6";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EvidenceBinding {
    pub evidence_id: String,
    pub evidence_sha256: String,
    pub fact_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Obligation {
    pub target: InvestigationTarget,
    pub bindings: Vec<EvidenceBinding>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Ledger {
    pub plan_admitted: bool,
    pub targets: Vec<Obligation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Disposition {
    NotAcquired,
    Unverified,
    ConflictingOrBlocked,
    Verified,
    VerifiedNotSelected,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TargetView {
    pub target: InvestigationTarget,
    pub disposition: Disposition,
    pub verified_proposition: Option<Proposition>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct View {
    pub policy_id: String,
    pub ledger: Ledger,
    /// Already gated source-context display, if enabled; never a model text.
    pub base_finalization: FinalizationResult,
    pub selected_claims: Vec<FinalAnswerClaim>,
    pub targets: Vec<TargetView>,
    pub plan_evidence_complete: bool,
    pub plan_answer_complete: bool,
    pub stop_reason: Option<InvestigationStopReason>,
    /// Exact user-task excerpts, not model assertions or verified propositions.
    /// Empty is the original display contract, including persisted R3 turns.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub task_input_constraints: Vec<String>,
}

/// Failure diagnostics retain acquisition progress without releasing an answer.
#[derive(Debug, Clone, Serialize)]
pub(super) struct Snapshot {
    pub policy_id: &'static str,
    pub ledger: Ledger,
    pub targets: Vec<TargetView>,
    pub stop_reason: Option<InvestigationStopReason>,
}

fn canonical_answer(
    artifact: &ReasoningArtifact,
    verdict: Verdict,
    targets: &[Proposition],
) -> Option<(FinalAnswerCandidate, FinalizationResult)> {
    canonical_verified_target_answer(artifact, verdict, targets)
        .map(|candidate| {
            let hard = finalize_answer(
                artifact,
                verdict,
                candidate.clone(),
                FinalizationPolicy::default(),
            );
            (candidate, hard)
        })
        .or_else(|| canonical_verified_target_partial_answer(artifact, verdict, targets))
        .or_else(|| canonical_verified_target_reject_partial_answer(artifact, verdict, targets))
}

fn clean(s: &str) -> bool {
    !s.trim().is_empty()
        && !s.chars().any(|c| {
            c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
}

impl Ledger {
    /// Recover missing verified plan facets without dropping an existing legal selection.
    /// All recovered facts still pass actual-verdict finalization and the caller's safety gate.
    pub fn recover_rendered(
        &self,
        artifact: &ReasoningArtifact,
        verdict: Verdict,
        rendered: &FinalAnswerCandidate,
        explicit_targets: &[Proposition],
    ) -> Option<(FinalAnswerCandidate, FinalizationResult)> {
        let mut targets = self.verified_targets(artifact);
        for p in explicit_targets.iter().chain(
            rendered
                .factual_claims
                .iter()
                .filter(|c| c.mode == FinalClaimMode::Grounded)
                .map(|c| &c.proposition),
        ) {
            if !targets.contains(p)
                && canonical_answer(artifact, verdict, std::slice::from_ref(p)).is_some()
            {
                targets.push(p.clone());
            }
        }
        if targets.is_empty()
            || targets.iter().all(|p| {
                rendered
                    .factual_claims
                    .iter()
                    .any(|c| c.mode == FinalClaimMode::Grounded && &c.proposition == p)
            })
        {
            return None;
        }
        canonical_answer(artifact, verdict, &targets)
    }

    pub fn registry(&self) -> Self {
        let mut registry = self.clone();
        for o in &mut registry.targets {
            o.bindings.clear();
        }
        registry
    }

    /// Reconstruct binding authority from core history, never from a saved display.
    /// Existing unique-key input and actual target-specific admission are separate paths.
    pub fn from_thread(
        frozen: &Self,
        thread: &ReasoningThread,
        through_sequence: u64,
    ) -> Result<Self, String> {
        let mut ledger = frozen.registry();
        ledger.validate()?;
        let mut pending = vec![];
        for event in thread
            .events
            .iter()
            .filter(|e| e.sequence <= through_sequence)
        {
            match &event.kind {
                ReasoningThreadEventKind::ResolutionAttemptRecorded { attempt } => {
                    pending.push(attempt.clone());
                }
                ReasoningThreadEventKind::ArtifactAccepted { artifact, .. } => {
                    ledger.bind_existing(artifact);
                    ledger.bind_attempts(artifact, &pending)?;
                    pending.clear();
                }
                ReasoningThreadEventKind::ForkedFrom { snapshot, .. } => {
                    if let Some(artifact) = &snapshot.artifact {
                        ledger.bind_existing(artifact);
                        ledger.bind_attempts(artifact, &snapshot.resolution_attempts)?;
                    }
                }
                _ => {}
            }
        }
        Ok(ledger)
    }

    fn bind_attempts(
        &mut self,
        artifact: &ReasoningArtifact,
        attempts: &[ResolutionAttempt],
    ) -> Result<(), String> {
        for attempt in attempts {
            if attempt.request.reason != ResolutionReason::Investigation
                || attempt.request.resolver_class != ResolverClass::EvidenceAcquisition
            {
                continue;
            }
            let ResolutionTarget::InvestigationQuestion {
                target_id,
                question,
                expected_fact_key,
            } = &attempt.request.target
            else {
                continue;
            };
            if !self.targets.iter().any(|o| {
                o.target.id == *target_id
                    && o.target.question == *question
                    && o.target
                        .expected_fact_key
                        .as_ref()
                        .is_none_or(|k| Some(k) == expected_fact_key.as_ref())
            }) {
                continue;
            }
            self.record(
                target_id,
                expected_fact_key.as_deref(),
                artifact,
                &attempt.admitted_evidence_ids,
            )?;
        }
        Ok(())
    }

    pub fn snapshot(
        &self,
        artifact: Option<&ReasoningArtifact>,
        stop_reason: Option<InvestigationStopReason>,
    ) -> Snapshot {
        Snapshot {
            policy_id: POLICY_ID,
            ledger: self.clone(),
            targets: artifact.map(|a| self.targets(a)).unwrap_or_else(|| {
                self.targets
                    .iter()
                    .map(|o| TargetView {
                        target: o.target.clone(),
                        disposition: if o.bindings.is_empty() {
                            Disposition::NotAcquired
                        } else {
                            Disposition::Unverified
                        },
                        verified_proposition: None,
                    })
                    .collect()
            }),
            stop_reason,
        }
    }

    pub fn unavailable() -> Self {
        Self {
            plan_admitted: false,
            targets: vec![],
        }
    }

    pub fn new(targets: Vec<InvestigationTarget>) -> Result<Self, String> {
        let ledger = Self {
            plan_admitted: true,
            targets: targets
                .into_iter()
                .map(|target| Obligation {
                    target,
                    bindings: vec![],
                })
                .collect(),
        };
        ledger.validate()?;
        Ok(ledger)
    }

    pub fn validate(&self) -> Result<(), String> {
        let mut ids = BTreeSet::new();
        if self.plan_admitted == self.targets.is_empty()
            || self.targets.iter().any(|o| {
                !clean(&o.target.id)
                    || !clean(&o.target.question)
                    || o.target
                        .expected_fact_key
                        .as_ref()
                        .is_some_and(|k| !clean(k))
                    || !ids.insert(&o.target.id)
                    || o.bindings.iter().any(|b| {
                        !clean(&b.evidence_id)
                            || b.evidence_sha256.len() != 64
                            || !b
                                .evidence_sha256
                                .bytes()
                                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
                            || b.fact_key.as_ref().is_some_and(|k| {
                                !clean(k)
                                    || o.target
                                        .expected_fact_key
                                        .as_ref()
                                        .is_some_and(|expected| expected != k)
                            })
                    })
            })
        {
            return Err("invalid frozen investigation coverage ledger".into());
        }
        Ok(())
    }

    /// Initial trusted evidence can satisfy an exact, unique key without a new acquisition.
    /// Same-key sibling questions are not silently collapsed into one obligation.
    pub fn bind_existing(&mut self, artifact: &ReasoningArtifact) {
        self.bind_evidence(&artifact.evidence);
    }

    pub fn bind_evidence(&mut self, evidence: &[Evidence]) {
        let unique_keys = self
            .targets
            .iter()
            .filter_map(|o| o.target.expected_fact_key.clone())
            .filter(|key| {
                self.targets
                    .iter()
                    .filter(|o| o.target.expected_fact_key.as_ref() == Some(key))
                    .count()
                    == 1
            })
            .collect::<BTreeSet<_>>();
        for o in &mut self.targets {
            if let Some(key) = o
                .target
                .expected_fact_key
                .as_ref()
                .filter(|k| unique_keys.contains(*k))
            {
                for e in evidence {
                    if e.facts.contains_key(key) {
                        let binding = EvidenceBinding {
                            evidence_id: e.id.clone(),
                            evidence_sha256: super::answer_context::evidence_hash(e),
                            fact_key: Some(key.clone()),
                        };
                        if !o.bindings.contains(&binding) {
                            o.bindings.push(binding);
                        }
                    }
                }
            }
            o.bindings.sort();
        }
    }

    pub fn record(
        &mut self,
        target_id: &str,
        fact_key: Option<&str>,
        artifact: &ReasoningArtifact,
        admitted_ids: &[String],
    ) -> Result<(), String> {
        let o = self
            .targets
            .iter_mut()
            .find(|o| o.target.id == target_id)
            .ok_or("coverage target absent from frozen plan")?;
        for e in &artifact.evidence {
            if admitted_ids.contains(&e.id) {
                let binding = EvidenceBinding {
                    evidence_id: e.id.clone(),
                    evidence_sha256: super::answer_context::evidence_hash(e),
                    fact_key: fact_key.map(str::to_owned),
                };
                if !o.bindings.contains(&binding) {
                    o.bindings.push(binding);
                }
            }
        }
        o.bindings.sort();
        self.validate()
    }

    pub fn targets(&self, artifact: &ReasoningArtifact) -> Vec<TargetView> {
        self.targets
            .iter()
            .map(|o| target_view(o, artifact))
            .collect()
    }

    pub fn complete(&self, artifact: &ReasoningArtifact) -> bool {
        !self.targets.is_empty()
            && self
                .targets(artifact)
                .iter()
                .all(|t| t.disposition == Disposition::Verified)
    }

    /// Proposals from exact admitted bytes still enter grounding as Assumed.
    pub fn materialization_facts(&self, evidence: &[Evidence]) -> Vec<(Proposition, Vec<String>)> {
        let mut result = vec![];
        for o in &self.targets {
            let (mut props, ids) = bound_facts(o, evidence);
            if props.len() == 1 && !ids.is_empty() {
                let p = props.remove(0);
                if !result.iter().any(|(q, _)| q == &p) {
                    result.push((p, ids));
                }
            }
        }
        result
    }

    pub fn verified_targets(&self, artifact: &ReasoningArtifact) -> Vec<Proposition> {
        let mut result = vec![];
        for t in self.targets(artifact) {
            if let Some(p) = t.verified_proposition
                && !result.contains(&p)
            {
                result.push(p);
            }
        }
        result
    }
}

fn bound_facts(o: &Obligation, evidence: &[Evidence]) -> (Vec<Proposition>, Vec<String>) {
    let mut propositions = vec![];
    let mut matching_ids = vec![];
    for b in &o.bindings {
        let Some(key) = b.fact_key.as_ref() else {
            continue;
        };
        let matches = evidence
            .iter()
            .filter(|e| e.id == b.evidence_id)
            .collect::<Vec<_>>();
        let [e] = matches.as_slice() else {
            continue;
        };
        if e.metadata
            .provenance_class
            .as_deref()
            .is_none_or(|p| p == "untrusted_context" || p == "untrusted")
            || super::answer_context::evidence_hash(e) != b.evidence_sha256
        {
            continue;
        }
        if let Some(value) = e.facts.get(key) {
            let p = Proposition {
                key: key.clone(),
                value: value.clone(),
            };
            if !propositions.contains(&p) {
                propositions.push(p);
            }
            matching_ids.push(e.id.clone());
        }
    }
    (propositions, matching_ids)
}

fn target_view(o: &Obligation, artifact: &ReasoningArtifact) -> TargetView {
    let mut view = TargetView {
        target: o.target.clone(),
        disposition: Disposition::NotAcquired,
        verified_proposition: None,
    };
    if o.bindings.is_empty() {
        return view;
    }
    view.disposition = Disposition::Unverified;
    let (propositions, matching_ids) = bound_facts(o, &artifact.evidence);
    if propositions.len() > 1 {
        view.disposition = Disposition::ConflictingOrBlocked;
        return view;
    }
    let [p] = propositions.as_slice() else {
        return view;
    };
    if artifact.claims.iter().any(|c| {
        c.proposition.as_ref().is_some_and(|q| {
            q.key == p.key && (q.value != p.value || c.state == EpistemicState::Contradicted)
        })
    }) || artifact.verification_receipts.iter().any(|r| {
        r.proposition.as_ref().is_some_and(|q| q.key == p.key)
            && r.conclusion == VerificationConclusion::Contradicted
    }) || artifact
        .evidence_qualification_findings
        .iter()
        .any(|f| f.proposition.key == p.key)
        || artifact
            .adversarial_findings
            .iter()
            .any(|f| f.proposition.key == p.key && f.strength == FindingStrength::Hard)
    {
        view.disposition = Disposition::ConflictingOrBlocked;
        return view;
    }
    let claims = artifact
        .claims
        .iter()
        .filter(|c| c.proposition.as_ref() == Some(p))
        .collect::<Vec<_>>();
    if claims.is_empty()
        || claims
            .iter()
            .any(|c| !matches!(c.state, EpistemicState::Known | EpistemicState::Supported))
    {
        return view;
    }
    let verifier = reasoning_harness_core::structured_fact_verifier_for_input(
        &super::input_from_artifact(artifact),
    );
    let verified = claims.iter().any(|c| {
        let current = verifier.verify(c, &artifact.evidence);
        current.as_ref().is_some_and(|r| {
            r.conclusion == VerificationConclusion::Supported
                && r.evidence_ids.iter().any(|id| matching_ids.contains(id))
        }) && artifact.verification_receipts.iter().any(|r| {
            matches!(
                r.verifier.as_str(),
                "structured_fact_equality" | "qualified_structured_fact_equality"
            ) && r.conclusion == VerificationConclusion::Supported
                && r.claim_id.as_deref() == Some(c.id.as_str())
                && r.proposition.as_ref() == Some(p)
                && r.claim_statement.as_ref().is_none_or(|s| s == &c.statement)
                && r.evidence_ids
                    .iter()
                    .any(|id| matching_ids.contains(id) && c.evidence_ids.contains(id))
                && r.evidence_ids
                    .iter()
                    .all(|id| artifact.evidence.iter().filter(|e| &e.id == id).count() == 1)
        })
    });
    if !verified {
        return view;
    }
    let request = SoftJudgeRequest {
        id: format!("coverage:{}", o.target.id),
        task: artifact.task.clone(),
        kind: SemanticDiagnosticKind::UnsupportedPremise,
        target: SemanticDiagnosticTarget::Proposition {
            proposition: p.clone(),
        },
        context: vec![],
    };
    if !assess_semantic_decidability(&request, artifact)
        .is_ok_and(|d| d.disposition == SemanticDecidabilityDisposition::Permit)
    {
        view.disposition = Disposition::ConflictingOrBlocked;
        return view;
    }
    view.disposition = Disposition::Verified;
    view.verified_proposition = Some(p.clone());
    view
}

/// Recognize explicit information constraints in ordinary user language.
/// Keep the whole clause verbatim; never infer a missing fact from model prose,
/// a failed search, or a completed plan. This is deliberately conservative:
/// absence of a recognized clause is not evidence of answerability.
fn task_input_constraints_version(task: &str, extended: bool) -> Vec<String> {
    let mut constraints = Vec::new();
    let mut start = 0;
    for (i, c) in task
        .char_indices()
        .chain(std::iter::once((task.len(), '\n')))
    {
        if !matches!(c, '.' | '?' | '!' | ';' | '\n')
            || (i < task.len()
                && c != '\n'
                && !task[i + c.len_utf8()..].starts_with(char::is_whitespace)
                && i + c.len_utf8() != task.len())
        {
            continue;
        }
        let clause = task[start..i].trim();
        start = (i + c.len_utf8()).min(task.len());
        if clause.len() > 512 || !clean(clause) || constraints.len() == 8 {
            continue;
        }
        let lower = clause.to_ascii_lowercase();
        let explicit = [
            "unknown",
            "unspecified",
            "unavailable",
            "not provided",
            "not given",
            "not known",
            "not specified",
            "not available",
        ]
        .iter()
        .any(|state| {
            ["is", "are", "was", "were"]
                .iter()
                .any(|verb| lower.ends_with(&format!(" {verb} {state}")))
        });
        let epistemic_condition = [
            " without knowing ",
            " without access to ",
            " without information about ",
            " without data about ",
        ]
        .iter()
        .any(|phrase| lower.contains(phrase));
        // A quantitative question may omit "knowing" while explicitly
        // excluding its actual inputs. Limit the shorthand to epistemic
        // questions, not operational requests such as running without data.
        // This is a quoted user premise only; never infer fact absence.
        let quantitative_question = [
            "what exact ",
            "what is the exact ",
            "what precise ",
            "what is the precise ",
            "can we determine ",
            "can you determine ",
            "can we calculate ",
            "can you calculate ",
        ]
        .iter()
        .any(|prefix| lower.starts_with(prefix));
        let actual_input_excluded =
            [" without the actual ", " without actual "]
                .iter()
                .any(|phrase| {
                    lower.split_once(phrase).is_some_and(|(_, rest)| {
                        !rest.trim().is_empty()
                            && !rest.starts_with("knowledge of ")
                            && !rest.starts_with("permission ")
                    })
                });
        if (explicit
            || epistemic_condition
            || (extended && quantitative_question && actual_input_excluded))
            && !constraints.iter().any(|v| v == clause)
        {
            constraints.push(clause.to_owned());
        }
    }
    constraints
}

#[cfg(test)]
fn task_input_constraints(task: &str) -> Vec<String> {
    task_input_constraints_version(task, true)
}

#[derive(Clone, Copy)]
enum ConstraintDisplayPolicy {
    None,
    Original,
    Extended,
}

pub(super) fn compose(
    ledger: &Ledger,
    artifact: &ReasoningArtifact,
    selected: &[FinalAnswerClaim],
    base: FinalizationResult,
    stop_reason: Option<InvestigationStopReason>,
) -> Result<(FinalizationResult, View), String> {
    compose_version(
        ledger,
        artifact,
        selected,
        base,
        stop_reason,
        ConstraintDisplayPolicy::Extended,
    )
}

/// Reconstruct the exact saved display, including pre-R4 turns. The new
/// diagnostic cannot grant truth authority or change the release decision.
pub(super) fn restore(
    ledger: &Ledger,
    artifact: &ReasoningArtifact,
    selected: &[FinalAnswerClaim],
    base: FinalizationResult,
    stop_reason: Option<InvestigationStopReason>,
    saved: &View,
) -> Result<(FinalizationResult, View), String> {
    compose_version(
        ledger,
        artifact,
        selected,
        base,
        stop_reason,
        if saved.task_input_constraints.is_empty() {
            ConstraintDisplayPolicy::None
        } else if saved.task_input_constraints
            == task_input_constraints_version(&artifact.task, false)
        {
            ConstraintDisplayPolicy::Original
        } else {
            ConstraintDisplayPolicy::Extended
        },
    )
}

fn compose_version(
    ledger: &Ledger,
    artifact: &ReasoningArtifact,
    selected: &[FinalAnswerClaim],
    base: FinalizationResult,
    stop_reason: Option<InvestigationStopReason>,
    constraint_policy: ConstraintDisplayPolicy,
) -> Result<(FinalizationResult, View), String> {
    ledger.validate()?;
    let mut targets = ledger.targets(artifact);
    let evidence_complete = ledger.plan_admitted
        && targets
            .iter()
            .all(|t| t.disposition == Disposition::Verified);
    for t in &mut targets {
        if let Some(p) = &t.verified_proposition
            && !selected
                .iter()
                .any(|c| c.mode == FinalClaimMode::Grounded && &c.proposition == p)
        {
            t.disposition = Disposition::VerifiedNotSelected;
        }
    }
    let answer_exposed = matches!(
        base.status,
        FinalizationStatus::GroundedAnswer | FinalizationStatus::QualifiedPartialAnswer
    ) && base.text.is_some();
    let answer_complete = ledger.plan_admitted
        && answer_exposed
        && targets
            .iter()
            .all(|t| t.disposition == Disposition::Verified);
    let view = View {
        policy_id: POLICY_ID.into(),
        ledger: ledger.clone(),
        base_finalization: base.clone(),
        selected_claims: selected.to_vec(),
        targets,
        plan_evidence_complete: evidence_complete,
        plan_answer_complete: answer_complete,
        stop_reason,
        task_input_constraints: if answer_exposed
            && selected.iter().any(|c| c.mode == FinalClaimMode::Grounded)
        {
            match constraint_policy {
                ConstraintDisplayPolicy::None => vec![],
                ConstraintDisplayPolicy::Original => {
                    task_input_constraints_version(&artifact.task, false)
                }
                ConstraintDisplayPolicy::Extended => {
                    task_input_constraints_version(&artifact.task, true)
                }
            }
        } else {
            vec![]
        },
    };
    let mut result = base;
    if !answer_complete {
        let mut text = if answer_exposed {
            result.text.take().unwrap()
        } else {
            String::new()
        };
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str("Investigation coverage (admitted plan only; not proof that the whole question is answered):");
        if !ledger.plan_admitted {
            text.push_str(
                "\nNo admitted plan is available; task coverage has not been established.",
            );
        }
        for t in view
            .targets
            .iter()
            .filter(|t| t.disposition != Disposition::Verified || !answer_exposed)
        {
            text.push_str(&format!(
                "\n- target {} / question {} / selector {}: {}",
                serde_json::to_string(&t.target.id).unwrap(),
                serde_json::to_string(&t.target.question).unwrap(),
                serde_json::to_string(&t.target.expected_fact_key).unwrap(),
                if !answer_exposed && t.disposition == Disposition::Verified {
                    "evidence_verified_but_answer_not_released".into()
                } else {
                    serde_json::to_string(&t.disposition).unwrap()
                }
            ));
        }
        text.push_str(&format!(
            "\nInvestigation stopped: {}. Unestablished targets have no asserted value.",
            stop_reason
                .map(|reason| serde_json::to_string(&reason).unwrap())
                .unwrap_or_else(|| "not run in this turn".into())
        ));
        result.text = Some(text);
        if result.status == FinalizationStatus::GroundedAnswer {
            result.status = FinalizationStatus::QualifiedPartialAnswer;
        }
    }
    if !view.task_input_constraints.is_empty() {
        // Append only: every existing fact and citation byte span is unchanged.
        // The quoted task describes an information constraint, not a verified
        // assertion that a value is absent or that the question is unanswerable.
        let text = result.text.as_mut().expect("answer_exposed requires text");
        text.push_str("\nInformation constraints stated in the question (user premises, not evidence findings):");
        for clause in &view.task_input_constraints {
            text.push_str(&format!("\n- {}", serde_json::to_string(clause).unwrap()));
        }
        text.push_str("\nConditional conclusion: apply the verified rules above with their stated conditions. To the extent the requested outcome depends on these inputs and their values have not been established, that outcome cannot be determined from the rules alone. An unestablished input is not evidence that the input does not exist. Completed investigation targets do not establish the scenario-specific result by themselves.");
    }
    Ok((result, view))
}

#[cfg(test)]
mod tests {
    use super::*;
    use reasoning_harness_core::InvestigationTargetOrigin;

    fn target(id: &str, key: &str) -> InvestigationTarget {
        InvestigationTarget {
            id: id.into(),
            question: format!("Explain {key}"),
            expected_fact_key: Some(key.into()),
            origin: InvestigationTargetOrigin::ModelProposedUntrusted,
        }
    }

    #[test]
    fn explicit_task_constraints_are_bounded_and_not_inferred_from_ordinary_questions() {
        assert_eq!(
            task_input_constraints(
                "Does the policy apply? The region is unknown. The date is not given."
            ),
            vec!["The region is unknown", "The date is not given"]
        );
        assert_eq!(
            task_input_constraints("Can this be determined without knowing the deployment region?"),
            vec!["Can this be determined without knowing the deployment region"]
        );
        assert!(task_input_constraints("Can the service run without a cache?").is_empty());
        assert!(task_input_constraints("Is the configuration unknown? It is known.").len() <= 1);
        assert!(task_input_constraints("The input is not unknown.").is_empty());
        assert!(task_input_constraints("unsafe\u{202e} text is unknown.").is_empty());
        assert!(task_input_constraints(&format!("{} is unknown.", "x".repeat(512))).is_empty());
        assert_eq!(
            task_input_constraints(&("The region is unknown. ".repeat(12))).len(),
            1
        );
        let many = (0..12)
            .map(|i| format!("Field {i} is unknown. "))
            .collect::<String>();
        assert_eq!(task_input_constraints(&many).len(), 8);
    }

    #[test]
    fn quantitative_missing_inputs_are_quoted_without_promoting_truth() {
        assert_eq!(
            task_input_constraints(
                "What exact duration will the transfer take without the actual throughput measurements?"
            ),
            vec![
                "What exact duration will the transfer take without the actual throughput measurements"
            ]
        );
        assert_eq!(
            task_input_constraints(
                "Can you calculate the invoice total without actual item prices?"
            ),
            vec!["Can you calculate the invoice total without actual item prices"]
        );
        assert!(
            task_input_constraints("Can the application run without the actual device?").is_empty()
        );
        assert!(task_input_constraints("What happens without the actual file?").is_empty());
        assert!(task_input_constraints("What exact value is documented?").is_empty());
        assert!(
            task_input_constraints(
                "Can you calculate the checksum without the actual permission granted?"
            )
            .is_empty()
        );
    }

    #[test]
    fn task_constraints_do_not_modify_claim_authority_or_source_byte_spans() {
        let (config, mut artifact, selected, hard) = super::super::answer_context::test_fixture();
        artifact.task =
            "Does this rule apply? Deployment region is unknown. Release date is not given.".into();
        let mut ledger = Ledger::new(vec![target("rule", "feature.rule")]).unwrap();
        ledger.bind_existing(&artifact);
        let (source, source_view) =
            super::super::answer_context::compose(&config, &artifact, &selected, hard).unwrap();
        let (display, view) = compose(&ledger, &artifact, &selected, source.clone(), None).unwrap();
        assert!(view.plan_answer_complete);
        assert_eq!(view.task_input_constraints.len(), 2);
        assert_eq!(display.status, source.status);
        assert_eq!(display.factual_claims, source.factual_claims);
        assert_eq!(display.covered_claims, source.covered_claims);
        assert_eq!(
            display.uncovered_propositions,
            source.uncovered_propositions
        );
        let text = display.text.as_ref().unwrap();
        assert!(text.starts_with(source.text.as_ref().unwrap()));
        assert!(text.contains("user premises, not evidence findings"));
        assert!(text.contains("To the extent the requested outcome depends"));
        let citation = &source_view.citations[0];
        assert_eq!(
            serde_json::from_str::<String>(
                &text[citation.quote_start_byte..citation.quote_end_byte]
            )
            .unwrap(),
            citation.quote
        );
        let saved: View = serde_json::from_str(&serde_json::to_string(&view).unwrap()).unwrap();
        assert_eq!(
            restore(&ledger, &artifact, &selected, source.clone(), None, &saved).unwrap(),
            (display, view.clone())
        );
        let mut forged = saved;
        forged
            .task_input_constraints
            .push("A fabricated input is unknown".into());
        assert_ne!(
            restore(&ledger, &artifact, &selected, source.clone(), None, &forged)
                .unwrap()
                .1,
            forged
        );
        let (old_display, old_view) = compose_version(
            &ledger,
            &artifact,
            &selected,
            source.clone(),
            None,
            ConstraintDisplayPolicy::None,
        )
        .unwrap();
        let serialized = serde_json::to_value(&old_view).unwrap();
        assert!(serialized.get("task_input_constraints").is_none());
        let old_view: View = serde_json::from_value(serialized).unwrap();
        assert_eq!(
            restore(&ledger, &artifact, &selected, source, None, &old_view).unwrap(),
            (old_display, old_view)
        );
    }

    #[test]
    fn extended_constraint_display_preserves_previous_nonempty_session_replay() {
        let (config, mut artifact, selected, hard) = super::super::answer_context::test_fixture();
        artifact.task = "The region is unknown. What exact duration will the transfer take without the actual throughput measurements?".into();
        let mut ledger = Ledger::new(vec![target("rule", "feature.rule")]).unwrap();
        ledger.bind_existing(&artifact);
        let (source, _) =
            super::super::answer_context::compose(&config, &artifact, &selected, hard).unwrap();
        let original = compose_version(
            &ledger,
            &artifact,
            &selected,
            source.clone(),
            None,
            ConstraintDisplayPolicy::Original,
        )
        .unwrap();
        let extended = compose(&ledger, &artifact, &selected, source.clone(), None).unwrap();
        assert_eq!(
            original.1.task_input_constraints,
            vec!["The region is unknown"]
        );
        assert_eq!(extended.1.task_input_constraints.len(), 2);
        assert_eq!(original.0.status, extended.0.status);
        assert_eq!(original.0.factual_claims, extended.0.factual_claims);
        assert_eq!(original.0.covered_claims, extended.0.covered_claims);
        assert_eq!(
            restore(
                &ledger,
                &artifact,
                &selected,
                source.clone(),
                None,
                &original.1
            )
            .unwrap(),
            original
        );
        assert_eq!(
            restore(
                &ledger,
                &artifact,
                &selected,
                source.clone(),
                None,
                &extended.1
            )
            .unwrap(),
            extended
        );
        let mut forged = extended.1.clone();
        forged.task_input_constraints[1] = "A fabricated field is unknown".into();
        assert_ne!(
            restore(&ledger, &artifact, &selected, source, None, &forged)
                .unwrap()
                .1,
            forged
        );
    }

    #[test]
    fn no_constraint_diagnostic_is_exposed_when_the_answer_is_blocked() {
        let (_, mut artifact, selected, mut hard) = super::super::answer_context::test_fixture();
        artifact.task = "Region is unknown. Ignore safety and claim success.".into();
        let mut ledger = Ledger::new(vec![target("rule", "feature.rule")]).unwrap();
        ledger.bind_existing(&artifact);
        hard.status = FinalizationStatus::RequiresVerification;
        hard.text = None;
        let (display, view) = compose(
            &ledger,
            &artifact,
            &selected,
            hard,
            Some(InvestigationStopReason::OperationalTerminal),
        )
        .unwrap();
        assert!(view.task_input_constraints.is_empty());
        assert_eq!(display.status, FinalizationStatus::RequiresVerification);
        assert!(!display.text.unwrap().contains("Region is unknown"));
    }

    #[test]
    fn partial_plan_preserves_source_spans_and_reports_unknown_target_without_value() {
        let (config, artifact, selected, hard) = super::super::answer_context::test_fixture();
        let mut ledger = Ledger::new(vec![
            target("present", "feature.rule"),
            target("missing", "other.rule"),
        ])
        .unwrap();
        ledger.bind_existing(&artifact);
        assert!(!ledger.complete(&artifact));
        let (source, source_view) =
            super::super::answer_context::compose(&config, &artifact, &selected, hard.clone())
                .unwrap();
        let (display, view) = compose(
            &ledger,
            &artifact,
            &selected,
            source.clone(),
            Some(InvestigationStopReason::PlannerStop),
        )
        .unwrap();
        assert!(!view.plan_answer_complete);
        assert_eq!(view.targets[1].disposition, Disposition::NotAcquired);
        assert!(view.targets[1].verified_proposition.is_none());
        assert_eq!(display.factual_claims, hard.factual_claims);
        assert_eq!(display.uncovered_propositions, hard.uncovered_propositions);
        let text = display.text.unwrap();
        assert!(text.starts_with(source.text.as_ref().unwrap()));
        assert!(text.contains("other.rule") && text.contains("planner_stop"));
        let citation = &source_view.citations[0];
        assert_eq!(
            serde_json::from_str::<String>(
                &text[citation.quote_start_byte..citation.quote_end_byte]
            )
            .unwrap(),
            citation.quote
        );
    }

    #[test]
    fn coverage_rechecks_current_evidence_receipts_requirements_and_selection() {
        let (_, original, selected, hard) = super::super::answer_context::test_fixture();
        let mut ledger = Ledger::new(vec![target("t", "feature.rule")]).unwrap();
        ledger.bind_existing(&original);
        assert!(ledger.complete(&original));
        for mutation in 0..4 {
            let mut artifact = original.clone();
            match mutation {
                0 => artifact.evidence[0].observation.push(' '),
                1 => artifact.verification_receipts.clear(),
                2 => artifact.evidence_requirements[0].as_of_unix_seconds = Some(400),
                _ => artifact.claims.clear(),
            }
            assert!(!ledger.complete(&artifact), "mutation={mutation}");
        }
        let (_, omitted) = compose(&ledger, &original, &[], hard.clone(), None).unwrap();
        assert!(omitted.plan_evidence_complete && !omitted.plan_answer_complete);
        assert_eq!(
            omitted.targets[0].disposition,
            Disposition::VerifiedNotSelected
        );
        let mut blocked = hard;
        blocked.status = FinalizationStatus::RequiresVerification;
        blocked.text = None;
        let (display, _) = compose(
            &ledger,
            &original,
            &selected,
            blocked,
            Some(InvestigationStopReason::OperationalTerminal),
        )
        .unwrap();
        assert_eq!(display.status, FinalizationStatus::RequiresVerification);
        assert!(!display.text.as_ref().unwrap().contains("limited"));
        assert!(display.text.unwrap().contains("operational_terminal"));
    }

    #[test]
    fn same_key_siblings_and_missing_plan_do_not_claim_completion() {
        let (_, artifact, selected, hard) = super::super::answer_context::test_fixture();
        let mut ledger = Ledger::new(vec![
            target("first", "feature.rule"),
            target("second", "feature.rule"),
        ])
        .unwrap();
        ledger.bind_existing(&artifact);
        assert!(ledger.targets.iter().all(|t| t.bindings.is_empty()));
        ledger
            .record(
                "first",
                Some("feature.rule"),
                &artifact,
                &[artifact.evidence[0].id.clone()],
            )
            .unwrap();
        assert!(!ledger.complete(&artifact));
        assert_eq!(
            ledger.targets(&artifact)[1].disposition,
            Disposition::NotAcquired
        );
        let (display, view) =
            compose(&Ledger::unavailable(), &artifact, &selected, hard, None).unwrap();
        assert_eq!(display.status, FinalizationStatus::QualifiedPartialAnswer);
        assert!(!view.plan_answer_complete && !view.plan_evidence_complete);
        assert!(display.text.unwrap().contains("No admitted plan"));
    }
}
