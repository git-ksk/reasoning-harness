# Engine 0.8.0 — validation responsibility inventory (initial review)

Owner-approved review of existing validation responsibilities, following the
source-trust checkpoint at `67e993534edb31e4de8f16bff4e9c88709ef92e3`.
This is an initial source-level inventory, not completed independent audit,
implementation approval, or release acceptance. Retain all frozen APIs,
observations and gold. No further phrase-pattern expansion or rejected
scoped transport. Avoid unrelated feature expansion.

## Boundary

Use model advice for natural-language semantics and deterministic checks for
mechanically established invariants. A model may not certify its own hard
verification, source authority, or trusted metadata. A document-attributed
answer is not an independently verified real-world assertion. Official
status must be grounded in host/admission policy. The most recent retrieval
is not proof that a document is the latest applicable version; compare
trusted effective-time/version metadata against the question when available.
Missing metadata is unknown, not proof of staleness or unlimited scope.
Respect explicit hard-verification and authority requirements.

## Inventory and disposition

| Area / current interface | Actual responsibility | Initial disposition |
| --- | --- | --- |
| `resolution.rs`: EvidenceAdmissionPolicy / AcquiredEvidenceMetadata | Resolver metadata untrusted until admitted by host; reject-all default; source and policy identity | Retain. Verify actual caller policies establish provenance rather than inferring official status from text or URL alone. |
| `types.rs`, `evidence_qualification.rs`: EvidenceMetadata, EvidenceRequirement, qualification_reasons, scope_reasons | Trusted authority ranks, effective validity interval and finite scope coverage | Retain. These checks only operate when configured with the relevant requirement/metadata. Do not confuse retrieval time with validity or claim automatic latest-version discovery. |
| `verification.rs`: StructuredFactVerifier, QualifiedStructuredFactVerifier; `adversarial.rs`: StructuredFactConflictDetector | Exact key/value evidence comparison, trusted receipts and structured counterexamples | Retain hard verification and conflict floors. Audit compatibility routing separately; never replace a receipt with model agreement. |
| `source_scope.rs`, `source_attribution.rs`: source_attribution_binding_excerpt, validate_source_attribution_state | Source/evidence identity, byte spans, original observation, citation/state validity | Retain. Byte integrity does not prove semantic completeness. |
| `evidence_relevance.rs`: binding-v5 / qualification-v8 | Two independent advisory classifications of identity, coarse relation and explicit local ambiguity | Retain independent advice; assess limits first. Coarse agreement alone cannot establish exact operation, temporal or regional conditions. |
| `evidence_relevance.rs`: derive_effective_evidence_local_qualification_v17 / materialize_evidence_relevance_v30 and launch/operation submodules | Mixed deterministic guards and natural-language meaning recognition, including positive proof requirements | P1 review. Trace inherited v16/v29 floors as well as v17/v30. Separate objective guards from linguistic proxies; no blanket removal. #665 known false admissions and #666 false abstention both required controls. |
| `source_attribution.rs`: materialize_source_attributed_claim / deterministic_transform_guard | Exact binding of independent transform assessment; numeric-token checks and lexical current/causal/universal strengthening detection | Retain identity, spans, assessment binding and explicit policy constraints. P2 review lexical proxies versus actual independently assessed semantic change; numeric tokens alone are not numerical equivalence. Do not waive proven counterexamples. |
| `source_attribution.rs`: refresh_conflict_states; `source_reconciliation.rs` | Different trimmed statements on same target treated conservatively as conflict; optional trusted host compatibility review | P2 review only. Different prose is not necessarily contradiction; neither automatic equivalence nor removal of conflict reporting is justified. Existing trusted-review authority preserved. |
| `semantic_judge.rs`, `semantic_runtime.rs`, `semantic_decidability.rs`, `semantic_sufficiency.rs`, `answer_safety.rs` | Independent model diagnostics, composition with deterministic preconditions and bounded escalation; exact trusted support can short-circuit selected gate | Retain safety floor. P3 inspect actual active call paths and duplicated purpose using measured usage, not file names. No mandatory new model stage. |
| `validate.rs`, `reasoning_policy.rs`, `finalization.rs`, `resolution.rs`, CLI acquisition/usage/security | Artifact integrity, policy constraints, final exposure, bounded execution, admission and budgets | Retain. Detailed call-path and policy audit pending; no change to #531/#620/#637 gates. |

## Execution and evidence gates

1. Prioritize the active source-local path in #634/#665/#666. Map each
   guard to its inputs, output authority, proven counterexample, and
   downstream equivalent check if any. Distinguish active from historical
   APIs/test code. The 21,975-line evidence_relevance.rs at the review
   checkpoint includes historical implementations and tests; line count
   is not a removal target.
2. Use frozen #665/#666 observations and 31 existing scored rows. Establish
   prospective positives and adversarial negatives before modifying a guard.
   Include trusted/untrusted provenance, effective time versus retrieval,
   version/condition mismatch, explicit contradiction, missing scope,
   citation tampering, independent-advice disagreement and hard verification.
   A false abstention improvement must not reopen known false admissions.
