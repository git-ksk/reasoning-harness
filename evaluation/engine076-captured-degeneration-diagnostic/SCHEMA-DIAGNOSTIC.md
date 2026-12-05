# Conditional evidence binding: prospective diagnostic only

The prior seed/prompt experiment did not meet the exact-fact gate.
The original failed baseline request is unchanged except for its output
schema (seed 86102, 1024 output ceiling, same system and task).
Direct structured claims use an enum of observed fact keys as their
statement label; proposition and evidence_ids are explicit required
fields, evidence IDs restricted to supplied IDs, and direct bound
claims require at least one ID. Values are still strings, not prefilled
or enumerated. Model states do not establish verification authority.
The independent mixed control includes one structured observation,
one text-only observation and one unavailable typed hypothesis.
Nullable unbound claims and uncertain typed claims without evidence
remain representable. Neither diagnostic produces an accepted answer.
This is a narrow request-specific schema, not a production replacement.

Google's current structured-output guide explicitly states that
minLength/maxLength are stripped or ignored during constrained decoding:
https://ai.google.dev/gemini-api/docs/structured-output
Accordingly, do not claim server-enforced free-string length. The direct
branch uses supported enum; free statement length <=256 characters is a
local diagnostic acceptance rule only. Required/enum/anyOf/minItems
compatibility and actual model behavior still require measurement.
Exact local checks reject incorrect values, wrong/missing evidence,
duplicate or extra claims, incomplete JSON, and unverified right.value
assertions. An unbound claim with textual evidence is not a typed fact.
A positive result does not by itself prove all input classes are safe.

Plan 636bc274cbd1f7221c60c0350549eb9603cf469d38b24a1eccc6c19f40b6ef95.
At most two generations and one metadata request; 1024/request,
2048 total output, 64294 reported total, same revision and existing CI
credential, no retry, no paid fallback. Both controls are attempted
unless transport/usage/contract preconditions fail. Prior 39+10,
24901 known total tokens, five unknown failed usages; combined max41+11.
All twelve historical dispatches preserved. Old diagnostic module and
requests remain importable for immutable verification; its executable
entrypoint now selects the new scoped admission at this head. Existing
workflow route, Rust fixture, exact baseline and candidate untouched.
No release or acceptance credit. Any production change requires separate
design, regression and paired acceptance; no post-hoc seed selection.

## Read-only preparation

From the repository root:

```sh
PYTHONDONTWRITEBYTECODE=1 python3 evaluation/engine076-captured-degeneration-diagnostic/readiness.py
```

This consolidates repository alignment (actual remote ref), CI, all
historical run identities, immutable plan/archives and diagnostic scope.
No live permission is granted: quota verification and the established
execution admission remain separate. No provider calls, secret writes,
workflow dispatch or automatic retry. The predecessor plan is verified
once per schema-plan verification and its verified requests are reused
instead of rereading the same archives repeatedly. Existing request
hashes, runtime, safety/scoring rules and live admission remain unchanged.
