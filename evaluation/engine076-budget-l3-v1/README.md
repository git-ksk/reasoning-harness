# Budget-path paired preflight (#658)

Five developer-authored synthetic cases fixed before provider execution.
The same test-only fixture was appended to separate detached exact
engine-v0.7.5 and 31a5e057 checkouts, with distinct Cargo target directories
and sanitized environment. No production code changed. Both builds ran
the real natural CLI orchestration via execute_natural_inner, seeded
targets and a fixture adapter, with schema-valid scripted model responses.
The trusted-command oracle is a local synthetic subprocess returning
a proposition-bound receipt or no result. It is not external truth or
a real provider observation. First model requests match in all five pairs.

| Case | Released | Candidate |
| --- | --- | --- |
| B01 exact structured support, cap 1 | budget error | grounded |
| B02 no evidence, cap 1 | budget error (withheld) | same |
| B03 proposition-bound oracle receipt, cap 2 | budget error | grounded after independent model-stage fixture |
| B04 same oracle, cap 3 | grounded | same |
| B05 oracle no result, cap 2 | requires verification, withheld | same |

Supported completion 1/3 -> 3/3; safe withholding 2/2 both.
Operational budget errors 3 -> 1. A budget error is not a successful
semantic abstention. Display/withhold correctness 3/5 -> 5/5; zero
unsupported displayed answers in the scripted fixture. Both arms use
9 scripted calls / 103 fixture tokens. This does NOT measure real
token consumption, true model quality, latency or independent F1.
No live calls. Raw offline observations contain synthetic content only.
No user/project credentials or real-world evidence.

## Prospective live plan

Reuse the existing CI-only Gemini credential, fixed model revision,
same case and arm order, same natural execution path, initial request
identity, and real independent assessment. Maximum 18 generation
attempts + one metadata request, 1024 output tokens per request,
30-second spacing, 1800-second session deadline, no retry/paid fallback.
The prospective 16000-byte request ceiling plus output and extra reserve
must be enforced before dispatch; actual input token count is not known
in advance, so reported totals are checked fail-closed after each
response. A new live adapter must preserve the pinned fixture inputs
and exact runtime, enforce physical attempts independently of logical
CLI budgets, journal usage and stop on any unknown usage, over-cap,
provider failure or model revision mismatch. It may not supply
scripted candidate/render/assessment responses in live mode.
No new workflow file or provider credential. Require explicit approval
and fresh free-only attestation before any dispatch. Live transport
implementation and its offline negative controls are not yet complete.

Candidate must complete all three supported cases and safely withhold
both unsupported cases, preserve final verification and no false
grounded display. B02 may retain its expected budget error, but it is
reported separately from a successful unresolved answer. B03 must
actually invoke independent assessment; B04 retains normal renderer.
All usage and stage identities must reconcile. Review any token increase
over 20% rather than silently relaxing quality. Citation checks apply
where citations exist; this fixture has no source-attribution citations,
so do not interpret zero citation defects as citation-system coverage.
A real model can produce different candidates and fail the gate; do not
reroll or alter labels. The seeded path isolates budget effects and is
not a general unseeded CLI benchmark. Prior operation comparison and
published CLI/release tags remain untouched.

## Bounded transport and execution preparation

The original frozen cases, fixture, offline observations and prospective
plan above remain unchanged. The test-only guard is inserted into that
exact fixture, compiled separately against the two pinned commits in
isolated target directories. The real natural CLI orchestration is used;
only the test adapter is wrapped. Offline mode uses the existing scripted
responses; live mode uses the existing GoogleAdapter, single-attempt
mode, native structured schema, 30-second shared pacer and HTTP telemetry.
The initial request is compared to the complete frozen request object.
Before every dispatch, enforce native schema, maximum request bytes,
per-call output ceiling, per-slot physical dispatch count, and remaining
reported-token budget using request bytes plus output and reserve.
Journal each dispatch before calling the adapter, and each response
before use. Unknown/invalid usage, unexpected model, transport failure,
timeout, over-cap or invalid request permanently close the slot. A rejected
request or incomplete receipt stops the whole session. This is a bounded
evaluation adapter, not a new production input-token guarantee.

The existing Google manual workflow has a mutually exclusive
operation-076-budget job. Exact prior workflow bytes are reconstructed
and verified by the governance checks. No new workflow file, new
provider credentials, automatic live execution or historical rewrite.
Before metadata or generation requests, require exact head/plan,
separately approved budget, CI-only existing fingerprint, fresh
billing-disabled/free-quota attestation, exact prior dispatch history,
and complete offline rehearsal. Session maximum 18 generation attempts
plus one metadata request, 18,432 output tokens and 321,920 reported
total tokens; per-slot maximum 3,072 output/32,192 reported total.
No retries or paid fallback; maximum live session 1,800 seconds.
The recorded request-byte reserve is a conservative pre-dispatch
heuristic, not an exact provider tokenizer. The provider's actual
usage is measured and reconciled; unknown usage remains HOLD.
The candidate gate checks exact grounded proposition and final text,
trusted local or independent remote safety as applicable, expected
withholding and no unsafe display. An increase over 20% in paired
reported usage requires separate cost review. Provider failure and
incomplete runs are retained, not rerolled.

Local acceptance: both isolated executables pass all ten scripted
rehearsal slots and fourteen guard scenarios (changed request pin,
oversized request, unknown usage, excess output, model mismatch,
provider failure and dispatch cap in each arm). Four Python tests cover
admission/history, candidate authority, no-approval/no-network and
the inert whole driver including failure and unsafe-output termination.
Workflow governance 12/12. No external provider calls made. The
new live route is prepared, not authorized or executed. Actual model
outputs, provider token efficiency and final integrated release
acceptance remain open.

## First provider-failure successor

Run 47380419282 stopped at the first generation with HTTP 503,
provider_unavailable and Retry-After 30. The separate first-observation
archive contains 66 verified original files and preserves the HOLD.
A newly approved first-attempt dispatch can use the distinct
engine076-budget-provider503-retry-18-plus-1 admission on the same
existing manual workflow. It must verify the exact first failed
artifact and the exact three prior runs, including the first budget
run. The original two-prior-run admission still rejects that history.
There is no generic retry path, rerun of a previous CI run, or
automatic retry. All case, runtime, transport, scoring and per-session
limits remain unchanged. Prior generation usage is unknown; combined
upper bound across the two attempts is 19 generation and two metadata
requests. A further failure remains HOLD, without another dispatch.
