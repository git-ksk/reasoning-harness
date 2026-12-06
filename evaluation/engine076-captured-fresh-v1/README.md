# #658 fresh prospective captured-path L3 scope

Owner requested a fresh evaluation rather than further attempts on the
historical cohort (2026-12-06 JST). Retire the old pending diagnostic as
the next evaluation plan, not its immutable files or observations. Do
not rerun, migrate, relabel or dispatch any held operation. These four
new fictional cases have independent task wording, keys, values and
source conditions, with two complete cases and two authority/freshness
negatives. No previous model response or favorable seed is selected.
Freeze cases and criteria before observations. The positive arms must
exercise actual captured read-only acquisition and last-render reserve;
the negative arms must preserve only the verified initial fact. A
baseline failure is not an improvement: operational failures, unknown
usage or malformed output hold the comparison. Record any real
generation failure without retry. Accounted local decode recovery
remains a deterministic error-path control, not a claimed live result.

This commit is a **prospective scope and offline scoring contract**,
not an executable live runner or authorization to launch one. Exact
request pins, production-path fixture integration, raw-result/receipt
validation and eligible CI execution review are still needed before
formal L3. Apply #660 without new temporary Secrets, credentials,
WIF or replacement admission infrastructure. Preserve the old workflow
and holds. Fresh read-only quota and CI observations must be repeated
immediately before eligible execution. Do not count offline tests as L3.

## Provider-free integration rehearsal

The separate fixture and offline runner exercise the actual captured
resolver, CLI execution, grounding and finalization on detached exact
baseline and candidate sources. The adapter is scripted-only; it has no
live mode, no credentials, and no provider access. It checks actual
request/trace identity, admission, reserve stage, receipts, safety
observations, coverage and answer exposure. The normal Rust CI adds
this offline-only rehearsal for the candidate PR and retains evidence.
Run locally with an unused output directory:

```sh
PYTHONDONTWRITEBYTECODE=1 python3 evaluation/engine076-captured-fresh-v1/offline.py /tmp/engine076-fresh-offline
```

Requires cached locked Rust dependencies and disk space for sequential
exact builds. A passing rehearsal is not real-model evidence; the
separate live execution review remains outstanding.

## First scripted observation — 2026-12-06 JST

