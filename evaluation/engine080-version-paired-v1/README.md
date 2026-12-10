# Engine 0.7.6 versus 0.8.0 paired live diagnostic

Owner requested acceptance relative to the released 0.7 series, measured
with both Gemini 3.5 Flash-Lite and GPT-OSS 120B. Baseline is exact
`engine-v0.7.6` (`741b7b37aa5bf3e5b23ec28472e8637887546ec2`); candidate
Engine sources are identical to `67ae565683667052b608ee5693f2ae448dd337a3`.
Both arms compile the same generated evaluation-only bridge from the
existing identical reference-client source. The bridge does not change
Engine logic or replace answers with fixture gold. Both arms receive the
same frozen 14 source-scope cases; first two request hashes must match the
original baseline. Alternate arm order; actual independent model calls.
No synthetic gold sent to providers. Offline preflight reproduces the
scripted 7/14 -> 14/14, zero provider calls. This is not live evidence.

Google uses native Interactions schema, seed and temperature; Groq uses
strict closed schema, medium reasoning, temperature 1.0 and the same 1024
completion limit per call as the reference path. Settings are fixed
within each provider, not claimed equivalent across providers. Maximum
120 generation calls and 120000 observed tokens per provider, 6s Google /
15s Groq minimum pacing, no retry or fallback. Google local management
observation rechecked billing disabled and unlinked, limits 500 RPD/15
RPM/250k TPM, 168-hour aggregate 228 plus 120 planned plus 100 reserve.
Groq uses the previously observed free-limit-compatible credential;
remaining TPD and current billing status are not independently verified.
Stop on transport/quota/accounting failure and preserve partial evidence.

Compare structural answer/citation correctness, unsupported exposure,
logical/physical calls, known tokens, latency; inspect actual Japanese
translations against source independently before final semantic scoring.
The 14 cases are known development controls, not independent holdout.
After these, try the exact previously captured AWS Versioning workflows
complete section, only if full source and section hashes still match.
Record source URL/digests and separate outcomes. This is fixed-source
reference-path E2E, not production acquisition/retrieval acceptance.
No private consumer data, production changes or release action.
