# Engine 0.7.4 focused transform successor

Original run [46761785316](https://github.com/git-ksk/reasoning-harness/actions/runs/46761785316) remains HOLD: all 16 arms completed, candidate 6/8, released 2/8. The exact original synthetic observations and journals are copied unchanged under prior-resume with a digest manifest; original v2 observations remain under the previous evaluation. Candidate L3-06/07 admitted the correct source and received accurate Japanese translations, but the deterministic current-state guard rejected them before assessment. The fixed Core is pinned in policy.json.

**No new cohort, no retranslation, no full rerun.** Replay all eight candidate arms' exact first-stage request/response identities, including exact initial binding, qualification and, for L3-06/07, translation. Six previously correct finalizations must be byte-equivalent as JSON values. For the two previously blocked arms only, offline preflight uses explicitly scripted assessment controls to check the complete path and record the exact new assessment requests. In the separate one-shot CI live tag, dispatch only those two never-before-issued assessment requests, with the same existing model, provider, native schema, seed 74004, output/arm budget, single attempt and 30-second pacer. The original observations and scores are not replaced. If anything fails, preserve evidence, stop; no paid fallback or retries. The additional physical cap is 2, within 49 continuation calls (27+2) and 64 combined v2/continuation calls (35+2). Historical 503 consumption remains unknown; the reserve is not known usage. Original v1 is separately retained. Current attestation is the original unexpired 2026-12-02 JST billing-off check, plus 28 subsequent known requests including metadata and the existing reserve; require exact CI secret fingerprint, model metadata and expiry checks before dispatch. Never use keys locally. No approval to exceed the established caps.

The original six observations remain live evidence for the prior runtime with exact-request replay verification on the corrected runtime. Only two new assessment responses are live evidence on the corrected runtime; this is not a fresh eight-case live or independent holdout. A qualified final Japanese response must preserve the enabled/no-version-ID condition, current delete-marker role, prior versions and the exact binding/citation; L3-07 also preserves retrieval. Independently review actual semantic results, cost, usage, authority, all exact-head CI and scope before accepting. L4 decision remains subject to the final risk review; #531/#620 and CLI adoption gates are unchanged.

## Setup-only successor tag correction

The original transform-v1 tag is immutable. GitHub rejected its workflow
before job creation (runs 46768517227 and 46768523333, zero jobs), so no
provider metadata or generation call was made. The transform-v2 tag
changes only CI configuration and the one-shot tag/credential admission
identity, not the runtime, fixtures, request hashes or scoring. The live
admission rechecks both prior zero-job failures. The target directory is
now set at step runtime via GITHUB_ENV, rather than using runner context
at job-env evaluation. Still only two undispatched assessments.
