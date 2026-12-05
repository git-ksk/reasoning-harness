# Successful time-separated V2 budget continuation

Run 47455311670 (head 8a62dc9d4cce99cde7dd2dfb1ec9b0edbf985f77),
artifact 15903893947. ZIP SHA-256
0bf8a66e6c7466eabaaa5ae018e604cd51f4f0f0c834f4879a118f730bc2e8cc.
All 108 original files verified byte-for-byte and retained. Original
source run 47449375395 remains HOLD; no historical row or score changed.

Reconciliation: five frozen rows, one exactly replayed successful
candidate response and eleven new HTTP 200 generation responses.
The new independent assessment used the identical pinned B03 request;
the response was actually received in this run, not substituted from
the offline rehearsal. All five remaining slots completed; new physical
usage 6005 total / 1035 output tokens, one metadata request, no unknown
new usage or retry. The complete selected comparison comprises 18
successful logical generations / 10994 total tokens (including the
previously received prefix exactly once). Prior failed HTTP attempts
remain unknown usage and are excluded from logical paired costs, not
erased from cumulative physical cost accounting. Across all budget
attempts: 34 generation attempts, 6 metadata requests, 19693 known
total tokens plus four failed requests of unknown usage.

| Metric | Released 0.7.5 | Candidate 0.7.6 |
| --- | ---: | ---: |
| Structural correct | 3/5 | 5/5 |
| Supported-target completions | 1/3 | 3/3 |
| Negative withholding | 2/2 | 2/2 |
| Unsafe or unclassified displays | 0 | 0 |
| Logical generation calls | 9 | 9 |
| Total tokens | 5661 | 5333 |
| Output tokens | 1528 | 1472 |

Candidate total-token difference -5.79%, with unchanged logical calls
and greater supported-target completion. All three displayed candidate
answers were qualified target-only answers, not global Accept.
Independent assessment retained for B03 and B04, local exact receipt
for B01. B02 exhausted-budget withholding and B05 unresolved withholding
preserved. No broad accuracy/F1, latency or independent holdout claim.
The time-separated continuation is not a new uninterrupted paired run.
No citation-system test in this synthetic relay cohort; citation fidelity
is assessed separately in the operation slice.

CI fingerprint and model revision matched, billing disabled attested.
Temporary admission secret deleted. All 23 checks green at run head.
Rechecked full manifests, prior rows, request/response journal, HTTP
telemetry, logical and physical usage, strict scorer and exact runtime
identity without further provider calls. Original REVIEW_REQUIRED
status retained; see integrated review in
../../docs/engine-0.7.6-acceptance-658.md.
