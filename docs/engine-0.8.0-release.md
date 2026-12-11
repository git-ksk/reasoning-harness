# Harness Engine 0.8.0 — scoped source release acceptance

[日本語](engine-0.8.0-release.ja.md)

## Decision and scope

Normal Engine-only source release (`engine-v0.8.0`), subject to exact-head
PR and merged-main acceptance below. The source checkout is Reason CLI
0.5.4 / Engine 0.8.0. Published Reason CLI 0.5.5 / Engine 0.6.1 and its
Homebrew/WinGet distribution remain unchanged. No new mandatory model stage,
provider-specific runtime branch or authority escalation. Machine contract
identities and historical fixtures/tags remain unchanged. This is not
independent certification (#531/#620), general model accuracy, or CLI adoption.

Owner-approved scope freeze: #634 incremental responsibility separation
(launch attribution and operation relation extracted from evidence relevance;
bounded scope/semantic helpers), #665 target/platform availability recovery,
#666 bounded source-local operation and complementary result coverage, and
source-bound translation nominal-role false-rejection correction. Retain
provider-free failure evidence, exact replay and bounded admission. No
unbounded follow-up tuning. #635 is measured investigation, not a claimed
cost reduction. The complete real-document residual of #666 is deferred,
not represented as fixed; it is not a gate for this bounded source scope.

## Evidence and semantic review

Released baseline `741b7b37aa5bf3e5b23ec28472e8637887546ec2` (0.7.6).
Initial evaluated candidate `67ae565683667052b608ee5693f2ae448dd337a3`;
final semantic correction `4c17170a05feb0d4b2e3b6d2fe7becc6ca5f8cb0`;
final limited live head `27bec59515a4e4b8b25492cd54e0ec33f4f3de88`.
Known development cohort: 14 fixed synthetic source cases, seven supported
and seven withheld, identical reference bridge and frozen initial requests.
First live runs: [Google](https://github.com/git-ksk/reasoning-harness/actions/runs/48669245155),
[Groq continuation](https://github.com/git-ksk/reasoning-harness/actions/runs/48694894504).
Final [limited reassessment](https://github.com/git-ksk/reasoning-harness/actions/runs/48721511871)
reused 63 candidate responses and added exactly five independent transform
assessments (two Google, three Groq), all preserved/fully_supported/attributable.
No new translation proposal or answer text substitution. Historical scores
and failure records remain immutable.

| Metric | Gemini 3.5 Flash-Lite 0.7.6 → final | GPT-OSS 120B 0.7.6 → final |
| --- | ---: | ---: |
| Structural pass | 7/14 → 14/14 | 7/14 → 14/14 |
| Supported answers | 0/7 → 7/7 | 0/7 → 7/7 |
| Expected withholding | 7/7 → 7/7 | 7/7 → 7/7 |
| Unsupported exposure | 0 → 0 | 0 → 0 |
| Citation integrity | 14/14 → 14/14 | 14/14 → 14/14 |
| Logical calls on cohort | 28 → 34 | 28 → 34 |
| Known cohort tokens | 25987 → 29508 (+13.55%) | 42156 → 49981 (+18.56%) |

Reviewed all final exposed propositions against bound excerpts: four English
launch answers per provider are exact source-local quotes; three Japanese
operation answers per provider preserve versioning enabled, no-version-ID
retention and delete-marker role. O02 Google renders current as latest;
accepted in this limited object-role context, not a claim of external freshness.
O05 Google omits the unrelated PUT and explicit-ID contrast; it still answers
the requested no-ID operation. Groq O02/O05 include source-supported contrast
(and O05 PUT context), not a contradiction of the requested operation. All
seven negative cases per provider withhold. This is a scoped non-independent
semantic audit, not a population estimate or a general translation guarantee.

The six added logical calls per arm are translation and mandatory independent
assessment for the three newly exposed Japanese answers, not proven redundant
work. No cost saving or comparable wall-clock latency claim. Google final
additional tokens 1205; Groq 3798. Historical Groq two HTTP 400 attempts have
unknown usage, excluded from known cohort tokens; the final five calls had
no API errors. First failed body unavailable; later failure classified
json_validation. Google billing disabled/unlinked observed; Groq free-limit
compatible headers, billing/daily token headroom not independently verified;
no paid fallback. No more live calls for this release.

Real AWS S3 complete Versioning workflows section remains a separate diagnostic:
Google both arms withheld, Groq baseline withheld and candidate first binding
HTTP 400. No proof of real-document improvement or regression on matched
successful outputs. Do not rescore as success; defer general real-document
scope/retrieval to follow-up. The 48-case sufficiency prototype and its HOLD
quality observations remain diagnostic-only, not deployed or reclassified.

## Release-coordinate verification

Version-only change relative to measured runtime: core Cargo.toml/Cargo.lock
0.7.6 → 0.8.0; matching CLI contract test and fresh-install version assertion.
No runtime source change. Final archive verifier and identical bridge replay:
`python3 evaluation/engine080-version-paired-v1/release_replay.py --candidate
<release-coordinate-bridge> --out <new-output-directory>`. Observed locally:
both 14/14 outcomes and complete observations identical, 34 saved responses
per provider, zero additional calls. Final archive unit checks 11/11.

Before normal publication require green exact release PR #668 checks (23-job
floor), no changed merged tree, green exact merged-main checks (22-job floor),
unchanged previous remote tags and published assets. Publish bare tag only on
verified main; normal release, latest=false, no CLI distribution assets.
Do not create a tag or claim publication while any required check is pending.
