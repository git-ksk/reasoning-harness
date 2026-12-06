# Engine 0.7.6 investigation — #658, first bounded correction

Status: development candidate, not released. Baseline engine-v0.7.5
`d401e05c8e2e7c88cc5fda3ee0adfbb6de50e5e9`; development base
`f3583be82159641c7f5bb9ff6807f3795879dded`. The baseline/base runtime trees
are identical. Historical observations and tags are not revised.

## Reproduced Core boundary

A custom FinalAnswerRenderer selects only the first of two independently
verified caller-supplied propositions in GroundedResolutionRuntime. The
existing finalizer validates presented claims, not requested-target coverage.
On the unchanged 0.7.5 runtime, the prospective
issue658_accept_renderer_omission_preserves_both_requested_targets control
fails (actual 1, expected 2) with Accept and GroundedAnswer, zero external calls.
This is a synthetic Core-boundary reproduction, not an observed live product
failure or a proof of general natural-language question completeness.

The bounded correction retains the original caller targets before acquisition
can append hypotheses. For an already grounded Accept result with an exact
omission, it reuses canonical_verified_target_answer over the union of
selected and originally requested propositions, preserves the existing
selection/order, appends only missing authorized claims, and re-finalizes.
No verdict promotion, fuzzy equivalence, new retrieval, provider invocation,
or change to independent verification. Unsupported or uncertain inputs are
not repaired by this path. Legacy finalization.rs and its frozen consumers,
schemas, source-attribution and relevance grammar are not modified.
The normal CLI has its own rendering and coverage ledger; do not infer that
this change repairs all CLI or other integration omissions.

## First local observations (2026-12-04)

- Baseline reproduction: FAIL (1/2), exit 101; candidate PASS (2/2), zero
  external calls in both arms. Exact synthetic facts and verdict preserved.
- Core library: 383/383, including two new controls. Negative controls include
  non-Accept, missing authority, unsupported/different exact propositions,
  qualification finding, existing extra selection, uncertain/invalid output,
  empty and already complete selection, duplicate requested target.
- Existing tests: saved v30 materialization replay 3/3; launch scope 84/84;
  operation relation 5/5; source reconciliation 5/5; target presentation 1/1.
  These are component replays and existing regression controls, not a fresh
  adaptive transcript replay of the new runtime path.
- Core library strict Clippy, workspace formatting and diff check PASS.
- No new workflow, no live API calls, no provider tokens. CPU overhead of
  the additional target coverage/authorization scan is not benchmarked.
  No full-corpus completion, F1, precision/recall, citation error or latency
  comparison is claimed. Full workspace/CI and affected-path replay remain
  pending at this checkpoint.

## Remaining investigation / acceptance

A: existing bounded typed relevance/operation paths inspected; no new
multilingual equivalence repair justified yet. Existing #575 controls pass.
B: source reconciliation and target-local output inspected; do not promote
complementary evidence without exact independent support or change the
historical attribution contract. #488/#489 remain conditional.
C: the reproduced custom-renderer omission is corrected; unresolved mixed
targets and acquisition-specific gaps remain to investigate, including #491.
D: no additional external calls in the reproduced slice; further measured
budget-aware scheduling/cost work remains unproven.

The focused new path is deterministic, but changes the final output of an
embedding with a custom renderer. Assess appropriate saved-renderer replay
coverage and the L3 requirement before final source acceptance. Existing
live CLI runners use a different renderer path; running them alone cannot
validate this correction. Any L3 must use a prospective paired affected-path
protocol, fixed source/model/call/token limits, independently verified free
quota/no paid overage and explicit approval; no model calls are authorized
by this record. L4 necessity remains to be decided based on integrated diff.
No version bump, merge, publication, or independent certification is
authorized by this first checkpoint. #634/#635 stay in 0.8.0; #656 stays
separate; #531/#620 and the distributed CLI 0.5.5 / Engine 0.6.1 unchanged.
