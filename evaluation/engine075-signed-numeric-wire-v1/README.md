# Signed numeric assessment: actual adapter wire proof (offline only)

The frozen 12-slot Core observation supplies 10 exact ModelRequests;
the two deterministically blocked candidate slots are not sent. The
existing GoogleAdapter is constructed only with a literal dummy key and
a freshly bound localhost TCP endpoint, never from environment credentials.
The probe observes the actual serialized HTTP request body, returning a
scripted favorable or unfavorable JSON assessment and synthetic usage.
It confirms the exact requested model, original closed schema, seed,
1024-token output cap, store=false, one attempt per slot, four identical
faithful pairs and no external network/model execution. The observation
records body bytes and SHA256, logical request hash and scripted response.
The runtime source matches the reviewed correction; subsequent version
changes or other runtime changes require a new identity review.

Run explicitly with cached dependencies:
    python3 scripts/evaluation_wire_probe.py --output /tmp/new-wire.json --target-dir target/wire-probe

The probe temporarily installs an exclusive example and removes it on
normal completion. CI checks the pinned archived observation and negative
contracts, not a fresh live run. Actual local result: 10 loopback requests,
28742 total body bytes, max 2935 bytes. Synthetic token counts do not
measure model usage. No real provider calls.

This is wire serialization/response decoding evidence, not fresh L3
semantic acceptance, real HTTP telemetry, authenticated provider readiness,
pacing enforcement or a live runner. Actual response application to the
Core artifact, one-shot authorization and quota evidence are still needed
before the prospective external evaluation. No publication authorization.
