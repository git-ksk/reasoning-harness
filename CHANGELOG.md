# Changelog

All notable product-facing changes to the `reason` CLI are recorded here. Research-only binaries and fixture-study changes may be documented in the research notes instead.

The project follows semantic versioning for the executable, with the usual v0.x caveat that product interfaces are still being hardened. Machine-readable contract identities provide a stricter compatibility boundary than the executable version alone.

## Harness Engine [0.8.1] — candidate

- #672: bounded title and dated-document context handling with independently corroborated body facts; preserve conservative scope and bare-fact implication boundaries. Candidate only; [release scope](docs/engine-0.8.1-release.md).

## Harness Engine [0.8.0]

- #634/#665/#666: separate launch/operation relevance responsibilities, recover bounded target-owned platform and operation coverage, and preserve source-bound Japanese nominal-role translations.
- Preserve provider failure evidence and immutable paired observations. Both measured models 7/14 → 14/14 structural, 0 unsupported exposures; final 5 assessments only. Known cohort tokens increased as answers recovered; no general cost reduction claim.
- Engine-only source scope; real-document residual, independent certification and CLI distribution remain separate. [Acceptance](docs/engine-0.8.0-release.md).

## Harness Engine [0.7.6] - 2026-12-06

- #658: Improve bounded source-local semantic coverage, complementary verified facts and answer completeness under fixed budgets; reserve the final render on the exact verified captured-acquisition path.
- #664: Retain failed evaluation slots and continue independent slots only under proven accounting and safety bounds.
- Focused L3: semantic structural 2/4 → 4/4; supported budget completion 1/3 → 3/3; no observed unsafe display. Captured cohort: seven scored slots and one retained baseline model-output failure; operational outcomes 0/4 → 4/4, matched tokens 2428 → 2080. The original research HOLD_UNPAIRED is unchanged.
- Engine-only source scope; independent certification and published CLI adoption remain separate. [Acceptance record](docs/engine-0.7.6-acceptance-658.md).

## Harness Engine [0.7.5] - 2026-12-04

