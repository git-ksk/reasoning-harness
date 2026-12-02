# Archived quality delta reporting (#644, first slice)

Run from repository root, without credentials or provider access:

```sh
PYTHONDONTWRITEBYTECODE=1 python3 scripts/archived_quality_delta.py
PYTHONDONTWRITEBYTECODE=1 python3 scripts/archived_quality_delta.py --compact
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s scripts -p test_archived_quality_delta.py -v
```

Read-only adapter for the public 0.7.4 reference-client development cohort.
Reuses the #632 pinned observation/diagnostic adapter and #633 verified
checkpoint replay. The original archive manifests, case file, resume and
successor policies are hash-bound; case/arm/expected outcome, model, limits
and the two exact successor request identities are checked. It projects
original recorded structural verdicts, never invokes the scorer or Engine.
No arbitrary input file, model request, or release authorization is supported.
The existing CI runs the new tests without adding a workflow.

The original incomplete run (3/16 completed arms) remains incomplete.
The continuation completed 16/16 arms, with baseline 2/8 and candidate 6/8
structural passes. The integrated development view replaces only L3-06 and
L3-07 with the actual successor rows and retains the original separately.
This is a composite of candidate runtime versions, not a fresh paired run
of the final runtime: two newly observed assessments, six retained candidate
finalizations. The integrated structural passes are 2/8 versus 8/8,
six improved pairs, two unchanged, zero regressed; two successor rows
still carry the original semantic-review-required flag. Neither structural
success nor absence of citation failures establishes factual accuracy.

Per-case changes, observed diagnostic factors, artifact hashes, stages,
replay markers, logical tokens and citation flags are exposed. Aggregate
successful logical path costs are 16 versus 20 calls, 14,100 versus 16,268
known tokens. Physical usage is a separate historical ledger: 37 attempts,
30,368 known tokens, one unknown attempt. Do not add repeated prefix costs.
No clean paired latency is available. P/R/F1 remain null because no
formal score exists for this structural cohort; no fresh independent
acceptance, new calls or permission to release is inferred.

The first slice is deliberately limited to the pinned reference cohort.
The existing formal scorers and historical metric files are untouched.
A separate adapter is needed for existing archived scored ordinary-CLI
pairs, including authentication, scorer/gold identity, missing denominator,
and provider/track isolation. Do not compare heterogeneous report formats or
infer an F1 from structural flags. #644 remains open for that work and
exact-head/post-merge acceptance. No measured savings in human preparation
time are claimed.
