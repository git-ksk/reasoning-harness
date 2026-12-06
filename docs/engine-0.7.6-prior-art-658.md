# Engine 0.7.6 — targeted prior-art review (#658)

2026-12-04. Literature reconnaissance using publisher abstracts and public
research summaries; not a systematic review or reproduction of paper results.
Existing prior-art.md already covers FActScore, process supervision, and
metamorphic evaluation. No new runtime dependencies or correctness oracle.

## Evidence and design implications

| Research | Relevant pattern | Local decision |
| --- | --- | --- |
| [CheckList, ACL 2020](https://aclanthology.org/2020.acl-main.442/) | Minimum-functionality, invariance and directional tests | Reuse existing Rust tests; paired positive/negative controls before code changes. |
| [JSICK, TACL 2022](https://aclanthology.org/2022.tacl-1.73/) and [multilingual negation minimal pairs, CoNLL 2021](https://aclanthology.org/2021.conll-1.19/) | Test word order separately from case-marker or polarity changes | Add manually labeled Japanese/English contrast cases at active qualification boundary; no blanket text normalization. |
| [Cross-lingual attribution, EMNLP 2023](https://aclanthology.org/2023.emnlp-main.10/) | Cross-language factual attribution | Bind translated claims to original source spans; retain independent semantic check. |
| [HoVer, Findings EMNLP 2020](https://aclanthology.org/2020.findings-emnlp.309/) | Multi-hop necessary evidence | Test complementary facts and missing joins; never infer corroboration from source count. |
| [ALCE, EMNLP 2023](https://aclanthology.org/2023.emnlp-main.398/) | Citation support/coverage separate from answer correctness | Compare requested-target coverage, factual correctness and citation completeness independently. |
| [Selective QA under domain shift, ACL 2020](https://aclanthology.org/2020.acl-main.503/) | Coverage versus risk | Measure avoidable abstention separately; never use confidence as hard authority. |
| [Adaptive Retrieval Without Self-Knowledge?, ACL 2025](https://aclanthology.org/2025.acl-long.319/) | Compare complex retrieval against simpler baselines | Prefer missing typed targets and existing budget controls; no extra model stage by default. |
| [Plan and Budget, ICLR 2026](https://arxiv.org/abs/2505.16122) | Decomposition and budget allocation | Investigate pre-dispatch exhaustion and finalization reserves; defer adaptive scheduling redesign to #635. |
| [How You Ask Matters!, EMNLP 2026](https://aclanthology.org/2026.emnlp-main.2156/) | Query variation changes retrieval decisions, quality and cost | Evaluate paired paraphrases across those three dimensions, rather than accuracy alone. |

These papers motivate hypotheses/test design, not proof that any technique
improves this Engine. No trained classifier, NLI model, confidence threshold,
unbounded retrieval, or new required evaluator is adopted.

## Second bounded correction: empty renderer

Prior checkpoint 6e1f3e94 only restored missing targets when at least one
grounded claim was selected. A new boundary control with an empty renderer
and a verified explicit hypothesis failed on that exact runtime (exit 101,
Unavailable instead of ResolvedSupported). The candidate extends the same
exact-target authorization path only to Accept + Unresolved + empty
selection. No text is taken from the renderer. No provider calls are added.
The control also requires genuine lack of evidence and absence of explicit
targets to stay unresolved/no text. Existing partial/uncertain/failed
rendering gates are unchanged.

Local Core library 384/384 PASS. The prior first observation remains
unchanged; this is a successor development observation, not an L3 score.

## Ordered remaining experiments (before any corresponding code change)

1. C: mixed supported/unsupported targets, dependency/contradiction and
   original-versus-acquisition targets. Preserve existing rejection/partial
   authority boundaries; do not promote unknown values.
2. A: prospective bilingual minimal pairs (same meaning vs owner, condition,
   polarity, temporal/scope changes) at v17/v30 and source transformation
   boundaries; compare accepted/rejected evidence and exact spans. Use
   independently authored synthetic text, not keyword expansions by default.
3. B: individually admitted complementary evidence for distinct required
   facets vs missing join, inconsistent owner/scope and duplicate origin.
   Use existing source-local APIs; no source-count authority uplift.
4. D: exact exhausted attempt/token/time boundary, unknown future adapter
   cost and terminal reason. The current adapter reports actual cost after
   invocation; a hard pre-dispatch guarantee may require a separate adapter
   contract. Do not claim that simple post-call accounting is a reservation.
   #634/#635 remain 0.8.0; #656 separate.

Freeze prospective cases and expected outcomes before candidate changes.
L1/L2 reuse existing controls, compare on the same cohort. New affected-path
live evidence requires prospective plan and explicit authorization; do not
rerun a historical live workflow or infer benefit from unrelated CLI runs.
No release or independent certification claim.

## Third bounded correction: compound-target acquisition starvation

Prior candidate 3a251661 passed all 18 ordinary PR CI checks. A prospective
two-target/two-attempt deterministic control failed on that runtime (exit
101): when the first explicit target returns NoResult, both attempts go
to it and the second independently obtainable target remains unsupported.
The converse ordering and the single-target retry are controls.

The correction defers retry of a default-shaped original typed evidence
acquisition request whose most recent matching attempt was NoResult, only
in favor of a contiguous, same-reason, previously untried original peer
with no explicit per-request budget. The first request, retry fallback,
other classes/reasons, explicit request budgets, and non-NoResult failure
handling remain unchanged. This is a limited scheduling rule, not a cost
reservation or adaptive budget allocator. A custom planner emitting the
same default-shaped contiguous request group also receives this behavior;
explicit request budgets or other request identities bypass it.

Both orders now acquire the available fact in two attempts; the unavailable
fact remains unsupported, overall verdict Unknown, terminal Exhausted, and
existing qualified-partial finalization. The local fixture resolver is not
a live API. Single-target retries remain two attempts. Additional controls
cover original-vs-other targets, explicit request policy and priority
barriers, already attempted peers, and malformed response handling.

Core 386/386, selected saved/materialization and regression controls 98/98,
strict Core library Clippy, formatting and diff checks PASS. No additional
provider requests, new workflow, historical modifications or changes to
finalization.rs. Prior-art A/B contrasts and hard pre-dispatch remaining
token/time accounting are still open; the latter must distinguish unknown
cost and valid zero-cost contributions. Affected-path paired evaluation
and new-head CI remain necessary before acceptance.

## Fourth bounded correction: bilingual operation contrast controls

Prior candidate 180bf561 passed all 18 ordinary PR CI checks. Prospective
developer-authored contrast tests at the existing v17/v30 operation path
reproduced two failures (exit 101 each): reversing two complete affirmative
result conjuncts under the same bound subject and condition was rejected;
a Japanese governing heading explicitly stating versioning disabled was
admitted against an enabled-only English factual excerpt.

The successor recognizes both orders of the same two exact affirmative
predicates and complete Japanese incompatible state labels (including
known owner-bound labels) in the existing governing context gate.
The exact entity, action, version-ID omission, affirmative predicates,
supplement checks, advisory and qualification constraints remain required.
No general translation, fuzzy synonym, arbitrary Japanese context or
new authority mechanism is introduced. Negative controls retain rejection
for wrong condition, wrong owner, negation, modal uncertainty, extra
condition and missing consequence; governing heading/title/metadata
variants also tested. This is a narrow operation grammar improvement,
not evidence of general multilingual accuracy.

New complementary-facet controls exercise distinct admitted targets in
both orders, missing facet, same-target different assertions, different
subject and duplicate source text. Existing target-local source presentation
preserves per-target exact citations and unresolved status, and does not
promote source-local claims to hard verification. No production changes
to source attribution/reconciliation are justified by these tests; they
do not validate arbitrary same-target multi-hop joins. Frozen 14-case
report remains unchanged.

Core 386/386, saved v30 materialization 3/3, launch context 84/84,
operation 7/7, source reconciliation 5/5, target presentation 2/2;
strict Core Clippy, formatting and diff checks PASS. All tests offline.
No model calls, workflow changes or release. Historical finalization and
source attribution/reconciliation modules unchanged. New-head CI and
prospective affected-path evaluation remain required; token/time
pre-dispatch behavior and broader semantic contrast coverage remain open.

## Fifth checkpoint: exhausted-budget dispatch and frozen runner isolation

The c3ce9ffc CI rust job failed in the immutable target-presentation report
parser, which requires exactly one successful Rust test. The new complementary
facet control has been moved to a standalone integration test. The historical
test file is restored byte-for-byte to engine-v0.7.5, and the original report
generator produces byte-identical committed evaluation JSON (14/14). No
historical scorer, workflow, observation, or manifest changed.

A prospective counted-resolver test reproduced an extra invocation when
reported usage exactly exhausted a configured run token budget (2 actual
fixture invocations instead of 1, exit 101). The runtime now checks consumed
token/time allowances before any further dispatch, at both run and request
scope. Zero explicitly configured allowance means no opaque adapter dispatch;
this intentionally also stops adapters that might have returned zero cost,
because the existing contract cannot promise that before invocation. A spent
individual request does not consume another peer's allowance. Deterministic
local finalization and all verification/admission gates remain intact.
Arithmetic checks use checked addition rather than saturation when deciding
whether usage fits a configured limit, and per-request telemetry sums
saturate rather than panic on overflow.

With cost 10 tokens/5 ms and a run ceiling of 10 tokens, observed fixture calls
decrease 2 to 1 and recorded tokens 20 to 10; the Unknown verdict remains.
Zero ceilings stop before the first call, unbounded retries remain unchanged,
and a positive but insufficient remaining allowance can still be exceeded by
one opaque adapter invocation (post-dispatch contribution remains blocked).
The patch does not claim a hard prospective cost reservation. Request-local
exhaustion and u64 overflow controls also pass.

Core 388/388, selected saved replay and regression controls 101/101,
historical report byte-exact, strict Core Clippy, formatting and diff check PASS.
No live calls. New-head CI required.

Remaining budget work: the CLI currently checks cap_next_model_tokens before
the independent safety gate even when that gate could complete locally
(D3 forced abstention / exact trusted support). Also, the final render and
model-backed per-target safety calls share the same cumulative allowance as
investigation. Distinguish zero-cost deterministic safety from actual model
dispatch, then assess an explicit final-stage reserve using prospective
controls before code changes. Do not bypass mandatory verification or label
a heuristic reserve as a guaranteed token bound. Dynamic allocation and
adapter cost-bound redesign remain separate from this patch.

## Sixth checkpoint: deterministic finalization after model-budget exhaustion

Two prospective CLI controls failed on the preceding runtime (exit 101):
the budget precheck prevented an existing zero-model-call safety decision,
and an exact verified requested target could not be rendered when initial
generation consumed the last permitted logical call.

The Core safety gate now shares its unchanged local decision branches
through a single preflight. The public local-only helper returns None if
model-backed sufficiency remains necessary. CLI safety uses this helper on
known budget exhaustion; unmeasurable usage still fails closed. Exact
trusted receipts and D3 remain required by the same original policy.
An absent receipt/current profile and the historical model-backed profile
both retain the budget error when a model check is necessary.

At final rendering, known exhausted budget permits only the current
VerifiedTargetV1 profile, Accept and a complete explicitly selected exact
verified target set with existing local trusted-safety authorization for
each claim. The normal finalization, safety, coverage and source gates
still run. No model is called; rendering_failure records budget exhaustion
with zero provider attempts and no fictitious token usage. Unsupported
targets remain operational failures. The prior model-backed render path,
profiles and model dispatch budgets are otherwise unchanged.

The positive end-to-end fixture uses one logical model call/one simulated
provider attempt (6 input / 5 output tokens), then deterministically
produces the verified answer. Previously the identical allowance yielded
a budget error. Local safety tests cover exhausted calls, output and total
tokens, missing exact receipt and legacy profile. No live API invoked.
Core library 388/388; reason binary tests 307 passed, 9 preexisting ignored;
focused tests repeated PASS after adding missing-receipt control. Strict
Core/CLI Clippy including bins/tests, formatting and diff PASS.

This is zero-cost completion for already independently verified targets,
not a proactive reserve for model-required final safety. A fixed universal
token reserve is not justified: target count, model-backed safety need,
input token cost and fallback attempts vary. Investigation-stage early
stop/reservation and adapter prospective cost bounds remain open and must
not weaken model-required safety or silently replace unknown usage. Existing
historical finalizer, frozen report runner and published CLI remain unchanged.
New-head CI and prospective affected-path live evaluation remain required.

## Seventh checkpoint: preserve the final render slot for complete captured facts

A prospective captured-evidence investigation with one already verified facet
and one newly admitted facet reproduced unnecessary consumption of the last
logical model operation (3/3 instead of 2/3 before final render, exit 101).
The narrow current-profile correction considers a local re-ground only when
a known cumulative logical-call ceiling has exactly one slot left, the normal
budget precheck succeeds, and the acquisition is captured and read-only.
It retains the previous candidate, materializes only exact ledger-bound
facts using the existing mechanism, reruns full independent grounding,
requires Accept, actual coverage progress, complete admitted plan, canonical
target authorization and existing local trusted safety on every plan facet.
Otherwise the original regeneration path remains. No new stop reason,
serialized policy or workflow; the diagnostic trace records the local
reground phase. The final render and safety still execute normally.

The positive fixture now performs two actual simulated model operations in
investigation, then dispatches the actual final renderer with the third slot
and passes both independent local safety observations with no further calls.
The candidate regeneration call is eliminated, not counted as a fictitious
request. Controls retain the original regeneration with ample or unlimited
calls, a different adapter, and the historical model-backed profile.
CLI binary tests 308 pass / 9 existing ignored; strict CLI Clippy bins/tests,
format and diff PASS. No live model calls.

Scope limit: this reserves one logical render operation, not provider
attempts, input/output token reservations, or model-required safety for
additional explicit/rendered targets. Incomplete plans, exhausted-before-
regeneration cases, and broader investigation-stage allocation are not
silently treated as successful; existing behavior is retained. General
model-backed final-stage reserve and progress preservation remain open.
Previous head CI observed 21/22 success, one pending, zero failure.
New-head CI and prospective affected-path model evaluation remain required.

## Eighth checkpoint: observed faithful passive translation rejection

First operation L3 run 47338634551 completed 8/8 arms, structural HOLD
(2/4 released, 3/4 candidate), 22 generation attempts and 17299 total
tokens. The original L3-02 candidate response was rejected before the
independent assessment due to CurrentStateExpansion (exact reproduction,
exit 101). Allow only the observed passive insertion role in the existing
source-local role counter, sharing its allowance with the active form.
All independent semantic checks and other guard types remain required.
Core 390/390, source attribution 35/35, selected integration 102/102,
strict Core Clippy and fmt/diff pass. Actual response-prefix replay
retains three unaffected observations and restores the fourth only with
a new scripted favorable assessment. Original run/artifact bytes and
successor preflight stored separately in evaluation/engine076-operation-
l3-v1-first-observation and evaluation/engine076-operation-transform-v1.
The fourth assessment has not been dispatched; no live 4/4 claim.
Propose only one new assessment plus one metadata check under the
fixed CI-only credential policy after separate approval. No re-run.

## Ninth checkpoint: preserve completed per-target safety diagnostics

A two-target fixture on f8e3a4b2, with an exhausted logical-call
budget, one independently verified target and a second still requiring
a model, reproduced loss of the first completed safety observation in
the persisted partial diagnostic trace (0 instead of 1, exit 101).
The overall operational error and usage accounting were already correct.
Move existing trace recording from the successful whole-gate return
to each accounted target completion, including the local short circuit.
Remove the duplicate caller recording. Neither finalization authority
nor verification policy changes; a failed whole gate still returns the
same error and does not expose an incomplete answer. Tests also cover
model-backed sufficient/insufficient observations followed by budget
stop, exact metered usage and successful two-target order/cardinality.
CLI 309/309 active tests, 9 existing ignored, strict Clippy, fmt/diff
PASS; no provider calls. This is diagnostic progress preservation, not
partial-answer recovery, model-backed safety reservation, or general
resume support. Existing historical data and workflow definitions remain
unchanged.

## Tenth checkpoint: reserve required model-backed final safety

An ordinary natural-execution path using an explicitly configured trusted
command oracle with a proposition-bound receipt (no claim ID) reproduced
usage_budget_exceeded (2/2) at 8dda1890: initial candidate and renderer
consumed both logical calls before the mandatory model safety gate.
The oracle is a local fixture, and both model stages use schema-valid
metered mock responses. Current profile only: when the verdict is Accept,
all artifact claims are covered by the exact canonical requested targets,
no source-context/acquisition-coverage composition can expand the set,
known remaining logical calls exactly equal the count of required model
safety decisions, and every other target has a trusted local PreserveBaseline,
render the exact canonical targets and reserve the remaining logical calls.
The ordinary independent gate, finalization and accounting remain unchanged.
No fake renderer failure or call is recorded; trace identifies the reserve.
Controls: 2-call sufficient now completes (23 fixture tokens); 3-call and
unlimited sufficient retain renderer (35 fixture tokens); insufficient and
mixed do not expose answers; 1-call still fails closed. CLI 310/310 active,
9 existing ignored, strict Clippy and fmt/diff PASS. Previous head CI
23/23 PASS. No new provider calls or workflow edits. This is not a general
token/input/HTTP reservation guarantee, and excludes unresolved/partial
artifacts and acquisition/context expansion. Real-model integration-path
comparison and the separately proposed single translation assessment are
still pending authorization.
