# Tiered Engine validation policy

[日本語](engine-validation-policy.ja.md) | English

Adopted for planning on 2026-12-01. Reuse the existing Core/CLI tests, frozen observation replay and CI; do not introduce a separate evaluation platform. This is a risk-based scheduling policy, not a change to correctness authority or a waiver of required independent acceptance. Read with [release policy](release-policy.md).

## Four levels

| Level | When | Evidence and limits |
| --- | --- | --- |
| L1 deterministic | Every relevant change; full regression before integration | Reproducers, positive/negative and adversarial controls, exact scope/authority, compatibility, locked tests and lint. Zero live model calls. |
| L2 saved-observation replay | Relevant PR and integrated candidate | Reapply current deterministic qualification/materialization or finalization to hash-bound captured inputs/advisories; check expected invariants and intended changes. Zero live model calls. |
| L3 focused live comparison | Changes affecting model-visible inputs, acquisition, answerability or final output; or where L1/L2 cannot cover the effect | New, bounded, prospectively selected paired cases using the same model/config/source/limits. Record completeness, citation/unsafe failures, calls, tokens, duration and operational failures. Do not call this a full-population or independent score. |
| L4 full fresh evaluation | Material cross-cutting change, required release scope, independent certification or CLI adoption | Fresh representative paired corpus, approved scoring and authority, complete coverage, provider gates and all hard vetoes. Existing #620/#531 requirements remain applicable. |

L1/L2 are mandatory where relevant; never silently skip a required test. A small patch does not automatically qualify for L2-only acceptance. Determine the required levels from the actual integrated diff before new observations; changes to routing, prompts, selected evidence, request identity or adaptive behavior can require L3 even for a deterministic source fix. If the effect is broad, safety/authority changes materially, or focused tests cannot bound the risk, escalate to L4. Required live/device/independent gates in an existing declared scope still apply. An unverified required gate is HOLD, not PASS.

## Reuse and integrity

- Run existing frozen Core controls and provider-free CLI regressions; the existing CI already runs workspace tests and archive guards. No new runner or CI service is required for this policy.
- L2 component replay is not a new live answer, nor a replacement for a changed request. Verify capture identity, source version, schema, stage, input binding and provenance. Full transcript replay must match each exact request and tool state; missing or mismatched records fail closed as uncovered, never substitute a canned answer or fall back to a provider.
- Keep first observations, original FAIL, old release tags, labels and scoring immutable. Store successor replay results separately. Private captures stay private, encrypted and access-controlled; retain hash manifests and permitted inputs for future replays. Missing historical captures are limitations, not passing tests. Do not count them as fresh independent samples.
- Precommit L3/L4 case set, thresholds, scoring, budget and execution authorization before observing candidate results. Compare on the same cohort, model revision/configuration and source conditions. Reused R5 is historical development evidence, not an independent fresh baseline score. If comparing new samples, do not demand a raw score exceed the old R5 number on a different cohort; assess paired gains, regression and uncertainty.
- L3 starts with the smallest useful cohort (planning target 4–8 paired cases per combined affected slice, not a fixed acceptance denominator), including supported and safety-negative cases. Expand only for uncovered risks or an inconclusive result, under a newly recorded prospective scope; never discard failed slots, reroll until passing or adapt labels to answers. Record denominators and distinguish incomplete/provider failure from factual uncertainty. No full F1 claim on an inadequate sample.
- Gemini free-tier via CI only when current no-overage/budget status and authorization at the applicable scope below are verified. Freeze model/call/token/time bounds before execution. No paid fallback, unapproved replay of old live runs, or new mandatory model stage. If free quota is unavailable, record HOLD for required live work. Efficiency comparison is paired, not inferred from cached outputs.

## Fixed Gemini credential workflow

- Reuse the existing GitHub Actions workflow and repository secret `GEMINI_API_KEY` for every authorized Gemini evaluation. The key is consumed only inside CI. Do not retrieve, print, copy, export, or store the API key on a local machine; do not create or rotate keys or replace the existing secret for routine evaluation.
- Preserve the established CI-only fingerprint check using `ENGINE620_GEMINI_KEY_SHA256` where applicable. Confirm the existing secret metadata is unchanged since the accepted credential binding; check current billing-disabled/unlinked status and quota through cloud management metadata without fetching any API-key value. This is continuity of the established binding, not a new independent project-key proof.
- For all future bounded evaluation CI executions, whether the workflow is new or already exists, follow the common #660 operating policy below. The owner intends to retire routine temporary admission Secret management across the entire evaluation CI inventory, not only newly added routes. Do not create, update or delete such Secrets as routine operations. Preserve historical observations, existing technical controls and held operations; the policy itself does not activate a blocked route. Never introduce a new workflow, credential scheme or local key verification merely for a new Engine version.
- If the established path actually fails, identify and record the precise blocker; do not silently replace the authentication path, bypass free-only safeguards, or dispatch another run. Any material credential/workflow redesign requires a separately reviewed justification and explicit owner approval. Preserve first observations and never rerun an authorized one-shot execution automatically.

## Authorization by scope (owner decision, 2026-12-05)

| Activity | User approval |
| --- | --- |
| Provider-free development and regression | Covered by the development request |
| Bounded free-tier development diagnostics and regression | Covered by the approved development scope; no repeated conversational approval for each request |
| Formal L3/L4 quality acceptance | Approve the prospective evaluation plan as a whole; no per-request confirmation inside that plan |
| Paid API usage or increased authorized spending | Separate explicit approval |
| Release / publication | Separate explicit approval under the release policy |

