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
