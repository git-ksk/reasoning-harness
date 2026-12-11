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

## Predeclared first paired diagnostic — request pins

`paired-pins.json` SHA-256 `94c7c065178b2021dddb4b77f046105dceaf0eb2c45aaf1e6a1e024f6061e500` freezes the exact 21 serialized
local ModelRequest identities (93,672 bytes total), seeds, order and
192-output-token ceiling for each slot. Seven cases selected before
any model observation: S01 (complete operation), S02 (wrong state),
S04 (contradiction), S06 (supported negative), S07 (future validity),
S09 (Japanese multi-facet positive), S11 (wrong plan plus instruction).
Three sufficient and four non-sufficient controls; the remaining five
cases are reserved, not consumed or silently replaced. These are
developer labels, not independent review.

For each case use binding-v5 and sufficiency independently, alternating
the order between cases, plus one unchanged independent qualification-v8
result shared across the two arms. The common result is not a third
mandatory product stage or synthesized agreement; it is one physical
measurement shared for the paired comparison. Compare current v30
relevance with the proposed further-review eligibility and also score
sufficiency labels directly. These are different intermediate decisions,
not equivalent final answers. Require zero false eligible negatives,
report every missed positive and incomplete/malformed response, and
retain all denominators. No promotion on this diagnostic alone.

Maximum 21 generation attempts + one model metadata request, no retries
or fallback. Maximum configured generation output ceilings sum to 4032
tokens; input tokens, actual usage including provider reasoning, physical
latency and provider wire/schema pins require separate validation. The
local request pins do not constitute a reviewed provider transport.

Read-only Mac management observation 2026-12-10T11:36:16Z: billing disabled
and unlinked; 107 API requests over the full preceding 168 hours; 500 RPD,
15 RPM, 250000 input TPM; 100 requests reserved. The conservative check
used 24 planned requests (covers 22), not a daily usage claim or quota
reservation. Recheck immediately before any actual dispatch. Existing
CI activity was observed; no live evaluation dispatch performed.

The active shared workflow is pinned byte-identical to the pre-experiment
definition and contains no eligible target for this new diagnostic. Do not
reuse historical operation routes or the retired experimental runner.
A separately reviewed narrow execution path using existing CI credentials,
one-shot accounting, bounded provider wire validation and deny-path tests
is required before live measurement; no change to the active workflow
or credential handling in this increment. The exact local-request pin
regression passes (4 preflight test groups), strict targeted Clippy and fmt
pass. No semantic result, live authorization, product behavior change,
independent acceptance or release credit.

## Actual adapter loopback rehearsal

Shared the frozen request fixture between Core preflight and CLI integration
controls without changing any of the 21 ModelRequest pins. The existing
GoogleAdapter, with single-attempt mode and a literal loopback endpoint,
sent all 21 requests to a synthetic HTTP server using a dummy credential.
The server captured the complete raw request bodies and checked the endpoint,
model, system/task text, native JSON schema, output limit, seed, temperature
and `store: false`. `wire-pins.json` fixes all 21 raw body hashes and lengths
(94,589 bytes total; SHA-256
`07d2a304f6a4faae1d53c8b2615505984cf4c74a799657a36647a046e397cad3`).
The regression checks the exact manifest against the captured wire, not an
independently reconstructed approximation of the adapter's request.

Each exchange used exactly one local HTTP attempt according to adapter
telemetry. Three additional loopback exchanges checked rejection of trailing
invalid output, an incomplete response, and absent total usage. Shared
eligibility composition retains the independent qualification condition;
scripted labels do not create evidence or a claim. With intentionally fixed
positive coarse advice and gold sufficiency replies, the v30 relevance
comparison admitted two of three supporting cases and three of four
non-supporting cases; candidate further-review eligibility selected all three
supporting cases and none of the four negatives. This is scripted plumbing
verification only, not model quality, calibrated prediction or final-answer
acceptance. No actual provider calls occurred. Four Core preflight groups and
two CLI integration groups, strict targeted Clippy and fmt passed.

