# Harness Engine 0.7.4 — Source relevance recall and bilingual semantics

[日本語](engine-0.7.4-roadmap.ja.md) | English

**Status: implemented development candidate; acceptance HOLD, 2026-12-01.** [Milestone #13](https://github.com/git-ksk/reasoning-harness/milestone/13). Engine-only corrective patch; no release date or acceptance result yet. Baseline: [engine-v0.7.3](https://github.com/git-ksk/reasoning-harness/releases/tag/engine-v0.7.3), commit `4903cb6fb992eda988897e20ce911060ed97a395`. Published Reason CLI 0.5.5 remains on Engine 0.6.1.

Scoped L1/L2 passed; full exact-head CI, focused L3 and separate review remain pending. See [development evidence and prospective L3 cohort](engine-0.7.4-development-validation.md).

2026-12-02 update: ordinary CLI does not reach the changed auxiliary API; the proposed ordinary-CLI L3 run is superseded, unexecuted. Keep model-free API contracts separate from actual consumer answer verification. #575 actual-answer gate remains HOLD, with #531/#620 unchanged.

The standalone public reference-client L3 plan reaches the changed APIs and Engine finalization with eight synthetic inputs; see [evaluation plan](../evaluation/engine074-reference-v1/README.md). Application-specific adoption is out of scope. Model-free API and existing ordinary CLI/independent gates remain separate.

## Scope and observed gaps

| Issue | Observed on 0.7.3 | Planned correction |
| --- | --- | --- |
| [#608](https://github.com/git-ksk/reasoning-harness/issues/608) | 16/20 supported sources accepted, 20/20 negatives withheld; four overwithheld positives | Review and selectively port the archived bounded launch-scope correction onto current main. |
| [#628](https://github.com/git-ksk/reasoning-harness/issues/628) | 1/5 supported maker-attributed launch variants accepted, 6/6 negative controls withheld | Diagnose exact ownership/predicate boundary; support bounded attribution, ordinary/dotted names, versions and active/copular/passive forms. |
| [#575](https://github.com/git-ksk/reasoning-harness/issues/575) | Japanese operation question withheld with English support; equivalent English question accepted; unrelated control withheld | Provider-neutral typed/local operation-relation contract and bilingual evidence qualification; retain exact ownership and local support. |

#608 and #628 share a launch-relevance surface, not necessarily a root cause. Design together and validate each separately. #575 is a distinct semantic problem; do not generalize by deleting the General-relation authority floor or using model agreement as proof.

## Implementation order

1. Freeze new development controls against the released baseline and document exact causal predicates. Keep historical observations immutable.
2. Review the archived #608 patch, port only necessary changes; address #628 with shared bounded ownership handling where justified. Preserve unrelated-target, scope, negation, conditional, rumor, interrogative and retraction controls.
3. Implement the narrowly scoped bilingual operation relation for #575. Use provider-neutral semantics, not product-specific keyword exceptions or rewritten evidence. Cover paraphrases, unsupported and contradictory sources, wrong target, preview/documentation-only text, ambiguity and existing #512 controls.
4. Integrate and validate the combined candidate. If a defect cannot be safely corrected, keep it open and explicitly review any scope change; no silent waiver.

## Evaluation policy — four levels

Apply the [tiered Engine validation policy](engine-validation-policy.md). #608/#628 use L1/L2 with L3 escalated by actual integrated effects; #575 requires focused L3 in addition to applicable L1/L2. Full regression and combined focused L3 at integration. Determine L4 from actual scope and mandatory gates, rather than automatically repeating full fresh live evaluation for every patch. Independent certification and CLI adoption requirements remain intact.

## Shared acceptance and release

- All three issue-specific reproduction suites pass their intended supported and withheld outcomes, including both v17/v30 axes, the #608 original 40 cases and archived launch/scope safety controls (including known 80-case controls). Add unseen adversarial development examples and separate review.
- Zero known positive regressions, unsupported acceptance, wrong-target/scope promotion, invalid citations or unsafe final answers in the applicable tests; preserve #520 and #613 regression controls and existing machine contracts, source text and replay behavior.
- Run locked Core/workspace, provider-free CLI regression, historical contract/freeze guards, strict Clippy, format and diff checks; exact candidate and merged-source CI. Measure representative local cost/latency and bounded acquisition/model usage against 0.7.3; no additional mandatory model stage or unbounded retries. Freeze applicable thresholds and measurement protocol before new observations.
- Compare candidate quality with 0.7.3 using fresh prospective evidence, separate deterministic/development results from actual final-answer quality and formal independent certification. Do not rerun or rescore original R5 observations. Model-bearing evaluation, if required for declared scope, requires separately authorized, verified free/no-overage conditions and a new pinned run.
- Follow [release policy](release-policy.md): exact reviewed scope and source/version, all applicable gates PASS, no unresolved in-scope blocker, verified CI and preserved immutable history. Separate Engine-only publication from CLI adoption.

## Outside this patch

- #620 / #531: independent quality/provider acceptance and separate CLI adoption remain HOLD (formal thresholds F1 >= .90, precision >= .95, recall >= .85 and existing hard gates). No implied certification from a scoped source release.
- #488 / #489 / #491 / #486: deferred source lineage, trusted supersession and broader answerability/reacquisition hypotheses. Revisit only with a concrete measured residual and separately reviewed scope.
- #465 legacy MCP fixture reliability and Dependabot maintenance: independent maintenance tracks, not semantic patch requirements.
- #613 is closed for implemented repair (7/7 targeted controls passed; five original-private-input tests not rerun). Keep regression protection and prospective full-pipeline acceptance, not speculative redesign.

Only #608/#628/#575 are currently planned feature/defect work for 0.7.4. No new mechanism is committed solely because it is a possible improvement.
