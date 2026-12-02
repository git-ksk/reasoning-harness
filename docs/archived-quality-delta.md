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

The reference mode is deliberately limited to the pinned reference cohort.
The existing formal scorers and historical metric files are untouched.
The scored mode adds the pinned real24 v2 first-score archive:

```sh
PYTHONDONTWRITEBYTECODE=1 python3 scripts/archived_quality_delta.py --scored
```

Receipt, runtime proof, execution summary, original score origin, frozen
analysis, review method, encoding verification, report and independent
interpretation are independently pinned and cross-bound. The original
scorer and consumed corpus identities are preserved. This validates the
public archived documents, not the unavailable private raw/scored rows.
No scoring or provider invocation occurs.

Full-cohort P/R/F1 deltas are available only for the two complete helper
groups (Google and Mistral, 24/24 in both arms). Their recorded case F1
is 0.222222 -> 0.400000, not a successful quality gate. Google ordinary
has the same 23 complete cases in both arms, with recorded descriptive
F1 0.933333 in both; the full-cohort delta remains null. Mistral ordinary
has unequal complete subsets (15 versus 13), so no delta is reported.
Groq was not run: no inferred zero/perfect F1. The eight case-level
helper comparisons per provider are a reviewed subset, not all 24
raw rows. Operational usage, original citation counts and runtime
efficiency are separate from quality; safety is not certified.

Both modes remain scoped adapters rather than a general arbitrary report
comparator. Additional archives require their own pinned identity and
denominator contracts. #644 remains pending exact-head/post-merge
acceptance; no measured preparation-time savings are claimed.