The approved live execution path is still missing: wire pins and loopback
checks are prerequisites, not a CI admission or a credential binding. A
narrow route must enforce the fixed run identity, first-attempt history,
credential fingerprint, pinned runtime, free-tier recheck, physical usage
and deadline, immutable terminal slot evidence, and no retries or fallback.
An adapter-returned model identity alone is not a raw provider metadata
proof. Preserve the retired research archives and existing workflow
behavior. No changes to runtime, shared workflow, secrets or deployment.

## First live observation and bounded remainder (2026-12-10)

Run 48539782411 at b93a467ac84bb8cc2557b38673e0943570f33d14:
10 parsed generation slots, one HTTP 503 (S06-binding; unknown usage),
10 undispatched slots, one metadata request, 7,843 known total tokens.
The three complete paired cases are S01/S02/S04. Current relevance
matches the desired eligibility on 1/3, proposed eligibility on 2/3;
these intermediate decisions are not final-answer acceptance. S02 is
an observed false eligibility for the proposed method. Paired reported
usage 5,682 versus 4,890 tokens, -13.94%; summed request latencies
4,514 versus 5,033 ms. Preserve all failures and denominators.

The immutable first observation manifest SHA-256 is
`0574d9d36219096e78600d6d205ddbed9a824e2585dfbd7edbb2a066cef3c740`.
Owner-requested continuation is restricted to the ten previously
undispatched slots, starting S06-qualification. The failed S06-binding
is never replayed or counted as a successful response. A separate
first-attempt-only remainder selector reuses the same transport,
wire pins, scorer and accounting. It verifies the exact original
archive, dispatch history and runtime before reading credentials.
The extra metadata check makes the combined ceiling 21 generation
attempts and two metadata requests. Unknown usage remains unknown;
the runner reserves an additional 16,000 tokens against the remaining
local diagnostic budget, not an assertion of measured consumption.
Integrated status remains HOLD_UNPAIRED even if all ten remaining
requests succeed. No change to product runtime or evaluation labels.

## Integrated measured result — hold adoption

Remainder run 48549059862 at 326ccebefee28b1d1972af965907f56d3eba9faa:
all ten remaining generation requests parsed, no new dispatch failure.
Integrated 21 generation attempts, 20 parsed, one retained 503 with unknown
usage, zero undispatched, two metadata attempts, 16,038 known total tokens
and 475 known output tokens. Both archives preserve original observations.
Offline typed scorer replay agrees exactly with the integrated scores.

Six paired cases: current relevance matches the desired eligibility on 2/6;
proposed eligibility 4/6; candidate alone 5/7. Current relevance and new
eligibility are distinct intermediate decisions; no answer-quality claim.
Two observed false eligible cases (S02 wrong operation state and S07 future
effective time); S04 conflict and S09 multi-facet question improve. S06
candidate is correct but unpaired. Paired arm tokens 11,246 versus 9,652
(-14.17%); summed physical generation latency 13,752 versus 18,937 ms
(+37.70%), excluding pacing, with the measured common qualification charged
to both arms. No release acceptance or adoption. Do not repeat S06 merely
to fill the denominator or change existing labels.

Next decision: retain the objective scope/time/authority constraints where
trusted structured metadata actually exists. EvidenceQualificationInspector
already compares host-owned EvidenceRequirement against EvidenceMetadata,
but selects candidates using a structured fact key. The synthetic source-local
carrier deliberately has no facts or trusted metadata. Neither fabricating a
fact nor treating a model's inferred date or state as trusted metadata is a
valid reuse. Missing metadata remains unknown. For unstructured prose the
remaining semantic scope error requires a question-specific assessment; a
compact three-way sufficiency label alone does not expose which conditions
were compared. Prefer a narrowly bounded revision of the existing assessment
instructions, with explicit state and as-of checks, then actual adverse-case
measurement using unchanged call count. No new phrase dictionaries, public
protocol, or blanket admission. Preserve all 31 historical controls and
existing authority/citation floors. A further candidate must demonstrate
zero false eligibility on adverse controls before any integration decision.
The full real-document question remains unresolved. Product runtime unchanged.

## Narrow revision v2 — applicability before completeness

