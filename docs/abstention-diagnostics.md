# Target-level abstention diagnostics (#632)

## Reproduce

From the repository root, with Python 3.10+ and no credentials:

```sh
python3 scripts/abstention_diagnostics.py --compact
python3 scripts/abstention_diagnostics.py
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s scripts -p test_abstention_diagnostics.py -v
```

The standalone read-only projection consumes the exact archived reference-client
observations (manifest digests and all listed file digests checked), their
original summary rows, stage request hashes, HTTP events and recorded usage.
It writes only to stdout. It does not invoke the Engine, import a historical
runner, call a model, regenerate a score, or alter a final answer. Existing
recorded logical totals and physical accounting are separate; replayed prefix
usage must never be added to physical attempts. Missing usage is null or the
original explicitly incomplete ledger, never zero by default.

## Contract and inventory

The mapping uses exact typed signals from Core evidence_relevance,
semantic_decidability, answer_safety, resolution, investigation stop reasons,
source_attribution finalization and guard reasons; the CLI acquisition_coverage
View/Snapshot and reference-client stage/failure/HTTP contracts. The original
source/target/evidence IDs, raw codes, stage hashes, finalization status and
archive hashes remain inspectable. Other known but noncausal codes and unknown
codes are retained as signals rather than forced into a reason family.
Multiple observed and documented factors may coexist. A safety signal is not
proof of correctness. No expected outcome means no quality adjudication.

For the reference cohorts the historical structural result and prospective
expectation are retained verbatim. Expected withholding is a scoped developer
control, not a fresh independent judgment. A missing expected supported answer
is a development investigation candidate, not an independent over-refusal
verdict. Qualified partial finalization does not necessarily mean the fixture
was incomplete; factual coverage, when present, remains separate. The
reference-client archives do not contain ordinary CLI acquisition coverage or
all Core safety/authority telemetry. The acquisition adapter uses matching
target IDs and existing dispositions; a missing target/plan is unknown, not
evidence that acquisition failed. Explicit target-level coverage and other
typed signals are tested with synthetic records. The initial adapter is not a
general ingestion tool for arbitrary user/session/provider traces; no new
production telemetry or API is introduced.

## Saved observations (not new evaluation)

| Run | Planned slots | Displayed | Withheld | Operationally incomplete | No observation |
| --- | ---: | ---: | ---: | ---: | ---: |
| 46701549933 | 16 | 1 | 2 | 1 | 12 |
| 46761785316 | 16 | 4 | 12 | 0 | 0 |
| 46768998395 | 2 | 2 | 0 | 0 | 0 |

Cohorts overlap and must not be summed. Display count is not correctness.
The original incomplete run and original HOLD 6/8 candidate cohort remain
unchanged; the two-call successor completes the integrated 8/8, not a new
independent 8-case observation.

- L3-06/07 candidate: admitted source, translation stage, then
  transform_rejected=true without assessment or displayed answer. Exact
  CurrentStateExpansion is from the documented reproduction, not a code
  present in the original observation. Both successor arms display; their
  first three stages are replayed, fourth newly observed.
- L3-02 candidate: original reason codes include
  local_qualification_disagreement and model_ambiguous. Contradiction is
  documented fixture context, not a fabricated runtime conflict code;
  conflict_target_ids was empty. The baseline incorrectly displayed after
  continuation, as recorded by the unchanged score.
- L3-02 baseline first attempt: HTTP 503 / ProviderUnavailable on
  qualification; not semantic abstention. 8 physical attempts and 5931
  known tokens in original run, one attempt with unknown usage. Final
  combined record: 37 attempts, 30368 known tokens, still one unknown.
- Continuation: 10 non-displayed slots have observed semantic disagreement,
  two observed transform rejection, one documented contradiction (overlaps
  semantic disagreement). This is a targeted cohort, not prevalence in
  production or proof of a remaining current-runtime defect.

## Next decisions

#491: distinguish genuine acquisition gaps from semantic disagreement before
proposing reacquisition. No new acquisition/retry or semantic change justified
by these historical counts; the two demonstrated transform failures were
already corrected in 0.7.4. #634/#635 remain subsequent measured work.
More complete source-specific adapters require actual saved typed traces;
do not infer hidden causes from a generic ambiguous disposition.
#531/#620 independent and provider acceptance are unchanged.
