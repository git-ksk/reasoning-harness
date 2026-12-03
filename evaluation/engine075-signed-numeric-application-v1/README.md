# Signed-numeric assessment response application (offline)

Consume the actual decoded text from the pinned loopback wire observation
and apply it using the public Core APIs in isolated builds at the exact
released 0.7.4 and reviewed #642 commits. Reconstruct and compare the
typed request bytes for every slot before consuming an assessment.
A deterministically blocked slot must never parse or consume a response.
No generated replacement assessment, retry, repair, or external request.

For each of 12 paired slots, exercise decoded scripted response, favorable,
unfavorable, malformed, and missing assessments (60 trials). In the
decoded mode all eight faithful slots materialize with exact source
binding and one citation; the two admitted adverse baseline slots
withhold under the scripted negative response. The two adverse candidate
slots block before consuming any response in all five modes. A deliberately
favorable synthetic assessment may expose the adverse baseline statement;
the candidate must still withhold. Malformed, missing and unfavorable
responses never expose text/citations. All faithful pairs match across
the two exact source builds in all five modes.

The observation is pinned by SHA256 and tested in ordinary provider-free
CI. Explicit local reproduction with cached Rust dependencies:
```sh
python3 scripts/evaluation_application_probe.py --output /tmp/new-application.json --target-dir target/application-probe
```

This establishes response application, not the actual provider's judgment,
real HTTP telemetry, quota admission, pacing, or a live runner. Decoded
responses are from an inert local server and must not count as real model
observations. No L3 acceptance or publication authority follows. Preserve
previous archives unchanged. The exact integrated release candidate
still requires its final identity and CI review.