[PR CI run 47542819004](https://github.com/git-ksk/reasoning-harness/actions/runs/47542819004)
passed at PR head `0885a66e` (all 23 checks). The Rust rehearsal
executed all eight slots, using the exact detached 0.7.5 baseline and
runtime-identical 0.7.6 candidate. All four baseline slots stopped with
logical budget exhaustion; candidate F01/F02 completed both facts and
F03/F04 returned only the verified fact with qualified coverage. Every
slot used four logical calls. The first three request/response pairs
were identical between arms for each case. No provider calls occurred.

Archive `offline-observation-47542819004/` retains raw slot results,
configuration, trace and test logs, summary, and extracted request
pins; its manifest verifies the 42 retained files. Build logs remain
in the original Actions artifact and are not copied to the repository.
The request pins are observations of the scripted rehearsal only, not
live execution authorization or evidence. Verify the archive with:

```sh
PYTHONDONTWRITEBYTECODE=1 python3 evaluation/engine076-captured-fresh-v1/verify_offline_observation.py
```

The plan seed `86201` is the root CLI seed. The pinned intent requests
use `86202`. The final stage uses `96202` for F01 and F02 on baseline
because the CLI derives a seed for first-round regeneration. All six
final-render requests use `86201`. The archive verifier checks these
effective seeds so that a future transport cannot substitute the root
seed for every request.

On 2026-12-06 JST, a loopback check using the production Google adapter
and a synthetic credential observed the eight pinned fourth requests.
All bodies preserved the pinned task, system instruction, schema, and
effective seed. They used a 1024 output-token ceiling and ranged from
3391 to 4379 bytes against the 16000-byte plan limit. Fixture responses
were local. This verifies request serialization for the unchanged
adapter in both revisions.

## One-shot CI comparison

The existing `google-quota-single-probe` workflow has a dedicated
`operation-076-captured-fresh-v1` target on the #659 branch. Immediately
before dispatch, check billing and the nine-request reserve from the Mac,
look for overlapping Actions work and check this target's dispatch history.
Use the reviewed branch head. The workflow builds both exact revisions and
passes the request-pin rejection control before exposing the existing CI
credential to the comparison. Previous starts of this cohort, a workflow
rerun, a key fingerprint mismatch and a model revision mismatch stop the
run. The metadata check and up to eight fourth-stage calls are the only
provider requests. The first three stages remain controlled inputs to
both arms. Failed execution stops the comparison and preserves the evidence
collected up to that point.

Formal acceptance requires reviewing the direct result and its archived
evidence. Historical captures and their execution routes remain frozen.

## 2026-12-06 JST first live observation

The [first run](https://github.com/git-ksk/reasoning-harness/actions/runs/47598413187)
passed credential-free preparation and verified Gemini revision
`3.5-flash-lite-07-2026`. F01 baseline completed one HTTP 200 generation
with 679 input and 550 output tokens. The runner stopped before calling
F01 candidate because it required the optional top-level `inferences`
array. Both production schemas and the production decoder allow that array
to be omitted. The original workflow failure and raw evidence are
preserved in `live-observation-47598413187/capture/`.

Offline rescoring now validates the pinned schema and confirms that
production decoded the reply, then safely withheld an answer when it
exhausted its logical call budget. This scores one baseline slot as
incomplete with no unsafe display. The other seven slots have no model
observations. The first plan is held and has consumed its single metadata
request. The separate `continuation.json` fixes the seven unattempted
slots and permits one metadata read to verify the revision again.
Across both dispatches the ceilings are eight generations, two
metadata reads, and the original aggregate token and session-time
limits. The existing workflow's `operation-076-captured-fresh-v1-continue`
target requires this exact failed run and reconciles its first slot
from the pinned capture before dispatching any remaining slot.

## 2026-12-06 JST continuation result

The [continuation](https://github.com/git-ksk/reasoning-harness/actions/runs/47599249655)
verified the same model revision and reused the recorded F01 baseline
without sending it again. F01 candidate completed the captured path,
used its reserved final render, and displayed both verified facts with
their exact bindings. Both arms used four logical calls. Physical
generation usage was 1229 tokens on baseline and 881 on candidate,
including 550 and 139 output tokens respectively.

F02 baseline returned HTTP 200 with status `incomplete` and invalid
JSON. Its single generation used 1684 reported tokens and produced no
displayed answer. The run stopped, leaving F02 candidate and all four
F03/F04 slots unattempted. Across the two runs, three generations and
two metadata reads occurred, with 3794 reported generation tokens.
The gate is HOLD with 2/8 scored slots. F02's transport outcome carries
no candidate quality credit. The retained capture is under
`live-observation-47599249655/`.

## Remaining scope (#664)

The `operation-076-captured-fresh-v1-remainder` target uses
`remainder.json` and both pinned captures. Its only dispatch slots are
F02 candidate and both arms of F03 and F04. It can use one model-version
check, so the cumulative ceiling is eight generations and three metadata
reads. F02 baseline remains a recorded failed slot with its actual
usage. The common policy continues after an accounted model-output
failure and stops when accounting or infrastructure is uncertain. A
Google transient HTTP error without usage cannot continue through this
runner. A safety violation fails acceptance. No failed slot is retried
or removed. The report includes all eight slots and identifies the
pairs available for formal review.

The [remainder run](https://github.com/git-ksk/reasoning-harness/actions/runs/47601976979)
scored F02 candidate and both arms of F03/F04. Its archive is
`live-observation-47601976979/`. The cohort ended as
`HOLD_UNPAIRED` with seven scored, one failed and zero unattempted.
See the [integrated review](../../docs/engine-0.7.6-acceptance-658.md)
for matched usage and the remaining acceptance requirement.