Standing development authorization is not unlimited: keep the frozen model,
case set, physical call/token/time ceilings, fresh billing-disabled and quota
checks, CI-only credential binding, exact execution identity, one-shot
execution and stop-on-failure. A changed plan or retry needs a new
prospective scope, not a hidden retry. Provider-free controls never require
provider authorization. A diagnostic cannot earn formal acceptance credit.
Operational admission checks still apply: this policy removes redundant
conversation confirmations, not execution safeguards or tool permissions.

## Lightweight diagnostic preparation

Request-only development diagnostics are not L3/L4 acceptance. Use the
smallest justified frozen request set, shared preparation and scoring,
and a read-only readiness report rather than repeating manual history,
plan and CI checks. Do not re-build identical runtime artifacts merely
for a status report. Check each immutable ancestor once per verification
pass, without skipping its content or provenance checks.

The #660 owner decision supersedes the previous replacement-admission
design proposal. Read-only preflight does not authorize execution and
never changes credentials, creates admission records or dispatches a
workflow. Historical held operations remain held.

## Simplified evaluation operations — #660 (owner clarification, 2026-12-06)

- The common operating policy covers all real-model evaluation CI from #660 onward, including future use of existing workflows and newly added workflows. The owner does not intend a permanent new-versus-existing distinction in routine approval management. The target operating model retires per-run temporary admission JSON Secret handling and repeated conversational approval; do not introduce substitute attestation, authorization Secrets, Workload Identity Pool, IAM infrastructure, credentials or dedicated workflows merely for this purpose.
- Use existing Mac gcloud management access for [read-only billing and free-quota checks](local-google-quota-report.md), and inspect existing CI activity and history. The owner accepts the observation-to-execution time gap as an operational residual risk, not independent proof of exclusivity, billing continuity or quota reservation.
- Preserve existing CI-only credentials and applicable credential binding, frozen evaluation plans, exact revision, physical call/token/time ceilings, exclusion, one-shot execution, stop on errors, free-tier-only execution, no paid fallback, immutable first observations, formal L3/L4 quality acceptance and publication conditions. Scope-level approval remains distinct from individual request approval.
- This is the target operating policy for the whole inventory, not a statement that every runner has already been migrated. Changes to active execution controls require applicable implementation review, provider-free deny-path checks and exact-head CI. Preserve existing technical controls until reviewed; keep historical evidence and historical execution holds, including the blocked #658 diagnostic, unchanged. Do not use the clarified policy, a renamed route or a new plan as authority to circumvent a tool-side restriction or replay a held operation. Record remaining dependencies and actual implementation status separately.

## Development evaluation failures and continuation (#664)

- Record completed, failed, and unattempted slots in the frozen order. Incomplete JSON and malformed model outputs are failed slots. Continue to the next independent slot only when attempt identity and usage are accounted for. Apply the same continuation check to transient provider errors.
- Stop for credential, billing, quota, budget, unknown usage, or evaluator integrity failures. Treat a safety violation as a formal acceptance failure and retain the evidence. Keep failed slots in the denominator and prohibit automatic retries.
- Record a pair with one failed arm as unpaired. If the declared evidence is insufficient for formal acceptance, plan the necessary additional evaluation before any new observation and preserve the original results.

## Existing offline starting point

Run from the repository root:

```sh
cargo test --offline --locked -p reasoning-harness-core --test evidence_relevance_successor_v11_materialization_v30_replay
cargo test --offline --locked -p reasoning-harness-core --test launch_context_markers_520_521
cargo test --offline --locked -p reasoning-harness-core --lib issue613
cargo test --offline --locked -p reasoning-harness-cli --bin reason issue613
```

These are existing tests, not a replacement for full locked CI or new issue-specific regressions. The last command has private-input opt-in tests; do not claim ignored tests passed. The public captured-observation replay checks exact archived terminal contracts and a specific development correction, not whole adaptive live CLI behavior. Consult [saved artifact replay provenance](../evaluation/cli-answer-context-v1/replay-provenance.json) for an example of scoped projection rather than live F1. Do not change immutable fixtures to make a successor pass.

Baseline rehearsal on 2026-12-01: main 810195287f1c4c83a256d21414e1082864b15a7b, runtime identical to engine-v0.7.3, captured replay 3/3 and launch/scope 80/80 tests passed. Earlier same-runtime #613 Core/CLI active controls 7/7, five original private tests not rerun. Model calls zero. These are known-corpus regression observations, not fresh independent quality results.

## Application to Engine 0.7.4

- #608/#628: L1 and L2 using original cohorts and captured launch/scope controls plus new targeted controls; assess combined L3 trigger based on actual changed admission/request paths, share a single focused plan if needed.
- #575: L1 and L2 where compatible captures exist, plus required focused L3 for bilingual operation questions with English evidence and matched negative controls. Check actual displayed facts and cited source, not relevance alone.
- Integrated candidate: full existing L1/L2 regressions; combined focused L3 covering all changed live paths. Decide L4 before execution based on integrated scope and the release policy. Do not make a routine patch automatically require full fresh 24+24, and do not waive an already applicable formal evaluation or adoption gate. Record the choice, reviewed justification and results in release PR.
- #620/#531: existing independent certification, broader provider acceptance and CLI adoption retain their own L4 requirements and formal thresholds; remain HOLD. The 0.7.3 R5 score (F1 96.97%, P94.12%, R100%) is historical owner-development evidence, not a universal release threshold.