The owner requested improvement after the integrated hold. Change only the
second required_information instruction in the test-owned sufficiency request:
compare every material condition and the effective interval of actual supporting
assertions before considering completeness; no condition transfer, no assumed
match, and no inference of earlier availability/unavailability from a later start
alone. Keep the original builder, typed target, source bytes, output schema,
model, seed, 192-token ceiling, and adapter wire policy. No new grammar, metadata
or product runtime change. The revised 12-slot wire plan is fixed at
SHA-256 `34588168c8dbd2556d21bfd9b397d8c0ce42df10840dad1f2ad6543bbff5b6e2`.

All twelve frozen cases are measured once: seven previously measured labels
(including the two observed errors) and five previously unmeasured developer
controls. This is a single-stage sufficiency diagnostic, not a new product
stage: 12 generations plus one metadata call; no retry/fallback. Qualification
is unchanged and no new qualification call is made. Report label accuracy on
all 12 and on the five reserved cases separately, and compare the seven old
labels/tokens; any eligibility calculated using prior qualification is a
historical composite, not a fresh paired run. Zero false sufficient labels and
no missed positive/contradictory case required for the next integration gate;
no promotion from this diagnostic alone. A previously measured mistake cannot
be treated as an independent holdout. Reuse prior runner and immutable archives.

## Second live result and prospective expansion

Run 48553486649 at 77a6569db87e010f9648382017e2df746edd72ff:
12/12 parsed; 11/12 exact sufficiency labels; one false sufficient (S02),
no false rejection of the four sufficient cases. On the same seven measured
cases 5/7 -> 6/7; the five previously unmeasured cases 5/5. S07 temporal
error corrected, S02 state mismatch persists. 7,789 total reported tokens,
137 output tokens; seven matched sufficiency calls 3,739 -> 4,594 (+22.87%).
Historical qualification composite, not fresh paired evaluation: 11,219 ->
12,074 tokens for seven two-stage combinations. No adoption. Archive manifest
SHA-256 `59e917ddfb74afe790d7a74b3eb97f13ec6aeae1bd9b7f848649afd3fda15d7f`.

To distinguish an isolated wording error from a general scope problem,
freeze twelve new cases in `expanded-cases.json`, separate from the original
immutable 12. Six matched contrast pairs use unrelated synthetic domains:
active/paused, audit enabled/disabled (Japanese, explicit negative),
explicitly inclusive versus narrow scope, effective-date boundary,
actor/role constraint, and conditional retention. Six sufficient and six
insufficient labels. No case-dependent instructions, no service-specific
heuristics, no changed gold, no independent holdout claim (developer-designed
following observed errors). Measure the unchanged v2 instruction on the
new cohort first to avoid confounding case expansion with a prompt change.
Then use the evidence to decide whether further instruction changes are
warranted. The product runtime and existing contracts remain unchanged.

## Expanded result and harder cohort

The first twelve contrast cases all passed under the unchanged v2 prompt
(run 48556223632 at 2688638c4644bc8059fee6f62dc3131a750017a5).
12/12 parsed, 12/12 exact labels, 7,338 reported total tokens, 138 output
tokens. Combined original and expanded cohorts: 23/24 exact labels. S02
remains a false sufficient. Expanded observation verified against exact
wire pins and replayed scoring; manifest SHA-256
`36f1d4052abb1b4cad1e9e378c3565e6eb81a75a2b64ebf015e80f576e701939`.

Freeze 24 additional synthetic developer cases, Y01–Y24, in
`complex-cases.json`: 10 sufficient, 11 insufficient, three mixed.
Cases cover longer contextual passages, different governing clauses,
cross-condition joins, conflicting same-scope rules, exceptions, actor/plan
and numeric thresholds, publication versus effective dates, explicit negative
answers, injection and bilingual examples. Original and expanded cohorts
remain unchanged. No independent holdout or real official-document claim.
Use exactly the same v2 instruction, model, seed, schema and cap. The fixed
new wire manifest SHA-256 is
`4c2180b7b7aae54dcbe3a4c4f4e48ffd0498bed751f5647d276d17c39e980349`.
One measurement of the 24 new slots plus metadata, no retries or fallback;
reuse the original runner and scorer. The result is a diagnostic, not a
product integration or release gate. Keep the existing one failed label in
the denominator; additional successful cases cannot waive it.

