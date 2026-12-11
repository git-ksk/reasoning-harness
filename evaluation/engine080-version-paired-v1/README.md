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

## Groq continuation (2026-12-11)

Run 48669245155 stopped before dispatching baseline P04 qualification:
remaining TPM 6638 versus conservative reservation 6666. No HTTP 429.
15 successful responses / 21983 tokens are preserved in the hashed
archive (`268b715e1d317eb3676e7032c7425799da3bfaa9f3eb7745e14dc9791b38efb4`).
Reconstruct both pinned clients and replay the exact saved responses locally
before continuing. All 15 initial calls are reused, not resent; seven
complete prior case observations must reproduce their prior scores.
Use the reported TPM reset duration plus 2s margin when remaining capacity
is insufficient, minimum 15s; missing/invalid reset uses a full 65s window.
For requests whose byte-bound exceeds 8000 only, use the official GPT-OSS
base tokenizer with a conservative estimate (twice serialized wire token
count + 512 framing + 1024 completion). The estimate is not a guarantee
of server accounting. Validate against archived actual usage and stop on
underestimation. No relaxed HTTP or daily limits, retries, or paid fallback.
Prior and new calls share the same original 120-call/120000-token cap.
Current daily token headroom remains unknown; no billing changes. Gemini
is not repeated. Real source remains hash-pinned and may be held if the
source changes, tokenizer is unavailable, or budget is insufficient.

## Evaluation evidence regression gate

The continuation (48678319445) reused 15 observed responses and obtained
six more before a single HTTP 400 (P06 candidate qualification). Total
physical attempts 22, successful responses 21, known tokens 30984. The
error body was discarded by the old status gate; its 202-byte length is
recorded, but its cause and billed usage are unknown. The immutable
archive is pinned by SHA-256
`38edb54e897d67d7574baf2ccf7873e5e6df96e3832eef71917728da49d532e6`.
Never infer the error classification retroactively or resend successful
observations. A new explicitly admitted continuation is needed; this
infrastructure repair does not authorize a provider call.

All active 0.8 diagnostic/paired Groq paths use the shared one-shot
transport and evidence recorder in `scripts/evaluation_provider_evidence.py`.
Google Interactions and GenerateContent use the same recorder before
response gates. HTTP errors retain status, captured length and SHA-256,
allowlisted provider code/type/status and diagnostic message fragments,
truncation, failed-generation presence and reported usage (or unknown).
Arbitrary error text, echoed inputs, credentials and failed generation
content are deliberately not published; an unknown error may remain
unclassified. HTTP-200 invalid envelopes and model outputs have distinct
records. Guarded-but-undispatched slots are not unknown billed attempts.
The paired driver accounts valid reported usage on failed calls once and
keeps physical evidence separate from logical results. Historical archives
and all request/model/Engine/scoring pins are unchanged.

Normal PR CI has a provider-free mandatory failure-evidence regression
step guarded by workflow governance. Tests exercise actual transport
callers with mocked HTTPS, HTTP 400/401/402/429/503, oversized and invalid
responses, timeout, secret omission, no retries, known vs unknown usage,
and prior archive integrity. The prior 15-response replay is reproduced
without network calls. No paid fallback, quota or release policy change.

## Explicit HTTP-400 recovery

The second archive has 21 successful replies across 22 physical calls.
Replay all 21 locally, verify the same 10 completed case scores, then
verify the next request is the exact previously failed P06 candidate
qualification (wire SHA-256
`425eaa36969e990820bb8a983acf74eb118bab7fcc1fe633c7028ea88f9cda73`).
One explicit dispatch may repeat that failed request after the evaluation
infrastructure fix, with the same model, input and schema. No automatic
retry on another failure; successful prior calls are never resent.
Reserve 6618 tokens for the historical unknown usage in the combined
original 120000-token budget (conservative bound, not actual usage).
The cumulative count retains all 22 historical physical attempts and the
historical accounting remains incomplete even if the next request succeeds.
The new manual route requires a successful normal PR CI for the exact
HEAD before any live credential-backed calls. The offline rehearsal must
reconstruct 21 replies and stop at the exact failed request with zero
new API calls. No Engine, scoring, fixture, model or fallback change.
