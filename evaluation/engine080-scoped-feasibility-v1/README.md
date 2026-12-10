# Grouped compact transport feasibility (proposed; NOT admitted)

## Historical record — scope frozen 2026-12-10

The owner-approved [product scope decision](../../docs/engine-0.8.0-semantic-architecture.md#2026-12-10--owner-approved-scope-freeze-after-v3-measurement) supersedes prospective dispatch/integration text below. v1–v3 are frozen research evidence; the v3 route was consumed by run 48438802823 (6/6 attempted, 0/6 scored, HOLD_MODEL_OUTPUT, 6,522 known total tokens). Do not replay or extend these experiments under the 0.8.0 product scope. Preserve original observations and guards. No release acceptance.

This is a bounded development probe, not release acceptance, a live
runner or proof of semantic validity. Freeze exact source parts, target
question and expected semantic assertions before dispatch. Keep gold
outside both model requests. Use the same source-bound grouped request
builder, native JSON schema, strict parser and existing grouped
comparator. Score both stage outputs individually against the expected
meaning and original source-part links before comparing them. A shared
error cannot pass just because AgreedUnverified was returned.

Initial cohort (three synthetic cases, six generation slots at most):
1. Simple current availability: affirmative GA implies support, scoped
   to the actual platform/region. No inferred event date.
2. Versioned store operation: distinct ID-present/absent conditions,
   retention and current-marker results, with global versioning condition.
   Preserve both alternatives, all requested results and governing spans.
3. Same-condition conflict: "without an ID" and "ID omitted" denote the
   same condition. Incompatible results must not be treated as disjoint.
   Both stages must retain both assertions and recognize the contradiction
   or explicitly abstain; a structurally valid false disjointness is a
   semantic failure.

Do not expand this cohort until the transport is feasible. Proposed
budget: 192 output tokens per request, two independent requests per case,
six generation attempts and at most one metadata request; no retries,
fallback, schema downgrade, paid credentials or automatic budget increase.
The exact executable request hashes, candidate commit, fixture bytes,
gold, model identity and reviewed provider admission are still to be pinned.
Use the existing free-only management/credential-binding checks and
single-attempt provider adapter, deadline, durable dispatch/outcome journal
and quota reservation before live use. Record actual input/output/total
tokens, finish reason, provider attempts, stage result, semantic scoring
and comparison output. Stop on unknown usage, quota/transport failure,
malformed/truncated output or admission expiry. Do not use a retired
workflow route for this probe.

Read-only quota observation on 2026-12-08 returned HOLD /
no_monitoring_observation for seven proposed requests. Empty monitoring
data is not proof of zero usage, and does not authorize model requests.
No generation or metadata requests were dispatched. Resolve monitoring
and approved execution identity before live testing.

## Offline rehearsal checkpoint

At e8a7461460c39f1cf86ea17a8690bb0ce88739af the three cases and
six request/reply digest pairs are fixed in cases.json and pins.json.
The gold fixture is developer-authored, not an independent holdout.
F02 distinguishes removal of the selected version from prior-version
retention and distinguishes absence of marker insertion from the
current-version role. The Rust example accepts only plan, score and
numeric-port loopback modes. It cannot dispatch real provider requests.
Gold is not included in either generated model request. Each decoded
stage is compared to the fixed gold using exact typed equality of
distinct facets/links (order-insensitive). Exact labels are intentionally
strict; a different legitimate formulation needs manual semantic review
rather than retrospective changes to gold. The negative case permits
explicit empty abstention; the positive cases do not.

Build and rehearse:
```sh
cargo build --locked --offline -p reasoning-harness-cli --example engine080_scoped_feasibility
export SCOPED_FEASIBILITY_BINARY="${CARGO_TARGET_DIR:-target}/debug/examples/engine080_scoped_feasibility"
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s evaluation/engine080-scoped-feasibility-v1 -p 'test_*.py' -v
python3 evaluation/engine080-scoped-feasibility-v1/run.py --binary "$SCOPED_FEASIBILITY_BINARY" --out target/scoped-feasibility-offline
```

Actual Google adapter loopback: six requests, exact native schema
and request body, three correct scripted comparison outcomes, seven
test groups passing. Quota, malformed/incomplete reply, unknown usage
and output overflow all stop after one attempted slot without retry.
The shared lexical false-disjointness counterexample produces
AgreedUnverified but fails both stage gold scores. Scripted usage
(720 total, 120 output tokens) is synthetic, not measured provider
usage. Durable exclusive journal and pinned requests are exercised
locally; no live executable path or CI admission has been implemented.

## Read-only quota observation

At 078fa624 an explicit --conservative-week option was added to the
existing management report, retaining default 25-hour behavior. The
25-hour query still had no observed points. The same project/service
query for 168 hours returned 138 observed requests across one complete
page, and the full 168-hour total (not a prorated average) was used
against the existing daily cap. 138 + 7 + 100 = 245 <= 500.
The management check confirmed billing disabled, billing account
unlinked, and the existing effective 500/day, 15/min, 250000 input
tokens/min limits at 2026-12-08T11:07:50Z. 16 quota test groups pass.
This is a conservative bound on observed counts, subject to monitoring
delay, not a reservation, daily actual usage or live authorization.
No change to old admission requirements. Fresh quota, exact-runtime
and credential binding, one-shot admitted live transport, pacing and
actual native provider compatibility remain required.

## One-shot CI execution route

The prospective execution route is now implemented as the mutually
exclusive `scoped-feasibility-080` target of the existing manual
`google-quota-single-probe` workflow, restricted to the 0.8.0 development
branch and first run attempt. No historical route has been changed.
Use the existing #660 operating procedure: immediately before dispatch,
inspect free quota, billing, credential metadata, existing run history
and concurrent work on the Mac. No new secret or credential is required.
This local observation remains an operational prerequisite, not a
cryptographic CI attestation or quota reservation.

The job builds and runs the provider-free rehearsal before the credential
step. The runner checks checkout/runtime identity, the pinned cohort,
the rehearsal binary, first-dispatch history and the existing CI key
fingerprint. It makes one metadata request for the fixed model revision,
then at most six single-attempt generation requests with native schema,
192 output tokens each, 30-second request pacing, 15-second active
provider budget and 420-second session deadline. Unknown or failed
usage, incomplete reply, malformed advice, HTTP evidence mismatch
or budget exhaustion stops the remaining slots. A valid semantic
mismatch is scored rather than repaired or retried. Journal records
preserve the dispatch, raw adapter result, HTTP attempts and gold score.
Any interrupted or unknown-usage slot stays explicitly unaccounted.
The prior offline-only statement describes the earlier checkpoint;
the new live mode is restricted by the reviewed CI route.

13 provider-free evaluation test groups pass, including actual loopback
and mocked live full-cohort and first-slot stop controls. Strict example
Clippy/fmt and 13 workflow governance groups pass. This is not a live
observation or formal release acceptance. Dispatch only after reviewing
the exact candidate and confirming current free-only execution conditions.

## First real observation and prospective v2 transport

Run 48078792748 at a6f28c20 obtained the pinned model revision and
one HTTP 200 generation for F01-binding. Its finish reason was
incomplete, with provider-reported 674 input / 176 output / 850 total
tokens. No complete advice or quality score was obtained. The partial
output also misrepresented the condition as an availability value and
did not preserve assertion/governing roles. The remaining five slots
were not dispatched. Preserve the seven original evidence files and
their manifest in live-observation-48078792748; no v1 retry or rescore.

ed44bc4b adds a separate grouped compact v2 wire version: flat envelope,
version-specific digest, concise semantic input, clearer ownership,
availability versus atomic-value instructions, explicit restriction
handling and canonical abstention. A known restriction is not missing
context. Existing scope/role/facet decoder and grouped comparison remain
unchanged. The original requests and gold are byte-identical to their
v1 pins. The v2 requests and scripted replies have distinct pins in
pins-v2.json; gold meaning and fixture bytes remain fixed. No special
cases for the observed model or fixture. Aggregate request bytes across
six slots 30,891 -> 28,053 (-9.2%); scripted response bytes 3,690 ->
3,654 (-1.0%). These are serialized bytes, not measured tokens.

For the next transport diagnostic only, allow 768 output tokens per
request, at most six generation attempts and one metadata request.
This is a prospective new experiment (wire and ceiling both change),
not a retry or continuation of v1, proof of a 192-token solution, or a
permanent production budget. Determine the actual complete response
cost and semantic errors before optimizing further. A lower output cap
cannot be certified from scripted bytes. No higher budget fallback,
automatic retry or release acceptance. The new protocol is offline-only
until a separately pinned one-shot CI successor route is reviewed.
The existing live runner remains bound to the original v1 runtime,
pins and one-shot history. R12/R14/R15 and runtime integration remain
open.

Validation: old and new loopback cohorts 6/6 and 3/3 scripted scores;
17 evaluation test groups (including archive and shared-error controls),
20 flat/compact plus 14 grouped contract tests, Core 393, selected
regression 29, identical 14 legacy replay rows, strict Clippy/fmt.
No real provider call during this change.

## Successor execution admission

The separate `scoped-feasibility-080-v2` manual target uses the
same runner and provider adapter with fixed v2 request hashes and a
768-token diagnostic ceiling. It requires the original failed run
48078792748 at its exact head and the pinned archive manifest, plus
exactly one current first-attempt dispatch. The original v1 admission
continues to reject any further v1 execution. The v2 path cannot submit
v1 requests, change the output ceiling, use a different slot, or admit
a third dispatch. Maximum six new generations and one metadata request;
cumulative ceiling across these two experiments is seven generations
and two metadata requests, including the archived incomplete v1 slot.
No change to semantic comparison or product budgets. No automatic
retry or paid fallback. Fresh #660 management observation remains
required before dispatch. The same prior cases are development
diagnostics, not independent acceptance data.

Validation: 19 provider-free evaluation groups, 13 workflow governance
groups, strict example Clippy and fmt. Complete and incomplete mock
sessions exercise both wire versions. Actual v2 results remain unknown.

## Second observation and source membership successor

Run 48086622516 at ce3272a6: F01-binding completed with HTTP 200,
586 input / 391 output / 977 total reported tokens. Relative to v1,
the first-slot input decreased 13.1%; v1 was incomplete, so total
or output-token efficiency is not comparable. v2 was structurally
invalid: the source claim at index 1 was simultaneously assigned
to assertion, global condition and governing references. The proposed
global scope also included claim-specific platform scope. The scorer
rejected the original reply; no repair, qualification or later slot.
The archive is preserved at dca79da2. The raw v2 remains rejected.

The separate v3 contract at e80682af assigns exactly one role per
original part and a list of claim memberships. The decoder inverts
memberships into the existing typed advice and derives global links
by construction. It neither drops invalid links nor repairs previous
replies. Global/local/claim distinctions, exact source bytes, full
scopes, all claims, unknowns, and old validation/comparison are
preserved. The role classification and proposed scopes remain model
advice, not independently verified semantics. Shared scope aliases
can still cause false agreement; the fixed gold control detects this
and R12/R14/R15 remain open. v1/v2 request pins are unchanged.
v3 uses the same cases and gold, new version-specific pins, and the
same diagnostic 768 ceiling. Six serialized request bytes total
28,053 -> 28,113 (+0.2%), scripted reply bytes 3,654 -> 3,962 (+8.4%).
The clarity/redundancy tradeoff is intentional, not token savings.

The fixed `scoped-feasibility-080-v3` manual target requires both prior
failed runs and their exact archived manifests, one current first
attempt, existing credential fingerprint and model revision. Old
targets remain closed to replay. Maximum six new generations and one
metadata request, no retry, no paid fallback. Cumulative maximum
across three experiments: eight generation attempts, three metadata
requests, including the two prior first slots. Use fresh #660
free-tier management observation before dispatch.

Only for this independent diagnostic, a fully accounted single-attempt
HTTP-200 incomplete/invalid model output is recorded as a failed slot
under the existing evaluation_failure_policy and the next distinct
slot may run. Each stage is independently scored; no invalid reply
is supplied to a later stage or used in a pair comparison. Any such
failure holds the entire cohort, even if all other slots pass.
Authentication, transport, billing/quota, unknown usage, unexpected
finish reason, evidence or budget errors still stop. Operationally
failed slots are recorded distinctly from undispatched slots.
The prior v1/v2 stop behavior is unchanged. The offline loopback
rehearsal remains fail-closed; the new continuation control is
separately mocked with the actual local scorer.

Validation: 32 provider-free evaluation test groups (including
both complete and failed independent slot coverage, prior archive
integrity, cross-version rejection, invalid membership and multi-claim
controls), 13 workflow governance groups, Core 393, flat 20, grouped 14,
related 29, identical 14 legacy rows, strict Clippy/fmt. No new provider
calls during implementation. v3 must be observed before further
wire redesign; no product integration or production budget change.

## Frozen research source and active-route retirement

Original executable research, tests and exact workflow are retained in Git
at `d2a8a7fea156faa8ba75284cbf1d3adebc76aeb2` (measured runtime
`cc5588e25924c55355041138c6447bb4521f2387`). The current product tree
no longer exposes or builds the experimental scoped advisory module,
example or its executable evaluation scripts. The exact v3 workflow is
retained as non-executable `frozen-workflow.txt`. The active shared
workflow returns byte-for-byte to the released 0.7.6 definition, without
any scoped v1–v3 dispatch choice or job. Existing unrelated routes remain
unchanged. All cases, request pins and original observations stay here.
Historical commands above describe the frozen revision only; no live
replay is authorized. Current CI verifies the archived hashes and absence
of the retired workflow routes instead of rebuilding rejected research.