## Complex partial observation and case-quality checkpoint

Run 48558500019 at 313e163c010ce8f7cf5b18ae144425c199e28514:
9 parsed of 10 attempted generation slots; Y10 HTTP 503, unknown usage;
14 undispatched, 5,965 known total tokens, 101 known output tokens. The
original gold comparison gives 7/9 exact labels; Y03 and Y09 false
sufficient against the original labels. Do not interpret these as a
validated error rate: the complex source-local passages omit the product
identity and the rubric has a partial-coverage overlap. Retain the original
observations and original labels; no retry or completion of the flawed
cohort. Manifest SHA-256
`0ecb9e7b03c026e05c5d8f4c1d8748a0e09a510bbd353e7a2f4f91b8e915552d`.

Owner-approved case-quality checkpoint: `audited-cases-v1.json` and
`audited-cases-v1-review.json` are a separate prospective version, not a
rewrite or retroactive rescore of S/X/Y. All 48 questions, source passages
and labels were reread. The audit anchors product identity in all Y headings,
clarifies S02 governing state, defines uninvited customer scope, removes
Y10's ambiguous end-date implication, asks for the actual procedure in
Y17–Y19 rather than whether a described rule is applicable, and clarifies
unknown restricted permissions and explicit negative wording. Labels are
unchanged; changed questions/passages have new A- identifiers. Clarify the
label taxonomy: missing facets alone are insufficient; mixed is unresolved
same-scope material conflict. This prospective rubric is narrower than the
existing generic classifier's partially-complete mixed wording; next
experiment must reconcile it explicitly without modifying old request pins.
The old S02 and Y03/Y09 observations remain in their own historical results.
Audit is developer self-review, not independent validation or real source
accuracy. No additional generation, no runtime change at this checkpoint.

## Audited-case prospective measurement

The owner waived a separate independent review of the synthetic cases and
requested continuation. Use the reviewed 48-case version with the explicit
mutually exclusive sufficient/insufficient/mixed rubric. Reconcile the generic
builder's partial-coverage mixed wording in the diagnostic request only;
production builder, schema, provider, source metadata and historical requests
remain unchanged. Exact audited wire pins SHA-256
`2435fd7770e5ae0ce5e4e3a15e742801f325d13967eb06275e495aa3593afb6b`.
One bounded run: 48 generation slots + 1 metadata call, 192 output tokens
per slot, 6 seconds minimum between request starts, existing 140,000 known
aggregate token budget and 1,200-second session budget, no retries/fallback.
The prospective budget check reserves the next wire byte length plus 2,048
against observed token use, not the sum of every wire byte length. Stop on
operational/accounting failure; retain all attempted and undispatched slots.
Measure exact labels and false sufficient cases separately. This revised
input/rubric cohort must not be reported as a same-input accuracy gain over
previous cohorts. No final-answer or production admission acceptance.

## Audited partial result and bounded continuation

Run 48563337458 at ee78959fb287a0748ed5f8df11e1b7dd5944feed:
15 parsed, all 15 correct; A-X04 HTTP 503 with unknown usage, 32
undispatched; 9,910 known total tokens, 172 output tokens. Previously
problematic S02 correct on the revised input/rubric. Not a same-input
improvement claim. Exact archive manifest SHA-256
`a45bed92ee5331ca60388339eee01ccf3d967ef8a7ee7d60ea9c1f388c8f6e7c`.
Owner requested continuation. Verify the frozen archive and raw replies;
execute only A-X05 through A-Y24 (32 undispatched slots), with unchanged
request bytes, model, rubric, schema, pacing and caps. Maximum 33 new API
attempts including metadata, no retry of A-X04 or fallback. Retain all
original observations, report integrated counts and known usage separately
from unknown failed-call usage. For local budget accounting retain the
existing 16,000-token conservative allowance for unknown failed-call use;
this is not measured usage or a provider guarantee. Stop on a new operational
failure. Even if all remaining cases pass, A-X04 remains unscored and the
48-case diagnostic is incomplete; no production acceptance.

## Audited recovery with explicit replay authorization