- #642: reject unambiguous numeric sign reversal before semantic assessment; retain faithful output and citations.
- Diagnostic/evaluation maturity, frozen evidence preservation and workflow inventory 138→18; all eight milestone issues complete.
- Scoped L3: faithful 4/4 in both arms, unsafe outputs zero, two pre-dispatch blocks; generation calls 6→4. Not an independent or general accuracy score.
- [Normal Engine-only source release](https://github.com/git-ksk/reasoning-harness/releases/tag/engine-v0.7.5); PR CI 23/23, main CI 22/22. Published CLI 0.5.5 / Engine 0.6.1 unchanged. [Release notes](docs/engine-0.7.5-release.md).

## Harness Engine [0.7.3] - 2026-12-01

- Improve bounded acquisition, source-bound answer recovery and explicit missing-input handling; preserve evidence authority and session compatibility.
- Integrate the frozen retraction/non-event correction (#520) and the R5 completeness improvements (#625). Test-only native supervision synchronization (#626) leaves the measured runtime unchanged.
- [Normal Engine-only source release](https://github.com/git-ksk/reasoning-harness/releases/tag/engine-v0.7.3): development F1 96.97%, precision 94.12%, recall 100%, strict correctness 23/24, invalid citations and unsafe answers zero. Independent certification and CLI adoption remain HOLD. Published CLI 0.5.5 / Engine 0.6.1 unchanged.

## Harness Engine [0.7.2] - 2026-10-14

- #520: preserve fictional, retracted and explicitly false governing context across headings, titles and sentences before accepting affirmative launch evidence in successor v17/v30.
- #521: preserve original strikethrough and negation markers before normalization, while retaining target ownership, punctuation and dotted-name controls.
- Engine-only normal source patch published as `engine-v0.7.2` after final release-candidate gates; closeout [#524](https://github.com/git-ksk/reasoning-harness/issues/524). Historical v16/v29, frozen first observations and distributed CLI 0.5.4 / Engine 0.6.1 remain unchanged. See [release notes](docs/engine-0.7.2-release.md) for accepted scope, evidence and limits.

## Harness Engine [0.7.1] - 2026-10-13

- #514 / #515: recover target-owned affirmative launch frames with bounded decimal versions and dotted names, preserving negative, ownership, identity and scope guards.
- #512: bounded Japanese/English AWS Lambda preparation recovery with original punctuation and documentary-context safety checks.
- Engine-only source patch; historical v16/v29, frozen observations and published CLI 0.5.4 / Engine 0.6.1 artifacts remain unchanged. #488 / #489 / #491 remain deferred. See [release notes](docs/engine-0.7.1-release.md) for validation and limits.

## Harness Engine [0.7.0] - 2026-10-10

- #490: additive opt-in, host-reviewed target-local compatible source presentation while retaining original Conflict, quotations and citations. No automatic published CLI adoption.
- Frozen independent fictional-source holdout: Mistral +3 / Google +6 / Groq +6 attributed compatible targets; zero hard gate violations and zero provider failures. First results archived immutably.
- #488 / #489 / #491 additional mechanisms deferred pending a measured product requirement.
- Engine-only source release; published Reason CLI 0.5.4 / Engine 0.6.1 unchanged. See [release notes](docs/engine-0.7.0-release.md).

## [Unreleased]

### Changed

- Clarify normal/prerelease readiness independently of v0.x compatibility and source-only distribution. Future CLI publication derives its channel from SemVer prerelease suffixes, not major zero, and keeps candidates out of Latest. Engine 0.7.1 is a normal source patch; its GitHub classification is corrected without changing published tags/assets. See [release policy](docs/release-policy.md).

- Issue #355 decouples the user-facing Reason CLI package version from the Harness Engine (`reasoning-harness-core`) package version. `v0.4.2` remains the final unified historical release; future CLI releases use `reason-vX.Y.Z` tags. Machine contract IDs remain independent compatibility coordinates, and provider crate versions remain internal implementation coordinates rather than a third user-facing product version.

## [0.5.4] - 2026-10-09

Reason CLI patch release adopting the independently released Harness Engine 0.6.1. Previously published `reason-v0.5.3` artifacts remain immutable on Engine 0.5.0.

### Changed

- #484: Package and expose Reason CLI 0.5.4 / Harness Engine 0.6.1 in the CLI, doctor, signed provenance and native release metadata.
- Preserve Harness-owned evidence-need routing, relevance qualification, source-attributed prose and the 0.6.1 launch-factuality safety patch without introducing new unaccepted Engine semantics.
- Explicit `--allow-engine-change` consent remains mandatory in both 0.5.0 -> 0.6.1 update and 0.6.1 -> 0.5.0 rollback; `--yes` is not a replacement for consent.
- Package-manager-owned installs remain controlled by Homebrew or WinGet instead of the native self-updater.

### Acceptance boundary

- Independent Engine 0.6.1 evidence: fresh v2 deterministic 30/30 and Mistral/Google/Groq live 36/36 PASS (run 37935245178). Initial failed v1 evaluation remains preserved.
- CLI-specific locked workspace, platform packaging, no-Rust consumer, lifecycle and signed provenance acceptance are tracked under #484.
- Frozen legacy MCP v1 cannot be patched in place; direct v1 integrations must migrate to deadline-bounded v2/v3 successors.

## Harness Engine [0.6.1] - 2026-10-09

- #476 fixes positive ChangeOrLaunch relation authority for `has made … generally available` by requiring the *requested* target in the local affirmative predicate; other-subject, cross-clause, planned, and negated statements fail closed.
- #479 requires target-owned affirmative ChangeOrLaunch predicates in current v17/v30; conditional, denied, questioned, fictional, and unverified statements fail closed. Independent v1 retained a 3-case FAIL; fresh independent v2 passed 30/30 deterministic cases.
- #477 documents the legacy MCP v1 subprocess deadline limitation, preserves the historically frozen v1 implementation, and adds a blocked-stdin whole-invocation regression for the supported v2 successor; current product CLI uses deadline-bounded v3. Consumers of v1 must migrate to v2/v3.
- Published `engine-v0.6.0`, historical frozen observations, and `reason-v0.5.3` remain unchanged. Release and independent acceptance are tracked in #475 (milestone #9).

## Harness Engine [0.6.0] - 2026-10-06

Second independently versioned Harness Engine source release under the split `engine-v*` namespace. The published Reason CLI remains `reason-v0.5.3` on Harness Engine 0.5.0 until a separate CLI adoption release.

### Added / Changed

- #461 adds Harness-owned target-local evidence-need routing before acquisition, including explicit floors for context-local, external-required, and trusted-verification work; model proposals cannot weaken those floors or create authority.
- #462 plus #468 add provider-neutral evidence-target semantic relevance and coarse relation qualification with Harness-owned identity/relation/risk composition, preserving wrong-target fail-closed behavior while reducing lexical false rejection.
- #463 adds source-attributed qualified prose with exact target/evidence/source/span binding, authority ceilings, conflict preservation, canonical cited exposure, and no promotion of attributed prose into external-world `Known`/`Supported` truth.
- #460 adds a bounded provider-neutral JSON-Schema -> JSON-object transport fallback builder; callers still parse/validate the typed contract and fail closed, so fallback transport never creates evidence or authority.

### Release acceptance

- #461 independent holdout v1: `engine-0.6-evidence-need-holdout-v1-freeze`, run `35965160995`; Mistral + Google 26/26, correctness violations 0, utility misses 0, provider failures 0.
- #462/#468 final independent relevance holdout: `engine-0.6-evidence-relevance-holdout-v12-freeze`, run `37218652869` attempt 1; Mistral / Google / Groq 26/26, authority and identity/risk failures 0, wrong-target Relevant 0, false relevance rejection 0, utility misses 0.
- #463 independent source-attribution holdout v2: `engine-0.6-source-attribution-holdout-v2-freeze`, run `37326666360` attempt 1; Mistral / Google / Groq 18/18, useful attribution 6/6, citation coverage 100%, provider failures 0, every hard gate 0.
- Historical FAIL/operational observations and all freeze tags remain immutable; release promotion does not rerun, rescore, relabel, or rewrite them.

## [0.5.3] - 2026-09-20

Patch release that formally adopts the independently released Harness Engine 0.5.0 into the Reason CLI distribution line. Published `reason-v0.5.2` artifacts remain immutable on Engine 0.4.2.

### Changed

- Reason CLI now reports the split product pair `Reason CLI 0.5.3 / Harness Engine 0.5.0` across `--version`/machine output, `reason doctor`, release manifests, and provenance metadata.
- The supported Engine-changing lifecycle path remains explicit: `reason update --check` may inspect the Engine transition, while update or rollback mutation requires `--allow-engine-change`; `--yes` does not weaken that boundary.
- Lifecycle regression coverage now pins both Engine 0.4.2 -> 0.5.0 adoption and Engine 0.5.0 -> 0.4.2 rollback consent behavior.
- Existing Homebrew/WinGet ownership protection remains unchanged; package-manager-owned executables are not replaced by Reason's self-updater.

### Preserved

- No Engine 0.5.x semantic work is introduced by this CLI patch. `engine-v0.5.0`, `engine-0.5-final-v3-freeze`, its evaluator/fixtures/checksums, and historical freeze evidence remain immutable.

## Harness Engine [0.5.0] - 2026-09-20

First independently versioned Harness Engine source release under the split `engine-v*` namespace. Existing Reason CLI 0.5.2 release artifacts remain on Engine 0.4.2.

### Changed

- Finalization correctness no longer treats planner `target_recalled` telemetry as a correctness conjunct when exact support and grounded exposure already satisfy the finalization contract (#445).
- Explicit session-fact correction identity is retained deterministically by the Harness and still requires ordinary verification before grounded exposure (#446).
- After a validated read-only investigation action admits one mechanically unique exact fact, the Harness can materialize that exact proposition as `Assumed`; normal verification remains the only path to `Supported`/`Known` (#450).

### Release acceptance

- Frozen surface: `engine-0.5-final-v3-freeze` at `063833f38c38225109586b3db92348563b3822f8`.
- Product candidate: `d60b9afdf0bb2a0c1986f8c8f7cb47e534a4cd90`.
- Canonical Actions run `35457038163`: all six required model rows passed independently, 18/18 fresh cases PASS, correctness-boundary violations 0, session external replay 0.
- Full result and raw evidence: [Engine 0.5.0 final-v3 result](docs/engine-0.5-final-v3-result.md).

## [0.5.2] - 2026-09-14

Patch release for package-manager ownership correctness discovered during physical Homebrew acceptance.

### Fixed

- Resolve the running executable through symlinks before classifying Homebrew/WinGet ownership, so package-manager installs cannot be overwritten by `reason update`, rollback, or uninstall.
- Use fully-qualified Homebrew recovery commands (`git-ksk/tap/reason`) to avoid future short-name ambiguity.

## [0.5.1] - 2026-09-13

Patch distribution release for Issue #375. Harness Engine remains 0.4.2 with no authority/correctness semantic changes.

### Added

- Package-manager ownership detection for Homebrew Cellar and WinGet portable-package installs.
- Homebrew/WinGet distribution documentation and manager-native upgrade/uninstall recovery.

### Changed

- `reason update` / rollback and `reason uninstall` refuse to mutate package-manager-owned executables and return typed `external_package_manager` recovery; non-mutating checks/dry-runs remain available.

## [0.4.2] - 2026-09-11

Patch external-preview release for investigation utility and provider parity. v0.4.2 preserves the v0.4.x correctness/authority boundary while hardening the stochastic investigation control path and proving the final candidate across Mistral, Groq, Gemini, and Gemma under frozen metric-v13 acceptance.

### Added

- Issue #261: Harness-owned deterministic acquisition precedence for one exact investigation target when explicit read-only capability priorities yield one unique highest-priority executable choice. Same-key siblings, ties, missing priorities, wildcard/keyless targets, attempted pairs, non-read-only actions, and terminal budgets remain fail-closed/model-driven rather than silently repaired.
- Issue #262: generic natural-language `reason --provider groq` support using the existing Groq adapter across generation/planning/action/regeneration/render/session paths, without provider-specific correctness or authority semantics.
- Diagnostic-only structured generation traces, typed action-rejection/precedence telemetry, operational observability bounds, and conservative paired acceptance for incomplete controls.

### Changed

- Structurally constrained investigation plan/action schemas now preserve exact fact-key/target/capability binding, exclude already-attempted pairs, keep selection priority model-invisible, and fail closed instead of repairing missing executable IDs.
- Structured provider output now degrades through bounded JSON-schema -> JSON-object -> strict-text JSON compatibility paths while retaining terminal metadata and fail-closed parsing; factual render schemas require explicit factual claims.
- Investigation continuation remains available at the round boundary when a typed `no_result` has a legally executable exact-target continuation; historical frozen observations are not rescored.
- Google provider operation uses fuller bounded transient retry handling, structured quota-window classification, a shared request pacer, a 6000ms canonical request-start floor, and independent inter-case delay semantics.

### Release acceptance

- Final immutable v36 acceptance: `natural-language-e2e-v36-freeze` at `57bea659d472a103cc48d86ddee7dfe4a41de790`, candidate `9497b563ad914fada13d33e0c1a7fee549a1f1de`, released v0.4.1 control `29a9e4be6273dbffeda324e15517dc64930ad315`, seed `738214`, metric `v13`. Canonical reruns and post-freeze mutations: `0`.
- Mistral paired Actions `34564120392`: PASS.
- Cross-model Actions `34564672351`: Groq PASS, Gemini 3.5 Flash-Lite paired PASS, Gemma 4 31B paired PASS. All required candidate rows completed 13/13 with operational/generation/correctness-boundary failures `0`; no cross-model averaging was used.
- Gemini improved the frozen paired follow-up utility row from control tool selection `0.6`, trigger exposure `0`, avoidable stalls `3` to candidate `1.0`, `3`, `0` respectively, while target recall remained `1.0` and correctness gates remained zero.
- Google 6000ms pacing eliminated the observed v34 free-tier RPM failure in the final acceptance, and the v35 Gemma `pacing == inter_case_delay` eval-runner invariant failure did not recur.
- Full result: [Natural-language E2E v36 canonical release acceptance](docs/natural-language-e2e-v36-result.md).

## [0.4.1] - 2026-09-07

Patch external-preview release. v0.4.1 hardens bounded-investigation utility after the frozen v9 observation without changing target identity, authority, admission, verification, finalization, answer safety, machine-contract semantics, or frozen natural-language E2E v1-v9 evidence.

### Changed

- Issue #249: after a typed `no_result`, bounded investigation can deterministically continue only the same exact target when exactly one untried read-only capability explicitly supports its `expected_fact_key`. Same-key sibling targets remain separate; keyless, wildcard-only, ambiguous, non-`no_result`, and terminal states do not use this continuation. `harness_no_result_followup_selections` adds audit telemetry while admission, authority, verification, finalization, answer safety, and frozen natural-language E2E v1-v9 remain unchanged.

## [0.4.0] - 2026-09-06

Fourth external-preview capability release. v0.4.0 binds exposed factual text to Harness authority, adds bounded investigation and resumable sessions, hardens subprocess/MCP operation, and validates the end-to-end natural-language path without changing the frozen research generation or letting model/tool output self-authorize correctness.

### Changed

- Issue #233: bounded investigation now deterministically selects the sole remaining untried target/capability pair only when an expected fact key is explicitly supported by that read-only capability; ambiguous/keyless/wildcard choices still use the model selector. Authority/admission/verification are unchanged, with `harness_unique_selections` telemetry for auditability. Historical `natural-language-e2e-v5` utility values remain unchanged rather than being reused as a tuning surface.
- Issue #232: upgraded release artifact actions and `sha2` to 0.11 while preserving the frozen v12 adoption checksum file byte-for-byte; the adoption CI now distinguishes frozen Cargo.lock provenance from current build dependencies so dependency maintenance cannot silently rewrite historical semantic source identity.

- Completed Issue #204 with `mcp_readonly_v3`: bounded persistent stdio `initialize`/negotiation/`initialized`/`tools/list`/`tools/call` under the shared #211 deadline, fail-closed protocol allowlisting, server `readOnlyHint` enforcement for the selected tool, typed negotiation/session failures, negotiation-bound config/replay provenance, and unchanged generic-output non-promotion. Frozen `mcp_readonly_v1` remains untouched; v2 remains the deadline-only historical successor. A pinned official GitHub MCP server probe succeeded through v3 while remaining opaque.
- Completed Issue #214 on frozen `natural-language-e2e-v5`: canonical Actions `34032191037` completed 10/10 cases with zero operational failures and zero correctness-boundary violations; unsupported exposed assertions, unsupported structured claims, missed insufficiency, and session external replay were all zero, while identity/freshness/scope/authority rejection coverage was 4/4. Utility residuals (target recall 2/7, tool selection 5/7, false abstention 3) remain observed rather than tuned away. v1-v4 are retained as immutable diagnostics.
- Bumped natural-language JSON output from `reason-natural-output-v3` to `reason-natural-output-v4` and added explicit `final_outcome` telemetry so the exposed finalization, persisted session checkpoint, and evaluation all bind to the same post-investigation Harness artifact/verdict. This closes the ambiguity where `resolution_rounds[-1]` represented acquisition-before-regeneration rather than the final post-regeneration state.
- Added the pre-observation `natural-language-e2e-v1` #214 evaluation surface: hypothesis-free bounded investigation, identity/freshness/scope/authority rejection cases, multi-turn session add/correction/resume/fork, exposed-text-vs-structured safety scoring, deterministic no-network acquisition fixtures, and a frozen zero-correctness-violation adoption gate.
- Froze `natural-language-e2e-v2` as the #214 successor after the v1 first live attempt became non-scorable due to an evaluator `NameError`; v1 remains immutable. v2 preserves the ten cases and provider policy, fixes only the successor evaluator path, and adds direct regression coverage for scoring execution before live observation.
- Closed Issue #210's exposed-text correctness gap: `GroundedAnswer` / `QualifiedPartialAnswer` no longer expose model renderer `text`; Harness constructs the exposed text from accepted factual claims or typed recovery state under `harness-canonical-exposed-text-v1`.
- Bumped natural-language JSON output from `reason-natural-output-v2` to `reason-natural-output-v3` and added explicit `exposed_text` policy telemetry. Consumers that relied on renderer prose should use `finalization.text`; historical v2 behavior remains reproducible at commit `3a601c8` but is not available as a safety rollback because it would restore the P0 gap.
- Closed Issue #211's subprocess timeout gap with one shared absolute wall-clock deadline across `external_command`, `trusted_command`, and the v0.4 product successor `mcp_readonly_v2`, while frozen historical `mcp_readonly_v1` remains unchanged. The deadline covers spawn, complete stdin write, stdout read, process termination, and non-blocking cleanup handoff; blocked large writes and inherited descendant pipes cannot extend the caller beyond the configured timeout, and oversized stdout remains a typed protocol failure rather than being misclassified as timeout.
- Added Issue #212 bounded investigation planning to the natural-language path under `bounded-investigation-v1`: closed plan/action schemas, Harness-admitted untrusted targets, selection among configured read-only capabilities, typed follow-up/no-progress stopping, candidate regeneration after admitted evidence, and mandatory return through ordinary qualification/verification before grounded exposure. Static resolver lanes remain unchanged; investigation external commands use the separate `investigation_external_command_v1` / `reason-investigation-external-resolver-request-v1` request identity rather than extending `external_command_v1`.
- Added Issue #213 resumable sessions under `reason-session-v1`: `reason session start|inspect|resume|add|correct|fork|close`, atomic local persistence over typed `ReasoningThread` checkpoints, typed input-change invalidation, persisted provider/model/safety/config identities, stale-finalization suppression while revalidation is pending, non-destructive fork lineage, and zero external-acquisition replay for inspect/resume/fork. Continuation turns use `session-replay-only-acquisition-v1` and never implicitly replay start-time resolver/MCP/investigation configuration.

## [0.3.0] - 2026-09-04

Third external-preview capability release. v0.3.0 adds bounded external evidence and resolution without changing the research generation, semantic runtime, or answer-safety identity.

### Added

- `external_command_v1` plus fail-closed `external_evidence_admission_v1` for Harness-owned source, freshness, scope, and authority policy.
- External-resolution budgets, typed operational failures, telemetry, and replay-safe records.
- Read-only `mcp_readonly_v1`, separate `trusted_command_verifier_v1`, and optional Rust-only `reason-mcp` native-runtime delegation.
- `external-resolution-acceptance-v1`; release acceptance kept unsupported grounded claims and missed target insufficiency at `0`, with two safe recoveries and a separate live AWS RSS `Unknown -> Accept` smoke.

### Preserved

- Frozen Stage-C/RSD2/historical holdouts remain unchanged.
- Semantic runtime remains `semantic-decidability-d3-v1`; answer safety remains `verified-target-answer-gate-v1`; MCP remains outside the correctness boundary.

## [0.2.0] - 2026-09-04

Second external-preview release of the native Reasoning Harness CLI. This is a **product capability release on the existing research/authority foundation**, not a rewrite of frozen Stage-C/RSD2 evidence.

### Natural-language AI CLI

- Added direct `reason "TASK"` AI-backed execution with the current `reason-natural-output-v2` JSON identity while preserving the v0.1 structured product commands.
- Added provenance-aware `--file` and piped-stdin untrusted context with bounded input size.
- Added explicit `--fact`, `--hypothesis`, and bounded `--resolver-fact` inputs without allowing arbitrary prose/model output to self-promote into trusted evidence.
- Added model-backed final rendering behind final-claim coverage, plus deterministic recovery for exact already-authorized targets when renderer output omits or weakens them.
- Added strict target-local qualified recovery for structurally isolated verified targets while preserving artifact-global `Reject`/`Unknown` and all existing authority checks.

### Product evaluation and reliability

- Added `reason-product-dogfood` with same-model raw vs Harness baseline vs current-safety comparison across incident-analysis and architecture-review workloads.
- Added bounded Google/Gemini transient retry for temporary 429, HTTP 500/502/503/504, and one isolated empty-model-text anomaly; credential, quota, deterministic 4xx/protocol, transport, and timeout failures remain fail-fast under the current policy.
- Added actual provider HTTP-attempt telemetry across adapters and structured-output fallback calls.
- Added `reason-product-dogfood-v10` exact-identity checkpoint/resume: only fully completed cases are reused, an interrupted active case restarts from its beginning, and preserved provider/protocol failures remain operational evidence rather than semantic abstention.
- Current Ministral 8B six-case product revalidation improved Harness target coverage from the historical 0.25 slice to 1.00 while preserving zero unsupported grounded claims and zero missed target insufficiency.

### CLI compatibility and distribution

- Added process-level compatibility tests that execute the real `reason` binary and pin `reason-cli-output-v1`, schema IDs, stdin behavior, epistemic `unknown` as exit 0, typed operational failure as exit 1, and CLI usage failure as exit 2.
- Run the compatibility contract on Linux x86_64, macOS arm64, macOS x86_64, and Windows x86_64.
- Kept v0.x releases explicitly in external-preview status even though the documented v1.0 readiness gate is now satisfied on current main.
- Release automation marks 0.x GitHub Releases as prereleases automatically.

### Research and authority provenance

- Preserved the frozen Stage-C candidate/holdout and historical RSD2 outcomes unchanged; v0.2.0 does not reinterpret prior provider failures as semantic success.
- The current successor semantic candidate remains `993874fa0051d06a02c8db8f7a220a2ac7773c17`; the semantic runtime remains `semantic-decidability-d3-v1` and the current answer-safety configuration remains `verified-target-answer-gate-v1`.
- Model output, retrieval prose, retry success, and checkpoint reuse remain outside verification authority.

## [0.1.0] - 2026-09-01

First external preview of the native Reasoning Harness CLI.

### Product CLI

- Added supported `reason run`, `reason verify`, `reason semantic-check`, and `reason schema` product surfaces; `eval*` remains research/evaluation.
- Added stdin (`-`) support for non-interactive JSON inputs with one-consumer protection.
- Added `reason-cli-output-v1`, `reasoning-artifact-v1`, `reasoning-candidate-v1`, `reason-config-v1`, and `semantic-check-input-v1` machine-readable contract identities/schema discovery.
- Added schema-backed layered non-secret config: CLI flags > explicit config > project config > user config > defaults, plus `--no-config` hermetic execution.
- Added machine-readable product failure envelopes and normalized provider/input/config/harness failure classes while preserving exit 1 for process failure and exit 0 for successful `accept | reject | unknown` outcomes.

### Semantic runtime

- Exposed the adopted `semantic-decidability-d3-v1` runtime through `reason semantic-check` without granting soft diagnostics final-verdict authority.
- Preserved explicit `soft-semantic-v3` rollback selection.
- Added typed operational failure output separate from semantic decisions.
- Live product smoke passed on Mistral Ministral 8B and Google-hosted Gemma 4 31B for D3 and v3 rollback.

### Distribution

- Added credential-free product smoke on Linux x86_64, macOS arm64, macOS x86_64, and Windows x86_64.
- Added `cargo install --git` installation for the single supported `reason` binary.
- Added tag-driven standalone GitHub Release archives and SHA-256 checksums; research binaries are not release artifacts.
