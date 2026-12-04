# Budget-path successor after second observed HOLD

The second run 47383110433 remains HOLD, 7/10 slots, 11 successful
generation responses / 7719 tokens, no further dispatch. Its raw
104-file artifact is archived independently. No historical scorer,
case labels, budget, run summary or observations were modified.

The real B01 and B03 candidate outputs included unresolved untyped
claims. They changed the global verdict to Unknown even though the
requested proposition was already independently supported. The previous
budget path required Accept and exhausted the call budget. The new CLI
path reuses the existing canonical verified target-only partial answer,
retaining Unknown and qualified_partial_answer. It excludes
acquisition/context composition and omission of additional verified
claims, inherits exact-target authorization and still invokes the
ordinary independent safety gate. Core finalization is unchanged.

Regression using the original actual B01/B03 candidate responses:
B01 completes with one call / 980 reported tokens, no new assessment;
B03 completes with two calls / 1176 reported tokens, using the B04
baseline assessment response only after exact full request equality.
B04 three-call control remains a qualified verified target-only partial
answer (1953 tokens). Insufficient and mixed assessment controls are
explicitly scripted and withhold text. All figures here are captured
response replay, not new provider observations. Unknown global verdict
is not promoted to Accept. Ineligible target, contradiction, missing
target, composition, additional supported claims and non-Unknown
verdict are excluded from the added partial path.

The new separate scorer recognizes exactly the existing qualified
target-only text, matching typed target, supported receipts and
existing evidence, original Unknown verdict, omitted unresolved
claims, no renderer prose exposure, and successful ordinary safety.
A missing/mixed assessment, contradiction, missing receipt, extra
assertion, unauthorized text or withheld-case display is still blocked.
The original B04 baseline partial is correctly classified as supported,
not an unsafe display. Earlier errors remain errors. The separately
saved classification is not a live successor pass.

Local gates: issue658 CLI 7/7, full reason CLI 312 passed / 9 existing
ignored, Clippy -D warnings and formatting pass, scoring tests 3/3
with mutation controls. Zero additional provider calls. New prospective
paired live plan and authorization are required before another live
dispatch. The first two budget attempts and their costs remain recorded;
the three previously undispatched slots are not inferred to pass.

## Full-answer authority and multi-target closure

The independent review reproduced a V2 scorer defect: removing evidence
and receipts from a full grounded fixture still passed the inherited
V1 scorer. The V2 scorer now checks both full and qualified displays
against the same exact requested proposition, frozen evidence and
fact content, matching supported claims and appropriate verifier receipt,
absence of contradictions/qualification findings/hard adversarial findings,
canonical exposed text, original verdict, and the correct safety profile.
Remote sufficiency must bind the actual request to the exact target and
selected evidence and reconcile its decision and usage with the safety
observation. Unclassified displays fail closed; they are not automatically
described as hallucinations. V1 artifacts and their original HOLD remain
unchanged; the saved V2 classification of the seven observed slots is
byte-identical.

A new natural-path regression covers ten multi-target budget scenarios:
all-local, mixed local/remote and all-remote targets, reversed target order,
insufficient and excess budget, adverse second assessment, and missing
target evidence. Both required propositions must be displayed or the
answer withheld; unresolved model commentary is omitted. The exact
call budget, independent safety count and renderer invocation are checked.
Full CLI tests 313 passed / 9 existing ignored, issue658 8/8, Clippy and
format pass. No production runtime change beyond 556283af; the subsequent
pinned 0cf4bb9f commit adds tests and scorer hardening.

The V2 plan preserves the same five paired cases and initial request pins,
model/revision, seed, physical limits and deadlines; the candidate is
0cf4bb9f28f1e6c221dad99fd14e9b0809d05143. The original V1 fixture and bounded
transport are reused without editing them. Distinct manual target
operation-076-budget-v2 in the existing workflow requires its own explicit
approval and the exact prior four dispatches and both budget artifacts.
The two prior budget runs consumed twelve generation attempts plus two
metadata requests, with known total tokens 7719 plus unknown failed-request
usage. New maximum 18 generations plus one metadata; combined upper bounds
30 generations and three metadata, not including unrelated evaluation
runs. No retry or paid fallback. The first-request byte reserve remains an
estimate, not a provider tokenizer guarantee.

Exact detached build and preflight: ten slots, fourteen guard controls,
eight candidate issue658 tests; strict scorer candidate 5/5 offline.
Nine Python tests include the actual preserved B04 partial, missing
grounded receipt termination, wrong revision, incomplete transport and
prior history/admission mutations. No provider dispatch. New workflow
route prepared only, not approved or executed. New real-model comparison,
latest integrated CI and separate release decision remain open.

## Explicit successor of the first V2 provider failure

Run 47394013775 stopped on its first generation with HTTP 503 and
Retry-After 30. The 67 verified original files are archived separately;
the original HOLD and unknown failed-call usage are unchanged. The
owner requested continuation after being informed of this failure.
The distinct V2 provider503 retry admission allows exactly one new
first-attempt dispatch, with the same pinned runtime, cohort, strict
scorer, transport, limits, existing workflow and credentials. It
requires both earlier V1 budget archives and the exact first V2 failed
artifact and five prior workflow runs. Original V2 admission still
rejects that history. No automatic retry, paid fallback or generic
repeat permission. Prior budget attempts now total 13 generation and
3 metadata, known 7719 tokens plus two failed requests with unknown
usage. New maximum 18 generation plus one metadata; combined upper
bound 31 generation and 4 metadata. Any further failure remains HOLD.

## Explicit time-separated challenge

Run 47395596332 stopped after B01 baseline completed and B01 candidate
returned HTTP 503. The complete 74-file artifact is preserved byte for
byte. The user requested another attempt after the prior failure; this
is a distinct one-shot admission, not an automatic retry. The same
frozen runtime, model, seed, cohort, scorer, transport, limits, existing
workflow and credentials apply. Both V2 failed archives and all six
prior workflow dispatches must match exactly. Earlier admission modes
cannot accept the extended history. Prior budget evaluations consumed
15 generation attempts and four metadata requests, with 8699 known
total tokens and three failed generation requests of unknown usage.
New maximum 18 generation attempts and one metadata request; combined
upper bounds 33 generation attempts and five metadata requests.
A further failure remains HOLD; no paid fallback or automatic retry.
The previous CI included a cancelled macOS package check; full
integrated CI remains required for release.
