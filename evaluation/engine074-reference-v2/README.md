# Engine 0.7.4 reference-client v2 — native schema transport correction

The first immutable v1 run [46697900901](https://github.com/git-ksk/reasoning-harness/actions/runs/46697900901)
passed Linux paired builds, candidate 8/8 offline and billing/key/model admission.
Its first released-Core advisory received HTTP 200, one attempt, status completed,
928 input + 4 output = 932 total tokens, and the empty JSON object. Both binding
fields were missing; strict parsing stopped the cohort. Zero of 16 arms completed.
No live quality score exists. The original tag, source, fixture, logs and verdict
remain unchanged. Selected original public synthetic observations and their
hash manifest are in `prior-v1/`; the original artifact retains the full record.

## Prospective v2 change, fixed before any new generation

- Same exact released/candidate runtime, same public synthetic eight cases,
  labels, seeds, provider/model, budgets, call order, relevance and finalization
  contracts, source spans, citations and acceptance criteria as
  [v1](../engine074-reference-v1/README.md).
- The v1 client embedded a full schema in prompt text but sent a native provider
  schema of only {"type":"object"}. The v2 client sends the original typed JSON
  Schema through the existing adapter; each stage requires its exact set of
  required fields and a closed object. This is a transport correction, not a
  guarantee of provider compliance or a change to Engine logic. No response
  repair, retry, schema downgrade, provider swap, or paid fallback.
- The new one-shot tag `eval-engine074-reference-v2` and separately frozen
  policy/runner preserve the v1 failure. This is a successor development
  comparison on the same cases, not an independent fresh holdout. Do not rerun
  the v1 tag or replace its incomplete observation. All new failures remain
  observable and stop the cohort. Partial usage is reported from HTTP and
  stage journals, separate from completed-arm accounting.
- Preflight builds both pinned Engine versions in fresh separate targets,
  verifies exact initial request hashes and native-schema transport in both
  arms, and retains the deliberately optimistic fixed-advisory controls:
  released 2/8 and candidate 8/8, zero provider calls. Explicit tests verify
  empty-object rejection and required schema fields. Original evidence,
  semantic scoring and safety gates stay unchanged.
- One CI-only Gemini 3.5 Flash-Lite credential; current billing-off and quota
  attestation, matching fingerprint and metadata GET before any generation.
  Max four calls per arm/64 for 16 arms, single attempt, shared 30s pacing,
  1024 generated tokens per call, 4096 output/32192 total tokens per arm,
  2700s per arm. Same conservative observed-quota reserve and stop rules.
  New run requires a fresh one-shot admission; no automatic recovery.
- The eight candidate results must all satisfy the fixed fact/withholding,
  citation and safety requirements. Review actual Japanese output against the
  original source, and paired calls/tokens/time (investigate aggregate increase
  above 20%). Operational failures are not correct abstentions. Structural
  runner success alone is not final quality acceptance, formal independent
  certification or CLI adoption.

No external application data or implementation is included. Release remains
HOLD until applicable live, semantic, efficiency, separate review and CI gates
are satisfied.
