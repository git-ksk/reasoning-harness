# Reason CLI 0.6.0 — current roadmap (2026-12-11)

[日本語](reason-cli-0.6-roadmap.ja.md)

**2026-12-12 owner decision:** [Product acceptance versus independent research certification (Japanese)](reason-cli-0.6-product-acceptance.ja.md) supersedes only the dependency of product publication on #620 independent certification in the historical plan below. Keep every independent research gate in its separate HOLD track, the #531 product quality/safety/efficiency/free-only requirements, and #637 packaging/publication requirements. Product adoption remains HOLD.

## Goal and fixed coordinates

Deliver a useful, verified ordinary CLI, not a new evaluation platform.
Published baseline: `reason-v0.5.5` (tag object `daa740a21b2ed6fa811fe4b4f67ff681998edbf6`, commit `ec6e55ff95b8364f9a5d09b8bbfe0ecc0c9d19d7`), Engine 0.6.1.
Selected **evaluation candidate**, not accepted adoption: `engine-v0.8.0` (`cb86482ce60c42aa8bd174957525cf2192bfbc8f`). Its source CLI manifest is 0.5.4; it is not the published 0.5.5 binary. Compare the actual published baseline and eventual integrated product, and use the same host across Engine arms when isolating Engine effects. Reconcile the 0.5.5 release-only delta before integration. Freeze Engine semantics unless a reproduced blocking defect warrants separately reviewed work.

The 0.8.0 scoped development evidence (14/14 per model after limited reassessment, zero unsupported exposure, exact archived replay) and PR/main CI are reusable regression evidence, not ordinary CLI F1 or independent certification. Real-document #666 remains deferred; if it causes a product-blocking result, investigate under its own scope. #635 measured cost, not savings. Do not repeat consumed cohorts to claim fresh quality.

## Work packages (milestone #16)

| Package | Owner issue | Next deliverable / exit |
| --- | --- | --- |
| A. Baseline and gap inventory | #531 | Pin both coordinates; inspect actual normal CLI paths, 0.5.5 release delta, existing captures and closed repairs; offline reproduction only where needed. Inventory existing acceptance evidence by applicable scope. |
| B. Minimum independent evaluation preparation | #620 | Reuse existing v3 native runner, private ledger, HTTP/budget/cancellation controls, authenticated review and scorer; document exactly which contracts remain unsatisfied. Reconcile two blocking holdout findings privately; fresh independent corpus and genuine separation/authority are still required. |
| C. Ordinary CLI quality decision | #531 / #620 | Separate prospective profile and explicit authorization; first observations, full planned cohort and required providers. Existing thresholds and readiness apply. Auxiliary APIs use model-free contracts. No new generic evaluator framework. |
| D. Dedicated integration | #637 | Only after formal adoption GO, select exact accepted Engine and version CLI 0.6.0. Preserve 0.5.5 product fixes; verify ordinary UX, config, sessions, machine APIs, auth, errors/budgets and compatibility. Repair only demonstrated product gaps. |
| E. Distribution and publication | #637 | Existing locked OS, native package, signed provenance, fresh install, upgrade/rollback/uninstall and Homebrew/WinGet checks; exact PR/main CI, final review and explicit publication approval. |

A and B can be planned together; neither grants live execution. Do not start D as accepted adoption while C remains HOLD. No new Engine features, cloud infrastructure, signing stack, generic PKI or broad redesign in this roadmap.

## Evidence inventory and remaining gates

- #608/#613/#575/#520: closed source repairs. Reuse their fixtures and archived validation; confirm applicable current-path regressions, not new blanket implementations. #520 fresh independent safety acceptance remains outstanding under #620.
- #632/#633/#634/#635/#636: completed diagnostic, checkpoint, responsibility/cost investigation and CI maturity; no duplicate implementation project. #506 closed distribution repair; preserve the published product delta.
- Existing `evaluation/cli-repair-paired-v1/normal_v3/`: native HTTP evidence, limits, cancellation, ledger, private review and scoring code/controls are implemented historical assets. Their applicability to the new source/binary and actual provider observations must be verified; fixture PASS is not operational acceptance.
- #620: retain EG1–EG8, independent author/reviewer/scorer, authenticated authority, gold-free separation, fresh unused 24 questions (16 answerable/8 negative), 48 paired observations in eight bounded shards, current free/no-overage readiness and first-observation contract. Review only genuine missing bindings; no retroactive rescore or automatic new model/provider profile. Preserve the original exposed holdout and private evidence.
- #531: ordinary CLI case and claim F1 >= .90, precision >= .95, recall >= .85 per required provider, full coverage, zero unsafe acceptance/invalid citations/known safety regression, citation precision/coverage/literal fidelity 1.0, non-regression. Existing efficiency gates: mean logical-call delta <= 1, token ratio <= 1.25, p95 wall ratio <= 1.5 on complete pairs. Missing metrics do not pass. Keep all existing provider requirements, stops, limits and separate live authorization; do not infer current quota or billing from old evidence.

Current state: **planning / adoption HOLD**. First action is the provider-free inventory in A/B, not a new live run, version bump or publication. Any proposed change to formal acceptance requirements needs a separate explicit decision. Historical [0.5.x roadmap](reason-cli-0.5-roadmap.md), [ordinary evaluation plan](engine-073-cli-evaluation-plan.md), and [0.8.0 release acceptance](engine-0.8.0-release.md) remain available.

**2026-12-11 initial A/B inventory:** [findings and next actions (Japanese)](reason-cli-0.6-inventory.ja.md). Static ordinary-path reachability gap, reproduced common-host compile incompatibility, Windows lint regression and 0.6.0 package coordinate gate identified. No formal adoption GO.
