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
