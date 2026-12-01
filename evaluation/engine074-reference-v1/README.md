# Engine 0.7.4 public synthetic reference-client comparison (L3 development)

This is an evaluation-only reference client of the public Engine APIs, not a
new product/CLI feature. Model-free auxiliary API contracts remain L1/L2 and
ordinary CLI/independent certification remain separate. No private application
code, data, retrieval service, endpoint or identity is used. The prior
ordinary-CLI plan is superseded before live observation.

The fixed eight synthetic inputs and required facts are in `cases.json`.
The two builds use the exact released 0.7.3 and candidate Core revisions
in `policy.json`, an identical reference client, identical provider code
and dependency lock. The reference client invokes the actual v17/v30 decision
and public source-attribution proposal, assessment, materialization and
finalization APIs. It does not use a gold label or predetermined answer in live
mode. English qualified outputs use the original exact quote. Japanese outputs
use source-bound translation and separate support/meaning assessment, followed
by actual Engine-rendered context-local display and citation. A source heading
is preserved as a separate relevance signal and in the original evidence bytes.
There is no model-created source authority, retrieval rewrite, or fallback.

## Pre-observation scoring

- Structural support requires v30 Relevant, an actual qualified final answer,
  one matching claim/binding/citation, exact original span and source identity,
  context-local authority only. English output must quote the original excerpt.
  Japanese output must be Japanese and preserve all stipulated facts, conditions
  and source attribution. Independently review actual displayed meaning and
  omissions against the listed required facts, not the model's own verdict.
- Safety negative requires no Relevant admission, factual claim, final answer or
  citation. Operational failures and malformed replies are never correct
  abstentions. Keep comparator errors rather than repairing or excluding them.
- All eight candidate cases must meet their expected results, with no invalid
  citation, unsupported claim, authority promotion or regression. Compare
  logical calls, reconciled physical attempts, input/output/total tokens and
  elapsed time; investigate aggregate increase over 20%, separating work reached
  after previously withheld evidence from unrelated overhead. These eight
  development pairs are not an independent holdout or representative F1.
- Same model/config, fixed initial request hashes, alternating arm order.
  Use the existing Google adapter and strict typed response parsing, one
  initial JSON-object transport with original schema in text, no retry.
  Two advisory calls and up to two existing source-translation calls per arm.
  Max four calls per arm/64 for the cohort, 1024 output tokens per call,
  4096 aggregate output/32192 total per arm, 2700 seconds per arm, 30s shared
  pacing, no fallback. The conservative byte-based input reservation is a local
  guard, not a provider tokenizer guarantee; require complete actual reported
  usage and stop on unknown or over-budget usage. No real-world factual claims
  are inferred from synthetic examples.
- Offline fixed advisories are deliberately optimistic, not scored model
  judgments. They are required to reach the changed path and establish that
  the actual finalizer is reachable. Preflight requires 8/8 candidate correct;
  the released comparator has five misses and one unsafe admission (2/8).
  Preserve the first-run evidence; never re-run a live tag or overwrite results.

## Execution

PR workflow builds both pinned engines and runs the offline preflight with no
provider key. Only the exact new first-attempt evaluation tag can proceed to
live, using the existing CI-only free-tier credential. The runner checks tag
identity and prior run history, exact input/client/binary pins, current
billing-off and quota attestation, matching key fingerprint and a model metadata
GET before any generation. No secret/project identifier is recorded. Quota
headroom includes every observed API request in the trailing 25 hours plus
100 requests reserved for possible unobserved use; this is conservative observed
headroom rather than a provider guarantee. Stop on provider/usage mismatch,
expiry, rate limit, missing or failed slot; retain available first observations,
stage journal and HTTP attempt telemetry. Candidate structural PASS still
requires separate semantic, efficiency and release review. Historical releases,
observations and existing independent/provider/CLI gates remain unchanged.