Continuation run 48566138057 (78dd60e0a7d9c48b528101224c1936fa6da627ba)
produced five more parsed replies and one HTTP 503 (A-X10); 26 slots remain
undispatched. Integrated result: 20 unique scored, 19 exact, A-X07 false
insufficient, zero false sufficient observed; 13,025 known tokens and 231
output tokens, unknown usage for two failed calls. Archive manifest SHA-256
`eac36ffc7b69b5833804b66a7ab43aa313d5726a0ce3942b58459a5f042f5256`.
The owner explicitly requested replay of failed cases. A separate bounded
recovery run dispatches A-X04 and A-X10 once each, followed by the 26
previously undispatched cases, without changing model, prompt, case or wire.
No within-run retry/fallback, and no rerun of any scored case. Preserve both
prior failed attempts, distinguish unique-case coverage from physical calls,
and account for both unknown uses via the existing conservative 16,000-token
allowance per failure (not measured usage). Stop on a new operational or
accounting failure. The known quality miss remains in the integrated score;
no claim of full acceptance even if all 28 new labels are correct.

## Audited final diagnostic and cause analysis

Recovery run 48567425986 (388a1b7d914b25ec3b0df7f68ca0d55b3cb7157d)
returned all 28 remaining labels, including successful replays of A-X04 and
A-X10. All 48 unique responses independently replayed against exact wire
pins and original frozen labels: 46/48 exact; sufficient 19/20, insufficient
22/23, mixed 5/5. 50 physical generation attempts plus 3 metadata calls;
31,655 known total tokens, 546 known output tokens, two historical failed
calls with unknown usage. No final-answer acceptance. Archive manifest SHA-256
`2df4ccdbb554900468fba8a3437e2d2407dfdd31fcda0d7119c4535e2982f72b`.

A-X07 (false insufficient against frozen label): original X07 passed with
ordinary-customer wording; audited question changed to customers without an
invitation while evidence still says generally available. The explicit
inclusive start date matches. Customer eligibility implication is not explicit
in the fictional product source; the revised instruction and question both
changed, so the reason cannot be isolated to date arithmetic. Treat this as a
case-interpretation ambiguity; retain the original score, do not retroactively
change gold or infer a model-internal explanation.

A-Y09 (false sufficient): original Y09 and audited A-Y09 both failed. The
requested North-region date precedes the stated effective start and earlier
access arrangements are explicitly unspecified. South-region date and v2
availability are separate assertions. Under the frozen rubric, no earlier
positive or negative is established. Future-start inference or cross-scope
binding are plausible explanations, not observed reasoning. The label-only
response contains no rationale. The other date-related controls passed,
including explicit earlier negative and inclusive start, so a general date
comparison defect is not established.

The diagnostic passes prose with empty facts and metadata, no structured
as-of requirement. Existing EvidenceQualificationInspector already checks
trusted applicability and effective intervals (inclusive boundaries) for
structured proposition-keyed evidence. It cannot be applied to these prose
cases by inventing facts or treating a document publication date as an
assertion's validity. Prefer existing trusted metadata qualification where
available; unknown remains unknown. No additional model call, service-specific
phrase rule, runtime change, or new prompt iteration is justified by this
analysis alone. Next isolate the ambiguous wording with prospective matched
controls if needed, then test real source-local end-to-end paths and determine
whether the current advisory classification can safely be adopted. HOLD_QUALITY.

## Prospective cause contrasts

Owner approved minimal diagnosis before deciding implementation. Freeze ten
new contrasts in `causal-cases-v1.json` with the crosswalk in
`causal-cases-v1-plan.json`. C01/C02 separate question vocabulary and explicit
invitation eligibility for A-X07; C03/C04 check future-start unknown versus
explicit earlier denial. C05/C06/C07 remove competing region/version assertions
from A-Y09; C08/C09/C10 are positive controls with explicit applicable access
conditions or dates. Keep the original audited 46/48 result and all labels.
These developer-authored related controls are not independent holdout cases;
changes to case identity/text and model stochasticity prevent proof of the
model's internal cause. The same audited rubric, model, seed, schema and
192-token cap are used. Exact wire manifest SHA-256
`e23ed86c6e9ee4d8409327809ed837e9f47e72cb39488a5e88fc3edc952f82f8`.
One bounded measurement: ten generations and one metadata attempt, no
retry/fallback. No production runtime change or added mandatory model calls.
Evaluate the contrast pattern before considering source-span binding within
existing advisory calls; trusted metadata remains distinct from model advice.
No additional prompt-iteration loop or service-specific exception. Real source
E2E and existing 48-case regression are subsequent integration gates, not
claimed here.