3. Retain exact source attribution and independent model assessments. Where
   an existing interface cannot represent sufficient meaning safely, keep
   the result unresolved and document the limitation rather than weakening
   gates or reviving the failed protocol. Review bounded alternatives only
   within approved scope.
4. Audit transformation and prose conflict handling next; broader runtime
   duplication only after evidenced benefit (#635). No speculative deletion
   of stable or historical contracts. Measure actual quality, token usage
   and latency on matched product-path cases, then full CI and independent
   acceptance. Scope expansion beyond demonstrated residuals requires a
   separate decision.

No product code changes, provider calls, new issue closure or claims of
improved accuracy from this inventory. The last full-document case remains
unresolved. The broader inventory is a review worklist, not a commitment to
implement every possible change in 0.8.0.

## P1 — exact boundary diagnosis (2026-12-10)

At runtime `e33eea6c4452bf76cff3787646c208705e4df1eb`, inspect the
active v17/v30 path and inherited v11/v23 authority floor. Using the
previously captured complete document and matching full-file/section
digests, with identical fixed hypothetical positive coarse advice:

- v9/v10: ExactTarget / RequestedRelation / None.
- v11: ExactTarget / Unresolved / None.
- v16/v17: the same Unresolved result.
- v22: Relevant; v23/v30: Ambiguous.

The first loss of relation authority is the v11 positive floor, not
source authority, retrieval time, or hard verification. The General
relation has no semantic frame in that historical matcher and uses
question-token overlap instead; v17 can recover only a locally proven
complete operation form. v30 chooses v22 only with a successor proof,
otherwise v23 applies the inherited floor again. No general semantic
implication follows from such lexical proof failure.

The new provider-free test `p1_relevance_boundary` compares the existing
materializers on the unchanged 14+17 known developer cases, under the
same fixed positive coarse advice. Of 31 cases, 9 are supporting and 22
are non-supporting. v22 admits all 31 (22 false admissions); v23 admits
5 supporting and 17 non-supporting (4 missed positives); v30 admits all
9 supporting and withholds all 22 non-supporting. These are materializer
results with intentionally fixed hypothetical labels, not a live model
accuracy estimate, full-answer acceptance, or evidence that the entire
current path is optimal. Blanket fallback to v22 is rejected.

### Existing-interface alternative to evaluate, not adopted

Binding-v5 and qualification-v8 explicitly classify coarse relation;
identical positive labels do not establish the exact question's
conditions and required results. Do not silently redefine their frozen
contracts, treat their agreement as sufficient, or delete the guard
without a demonstrated replacement. The existing `EvidenceSufficiencyRequest`
and `build_evidence_sufficiency_model_request` already accept a task,
target, required information, and selected evidence; they return the
compact `sufficient / insufficient / mixed` advisory decision. Unlike
coarse relevance, this contract expressly asks about decision-critical
coverage without asserting truth. Investigate its existing use and
whether a source-local applicability assessment can replace an existing
semantic call, rather than adding a mandatory call. The required
information and candidate identity must be bound to the actual question;
no invented trusted metadata, evidence admission, or hard receipt.
The source-attribution assessment remains independently bound to the
original excerpts and proposed answer; fidelity alone is not question
coverage. Exact quotes also require a safe applicability boundary.

Before any such substitution: check the actual two-call contract and
independence, fix a small prospective matched question/condition cohort
with positives and negatives (including wrong target, missing facet,
conflict, stale/untrusted metadata, adversarial text), preserve the
known 31 controls and original citations, and plan a bounded free-only
measurement. Reuse the existing decision schema; do not revive a
structured extraction protocol. If the existing contract cannot safely
replace the stage within the budget/authority constraints, leave the
real-document case unresolved. No product behavior, new live dispatch,
or release policy changed by this diagnostic.

### P1 — existing sufficiency request preflight

The candidate uses the existing qualification-v8 plus existing sufficiency
request (substituting binding-v5 for the diagnostic only). Twelve fresh
developer cases and provider-free request/strict parsing/composition
controls are frozen in `evaluation/engine080-sufficiency-boundary-dev-v1`.
The historical sufficiency parser and fallback runner cannot be reused
unmodified for a strict two-slot measurement. The test-only coverage
meta-proposition is not an answer or trusted fact. Actual semantic
performance and safe integration are unproven; no change to public APIs,
materialization, live routes or product behavior. See the preflight README
for results, limitations and prospective free-only measurement gate.

### P1 — measured substitution result and decision

The existing sufficiency diagnostic improved paired intermediate eligibility
from 2/6 to 4/6, with 14.17% lower reported paired tokens but 37.70% greater
summed generation latency. Candidate-only 5/7; 20/21 valid generation outputs,
one provider 503 retained. Two false eligible results (wrong operation state
and future effective date) prohibit adoption. See the frozen integrated
observations and next decision in the sufficiency-boundary evaluation README.
Existing trusted structured scope and temporal qualification should be reused
where applicable; its structured-fact requirement cannot be satisfied by
invented facts or by promoting natural-language model advice to metadata.
Unstructured conditions need question-specific semantic assessment. No product
change or additional provider dispatch in this checkpoint.
