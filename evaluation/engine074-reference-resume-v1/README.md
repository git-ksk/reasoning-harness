# Engine 0.7.4 reference v2 — bounded continuation after HTTP 503

The original v2 run [46701549933](https://github.com/git-ksk/reasoning-harness/actions/runs/46701549933)
passed native-schema preflight. It completed three arms before the released
L3-02 qualification request received HTTP 503 / ProviderUnavailable /
Retry-After: 30. Seven successful responses account for 5931 tokens; the
eighth physical attempt has unknown usage. The first run remains HOLD,
including its original failure, observations, and tag.

## Authorized continuation (2026-12-02)

Preserve L3-01 baseline, L3-01 candidate, and L3-02 candidate byte-for-byte.
The original completed outcomes are not measured or scored anew. For the
interrupted L3-02 baseline, replay only the original successful binding response
(729 tokens) under its exact request, case, stage, model, usage and source
identity. Reconstruct the exact same next qualification request; admit one
new single-attempt request only after the original Retry-After has elapsed.
All other 12 arms have not started and retain their original order. No automatic
retry, no response repair, no fallback, and no other previously completed
request is re-sent. A further provider or usage failure stops this continuation.

Both original Engine revisions, provider code, cases, gold, prompts, source
spans, native schema, seeds and acceptance thresholds remain fixed. Build
both arms separately, compare every initial request hash against the original
preflight, verify the original artifact manifest and HTTP journals, and run
an offline exact-prefix control before admission. The reference client checks
the replayed request object and response contract again. The only replayed
stage is the successful original binding of L3-02 baseline; no synthetic
response is substituted into a live arm. The original failed attempt is not
erased or counted as a correct abstention.

The new CI-only one-shot tag retains the original run and records each new
physical attempt. At most 49 new calls (1 + 12*4), at most 57 combined with
the eight original v2 attempts, within the original cap of 64. The failed
attempt's usage remains unknown; conservatively reserve 7397 tokens (5349
request bytes + 1024 output + 1024 margin) and 1024 output tokens within
the existing arm cap. The interrupted arm's remaining time limit subtracts
59808 ms of original active arm time. The reserve is a local budget guard,
not a known provider token count. New attempts must have known usage;
combined usage remains explicitly incomplete. Report successful logical
path costs, failed attempt overhead and resumed elapsed time separately;
do not represent split-run wall time as an uninterrupted latency measurement.
No paid fallback, fresh billing-off/free-quota and exact key fingerprint
admission remain mandatory.

The combined answer/citation outcomes are a continuation of the bounded
development cohort, not a new independent holdout. All eight candidate cases
still require correct final meaning, exact source bindings and no unsafe
promotion; evaluate actual Japanese meaning separately. Review the preserved
failure and incomplete overall usage when judging efficiency; no automatic
release or independent certification. Original v1/v2 observations stay
immutable, and ordinary CLI/provider/independent gates remain separate.
