# Existing sufficiency interface — provider-free preflight

Status: diagnostic only, no adoption or provider dispatch. Parent runtime
`9c943a8963b62f0f66165b79b0b99186e90d5098`. The active materializer and
historical public contracts are unchanged.

## Candidate, not an approved product stage

Retain qualification-v8 (identity, coarse relation, concrete local risk).
Investigate substituting the existing evidence-sufficiency request for
binding-v5, not adding a third semantic call. Its existing three-way schema
returns only `sufficient`, `insufficient`, or `mixed`. The test-only adapter
uses a question-coverage meta-proposition (`source_local_question_coverage`
= `complete`), not an invented answer, a fact, or a verification receipt.
The actual question and complete original heading/section are supplied;
source text is untrusted and expected labels/rationales are excluded.
An explicitly supported negative counts as sufficient. Unknown conditions,
missing facets and contradiction do not. Whether the existing typed-target
contract interprets an open question reliably remains unmeasured.

No new output schema, public API, active executable evaluation route,
production evidence admission or permission to emit an answer. The existing
coarse materializer cannot consume this sufficiency result as an identity
or relation-binding vote; do not fabricate one. The test-only composition
represents eligibility for further review, not final relevance, support,
verification or answerability. Existing exact quote and transformation
assessment paths require separate question-coverage and citation controls.

## Frozen prospective developer cases

`cases.json` SHA-256:
`51c41c88f346534fb12773d2241313d71b32ac7ae305716a08ba265cf0a81bd5`.
Twelve new synthetic cases, three domains, English and Japanese questions:
4 sufficient (including one supported negative), 6 insufficient, 2 mixed.
Includes incompatible state/region/version/effective date, missing effects,
clipping, contradiction and embedded instruction. Developer-authored labels,
not an independent holdout. No response or semantic accuracy observed.
The existing 31 known controls and their historical outcomes stay unchanged.

## Observed offline preflight

`cargo test --offline --locked -p reasoning-harness-core --test p1_sufficiency_preflight`
uses the actual existing request builders, no adapter or provider calls.
Three test groups pass: exact question/source bytes and no gold/authority
leakage, strict full-response parsing controls, fixed-advice disagreement
and hard-verification rejection. The 31-case relevance boundary diagnostic,
platform 8/8, operation 6/6, source layout 8/8 and historical sufficiency
6/6 also pass (32 targeted tests total including the 3 preflight tests).
Strict targeted Clippy, fmt and diff check pass.

At equal 192-token output ceilings per request, the serialized local
ModelRequest sizes across 12 cases are 120,546 bytes (binding + qualification)
versus 106,438 bytes (sufficiency + identical qualification), -11.70%.
These are JSON bytes, not provider tokens or latency; no saving is claimed
for subsequent attribution/assessment or complete answer paths. The local
pinned real-document section (2,945 bytes, original source/section SHA-256
and excerpt matched) also passed a disposable, provider-free request-only
check: 15,921 versus 14,823 bytes, -6.90%. That uses the same diagnostic
carrier (not original production identity/authority), preserves the full
heading and excerpt, and neither resolves nor scores that document.

## Blockers and next gate

The historical `parse_evidence_sufficiency_output` accepts a valid leading
object followed by some invalid trailing text; its runner can dispatch a
fallback on schema/parse failure. Reusing the runner as-is would violate a
strict two-slot/no-retry comparison. A prospective one-shot diagnostic must
use the existing builder and typed `EvidenceSufficiencyModelOutput` with
strict whole-response deserialization, validate completion and exact usage,
and stay within the existing free-only admission and per-run limits.
Do not modify the historical parser or runner here.

Before dispatch: pin exact request coordinates, review labels independently,
verify free-only provider/project and physical-request budget, choose a
bounded paired cohort with both positive and adverse cases. Require actual
outputs from both independent stages; evaluate conditional/negative answers,
retention of the 31 known regressions, and full source-attributed answer
fidelity separately. Invalid or incomplete output is a recorded failure,
not a retry authorization. No adoption if the typed coverage target is
misinterpreted, material conditions are missed, or safe integration cannot
preserve existing objective guards. Do not add a mandatory stage or remove
legacy relevance floors on the strength of scripted inputs. No live execution
or production code changes made during this preflight.
