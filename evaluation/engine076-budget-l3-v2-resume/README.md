# Time-separated continuation of the third V2 budget-path observation

The full 99-file source artifact of run 47449375395 is immutable and
verified. Its original HOLD is not overwritten. Freeze all five
completed slots in their original order, including unsuccessful
baseline results and correct negative withholding. No cherry-picking.
The B03 candidate generation is already captured (727 total tokens,
361 output); its subsequent independent assessment returned HTTP 503.

Resume B03 only after the pinned candidate request is reproduced byte
for byte as a JSON object and its actual response is replayed. Require
exact equality of the failed independent assessment request before
making a fresh assessment call. Reconstruct the original logical call
and token accounting (including replay); use the original outer
bounded guard, a single-attempt native adapter, and at most one new
provider call for this slot. Never reuse the failed assessment or
expose an answer without normal independent verification. Then execute
B04 and B05, both arms, at the original per-slot limits. The five new
slots have at most 11 new generations and one metadata request, versus
18+1 for a full restart. All seven previously successful generation
responses from the source run are retained in the selected comparison.
Its failed request has unknown usage.

Logical comparison cost includes replayed and frozen observations
exactly once. Physical new usage excludes them. A tampered/missing
replay record cannot establish known new usage. Previous budget attempts
total 23 generations +5 metadata, 13688 known total tokens plus four
failed requests with unknown usage. Prospective combined upper bounds
34 generations +6 metadata. Output is a time-separated continuation,
not a fresh uninterrupted paired run; the same model revision and seed
do not guarantee identical provider behavior. All historical runs,
model/seed/cohort, baseline/candidate source pins, scorer, runtime and
original guards remain unchanged.

Offline: detached build, 8 candidate issue658 tests, original paired
rehearsal 10/10, 14 guard controls, actual prefix and historical
assessment-response rehearsal (not live) with complete request equality
and qualified target-only answer; a changed assessment request is
rejected before transport. Offline B03 rehearsal is saved separately
and is not a new observation. Four Python control tests cover immutable
inputs, admission/history, no approval/no network, successful simulated
continuation, revision mismatch, failed assessment, unsafe output and
replay-journal drift. No additional provider calls were made. Workflow
governance tests 12/12.

The existing manual workflow has a separate continuation target only;
workflow file count and credential surface remain unchanged. Exact
seven prior dispatches, source manifest, head, plan, new approval,
fresh free quota and billing-disabled attestation are required before
dispatch. No automatic retries, paid fallback, further continuation
authority or production resume API. New real-model evaluation is not
yet authorized or executed. Full integrated CI and independent final
release decision remain necessary.