## Matched upper-model comparison

Causal run 48574992558 (ef06680c03d0eebb55cc962e9742590dc4a3a057):
6/10 exact, false sufficient C03/C05/C06/C07, 6,604 known tokens, all
10 replies parsed. Exact archive manifest SHA-256
`9f9bcd826d65675068bfcdb32ca115c94b2a3370279dbe3fa12659c82feeb5f6`.
Removing competing assertions did not eliminate the observed error; this
supports testing a stronger model rather than expanding production logic.
Owner requested comparison using a stronger Google AI Studio model. Use
Gemini 4 Hydrogen (`gemini-4-hydrogen`) on the same ten requests, changing
only the top-level model field. No different prompt, seed, schema, output
ceiling or gold labels. Preserve all raw replies, actual metadata revision,
latency, usage and failures. Exact comparison pin SHA-256
`32b9d7c25623f1c0503d4a29976ce98fba80ff6b2a068abc2e5e531739b2b464`.
Google pricing documentation lists Standard free input and output; project
management observation confirms billing disabled/unlinked and Hydrogen free
limits of 20 requests/day, 5 requests/minute, 250,000 input tokens/minute.
Model-specific remaining daily headroom could not be established from
Cloud Monitoring (aggregate request series lacks model dimension; quota
usage series unavailable). This bounded diagnostic uses at most ten
once-only generations plus one metadata call, >=15s pacing; stop immediately
on any HTTP/accounting error, including 429. No quota circumvention, billing
activation, retries, or fallback. This is a model comparison, not release
acceptance or an independent holdout. Model defaults may differ even with
identical request parameters.

### Flash 3.8 comparison

Hydrogen run 48577562859: model metadata returned revision 3.0, first
C01 generation returned HTTP 503, 0/10 scored, 9 undispatched, unknown
failed-call usage. Archive manifest SHA-256
`29df4e7c0ec49b993e34d91877a86246810c9e6a7ff668876ba0ada556a4a28b`.
Owner asked to try Gemini 3.8 Flash. The separate fixed comparison uses
exactly the original ten causal requests with only the model field changed;
wire manifest SHA-256 `87c22f1bd8be4dc712f59e6f8b78fb687739f5d4fed834f8687f895ae87e1cd6`.
Project billing disabled/unlinked, free quota 20 RPD, 5 RPM, 250k input TPM.
Remaining per-model quota is not verified. At most ten generation attempts
plus one metadata request, >=15s pacing, stop on HTTP/accounting failure;
no retry, paid fallback or production runtime change.

### GenerateContent endpoint diagnostic

Flash 3.8 run 48578795564: metadata revision 3.0 succeeded, first C01
Interactions generation returned 503; 0/10 scored, 9 undispatched.
Archive manifest `447bfb8c1c6de9ceddf6b4cde9a1f7b74b2d5dc7efa124310fb95e1d5d28804b`.
Owner requested endpoint verification. One independent GenerateContent
request per upper model, same C01 text, system instruction, JSON schema,
seed, temperature and 192 output cap, translated to REST fields. Exact body
SHA-256 `26a5f5cd7837e2ae65195df5af88ec0cf8b5062371aa5dd2d52557e10087b1e5`.
Different API semantics/defaults may apply (including thinking and storage);
synthetic data only. Capture HTTP status and sanitized provider error status.
Two total generation attempts maximum, no automatic retries or runtime
fallback; stop both on quota/auth or unclassified transport errors.
One successful request establishes observed endpoint functionality, not
quality or proof of cause of prior 503. No runtime changes.

### Flash 3.6 comparison

GenerateContent diagnostic 48580118957 returned HTTP 503 UNAVAILABLE on
both upper models. Archive manifest SHA-256
`be7a8f2f3dfed852072a7236c4bd58dd6eacbd2f947205c62c67e7915ef06969`.
The endpoint change did not resolve the observed availability failures;
root cause remains undetermined. Owner requested Flash 3.6 as the next
model. Preserve the original ten causal cases, Interactions body, seed,
settings and gold labels; change only model to `gemini-3.6-flash`.
Exact wire pin SHA-256 `bd55b0f7607d68c724f2ae89e313367b2fd6ebf03c39bbf6c72f3aa5bc8a3654`.
Project billing disabled/unlinked, free limits 20 RPD, 5 RPM, 250k TPM;
remaining model-specific usage unavailable. First C01 must parse before
remaining nine requests. Max ten generation attempts plus metadata, >=15s
pacing, no retry/fallback or product runtime changes.

### Groq GPT-OSS 120B comparison

Flash 3.6 run 48582348673 ended HOLD at C01 (CI log confirms one failed
first generation and nine undispatched; raw HTTP artifact retrieval timed
out). The precise status is not established. Owner requested Groq
`openai/gpt-oss-120b` on the frozen ten causal cases. Preserve system and
user text, schema, seed 74001, temperature 1.0 and cap 192; map to Chat
Completions best-effort schema mode and hide reasoning text. Provider token
accounting/defaults may differ; this is diagnostic only, not runtime acceptance.
Pin SHA-256 `e57ad30ba73b7cb56691b63a7fc570bd1f44d256083badf2f3ad25696938fec3`.
Existing historically free Groq credential only, no plan change or paid
fallback. The October 15 exhausted-window observation is historical, not
current quota evidence. Current billing tier and remaining TPD cannot be
independently verified. Bound to ten requests, first parsed reply and
observed free-limit-compatible RPD/TPM headers required for continuation,
remaining request and token checks, >=15s pacing, stop on first HTTP
failure/429, no retries. Not a proof of full daily headroom or current
billing status. No production runtime changes.

### GPT-OSS 120B strict-schema follow-up

Run 48590498414 returned HTTP 400 on C01, nine undispatched, no scored
labels, unknown failed-call token usage. Archived manifest
`8954ef288a7d3b693e28274174a3f5b7c820c78f754326c38c754f5e4fbfb634`.
Observed headers 1000 RPD / 8000 TPM, remaining 999 / 6995. Exact error
body was not retained, so root cause remains unknown. Follow-up uses
Groq's documented strict schema mode (inline equivalent enum, closed
object), medium reasoning, and 1024 completion tokens instead of 192
because GPT-OSS completion accounting includes reasoning. Same ten
inputs/system instruction, seed, temperature, semantic labels and scoring.
This changes provider settings, not a matched token-budget comparison.
Pin `92fbac3f62e81e5a2ec88c3a57fca5337853d30e22f9e22d4c4400270201fa43`.
Retain sanitized error category, no raw provider error message. Stop on
HTTP failure, unexpected rate headers, first invalid output or budget
limit. No automatic retries, paid fallback, billing changes or runtime
changes. Actual current billing state and daily token balance unverified.

### GPT-OSS 120B audited regression

Strict-schema causal run 48594625909: 10/10 parsed and correct, all four
previous false-sufficient labels corrected, 10353 total tokens, 10 HTTP
200 responses. Raw outputs, dispatch pins, HTTP journals, unique call IDs,
usage and independent scoring verified; manifest
`a4d2bdf97728c90206bf31757bafdf33f17a55a2cb97648cbfcab676dad220b2`.
Owner requested full 48-case regression and real-source E2E. Reuse the
successful strict request mapping, medium reasoning, 1024 completion cap,
seed and temperature on the existing frozen audited 48 cases. Pin
`d77de74c9d6fb3420615ac3e63d37613b051e674f7335bcef75825949d1c0da8`.
48 generation attempts maximum, 110000 observed-token session guard,
>=15s pacing, observed 1000 RPD/8000 TPM headers and remaining-limit
checks; stop on HTTP/auth/quota error, no automatic retry/fallback. Prior
10-case success establishes operational access, not current daily token
balance or billing tier. Existing free-use credential only; no billing
changes. Diagnostic labels are not end-to-end answer acceptance. Real-source
E2E remains a separate release gate; no production runtime changes.
