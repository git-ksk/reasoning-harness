# Engine 0.8.0 — scoped semantic architecture (#634, #665, #666, #635)

Status: historical staged design; product integration of the scoped advisory prototype is frozen by the owner-approved 2026-12-10 scope decision below. Not acceptance.
Baseline: released engine-v0.7.6 (741b7b37). Earlier APIs and observations
remain immutable as historical contracts. Current branch is a draft.

## Why change the boundary

The current binding-v5 and qualification-v8 advice independently classify
identity and coarse relation. They do not bind the required platform, region,
operation condition, temporal role or exact supporting ranges. v17/v30 try to
recover these distinctions through question- and source-specific grammars.
A failed recognition can fall back to the coarse launch path; a recognized
path can instead block a valid directional implication. Whole-candidate
admission can also lose the relationship between the proposition and its
governing context when later constructing a citation.

Review counterexamples at e62a67ee:
- R01: paraphrases, foreign platform, additional region or a date question
  can accept an unscoped launch statement; existing v0.7.6 defect.
- R02: non-English preview, restricted audience, example and planned headings
  can allow an otherwise affirmative GA excerpt; existing v0.7.6 defect.
- R03: incomplete or text-bearing unresolved observations passed the
  developer scorer. Repaired separately at 506302ab; 8 mutation/control
  groups pass and both 14-row replay results remain exactly identical.
- R04: present GA can no longer answer a support question in the bounded
  platform path, unlike v0.7.6.
- R05: source layout protects bytes, not semantic truth or completeness.

## Responsibilities and trust

1. Harness-owned target: canonical identity, coarse relation, requested
   facets, explicit constraints and time role. Structured caller intent is
   preferred; any interpretation of free text remains a proposal until
   validated against the full question. Unknown is distinct from absent and
   explicit unrestricted coverage. Do not silently fall back when an
   unhandled constraint is detected.
2. Source: bind actual stored Evidence and the complete local unit, its
   heading/ancestor/locator and original bytes. Reuse SourceTextSpan and
   SourceScopeLayoutV1, do not duplicate an evidence store. The hash is
   integrity, not provenance authority. Absence of upstream context must
   remain unknown.
3. Scoped semantics: proposed subject identity, predicate, polarity,
   modality, time role, applicability, fact span(s) and governing links.
   Reuse ApplicabilityScope/ScopeCoverage for validated finite conjunctive
   dimensions and Proposition for exact atomic key/value where appropriate.
   Existing trusted EvidenceMetadata/TemporalValidity must not be populated
   from advisory extraction. Nested disjunctions, exception precedence,
   ambiguous anaphora or unknown context are unresolved until supported.
4. Comparison: require the same target and applicable conditions. Directional
   implication is explicit, not fuzzy text similarity. Present GA can imply
   availability and support under the same applicable scope; support alone
   cannot imply GA or a release date. An occurrence is not a current state.
   Nominal current version is not a clock assertion. Opposite polarity,
   differing conditions, or incomplete facets must not become support.
5. Authority: scoped semantic comparison is not an admission receipt,
   truth, source authority, freshness or answer sufficiency. Retain existing
   deterministic hard floors and two independent advisory stages, downstream
   qualification/verification/reconciliation, source-attribution and canonical
   finalization. Require cited bytes and governing context to agree with the
   exact decision; no label or model assertion can promote itself. Preserve
   negative/contradictory context and disagreement instead of dropping it.

## Migration plan

- A: Fix scorer first; freeze review controls, immutable baseline and API
  coordinates. Existing 14-case developer cohort stays historical; later
  evaluation uses separate cases and a versioned scorer.
- B: Introduce small pure comparison primitives over typed roles and existing
  scope types. First verify directional present-state implication and scope
  coverage. No public schema expansion required for this internal slice.
- C: Design successor request/response with bound target interpretation and
  complete-source scope references. Prototype using the existing two model
  requests, independently assessed on the same frozen input; neither a
  mandatory third call nor collapsing independence is acceptable by default.
  Version the new API/contracts and bind response identities, ranges,
  roles, requested facets and context. Measure request bytes, output
  tokens and latency before claiming the existing budget is adequate.
  Unknown, malformed, missing, stale or conflicting advice fails closed.
- D: Use the validated decision to construct attribution bindings from
  original evidence, including all governing constraints. No consumer-built
  replacement answer, no entire-section admission based on one fragment.
  Prove the ordinary client path, not just a standalone matcher. Preserve
  legacy API/replay behavior; route migration is explicit, not a silent
  schema change. A legacy route that cannot represent a request safely is
  not sufficient for new scoped admission.
- E: Fresh multilingual/cross-domain counterexamples, actual documents,
  adversarial negatives, existing regressions, exact serialized contracts
  and citations. Independently judge full displayed answer, not relevance
  alone. Compare affected-path cost under free-only measured admission;
  distinguish recovered answers from equal-outcome efficiency. Independent
  acceptance, exact-head full CI, then release.

No broad rewrite of the reasoning engine, provider-specific allowlist,
mandatory model stage, or blanket normalization. Scope dimensions are
extensible, but an unknown relation or condition is not automatically
equivalent. Close issues only after the agreed release gates are met.

## First implementation checkpoint

The strict legacy scorer checks complete stage order, expected fixed
advice, serialized request bytes/digest, exact original initial request
pins, identity, full final displayed text, citations and absence of text
on unresolved cases. Its negative controls pass even under optimized
Python (6efad5b4). Original 0.7.6 7/14 and candidate 14/14 scored
rows reproduced without editing the historical observations. The
legacy scorer is deliberately not the future general successor scorer.

d25bdad6 introduces the internal scoped_semantics pure comparison:
directional availability implication, state/event distinction, exact
finite conjunctive coverage, and unknown for missing/invalid dimensions.
The bounded platform parser supplies independently matched source and
request platform values. Only a bare affirmative local present-state
GA fact can recover the GA->support regression; no title/heading-based
new permission, no event-to-current implication. Legacy exact GA
event handling is unchanged and must be reviewed in the successor.
Core 393/393, 29 selected integration/replay tests, strict Core
Clippy and fmt pass. Previous 14 rows remain exactly equal.

A separate 17-case known-review diagnostic records baseline 3/17 and
candidate 7/17. Ten false admissions remain: question paraphrases,
foreign platform/region/date and restrictive/misleading headings.
The broader target/context interpretation and actual long-document
integration are NOT complete. The next implementation must address
R01/R02/R05 by the successor contract, not more exception lists.
The two-stage model feasibility/budget question remains unmeasured.

## Successor advisory contract prototype

Runtime f80d8c8325b1cd6ccda5b21416c56000fbffdc3f adds
`scoped_contract::ScopedInputV1` and the versioned
`reason-scoped-semantic-advice-v1` request/response. This is a development
prototype, not a new evidence-admission or finalization API. It reuses
the stored observation, SourceScopeLayoutV1, ApplicabilityScope and the
internal directional relation comparison. It supports finite
availability relations and exact atomic key/value facets, including
multiple requested results, polarity, modality and state/event/nominal
roles. An atomic value-seeking requirement uses explicit null; an
assertion must supply its value. Null scope remains unknown.

Two separately constructed advisory requests see the same complete
ordered source parts and question, without either advisor's output or
preassigned layout roles. The input digest also binds the actual layout,
owned requirements, trusted evidence metadata/facts, acquisition context
and existing budget, without exposing trusted metadata/facts to the
model. Both responses must echo the input digest and correct stage.
The parser rejects extra fields, ambiguous/duplicate scope dimensions or
values, absent nullable fields, invalid spans/part references and
oversized input/output. The schema requires explicit nullable fields.
Bounds: 32 parts, 8 requirements, 16 assertions, 8 scope dimensions,
16 values per dimension, 12000 bound input bytes, 16000 serialized
request/response bytes. The builder checks two advisory attempts are
permitted and preserves max_tokens; it does NOT dispatch, account for
attempts, enforce actual elapsed time or prove provider support.

Comparison returns only Unresolved or ConsistentAdvisorySupport. It
requires agreement on all proposed facets and roles, explicit complete
acquisition context, every nonblank assertion/context part accounted
for, all requested facets covered, and no incompatible atomic values.
Caller-owned structured requirements, if supplied, must match exactly.
Contrast, unclassified nonblank content, multiple governing scopes,
negative, planned or hypothetical assertions and missing facets remain
unresolved in this slice. A nominal role does not establish present
availability. This deliberately restrictive prototype cannot handle all
heterogeneous documents. Equal proposals can still both be wrong;
their agreement, completeness flags and echoed digest are neither
semantic proof nor authority. Caller-owned completeness is not
established by hashing. No new path constructs trusted evidence,
admission receipts, citations or answers. Existing runtime unchanged.

### Cost and compatibility checkpoint

On one identical synthetic sample (Japan-scoped current availability,
one requirement and one assertion), serialized ModelRequest sizes:
legacy binding 4092 bytes, qualification 5405; new 5359 and 5441.
Total 9497 -> 10800 bytes (+13.7%). Fixed scripted response sizes:
53 + 91 -> 837 + 843 bytes (144 -> 1680; 11.67x). These are byte
counts, not provider token/latency measurements. The initial prototype
duplicated source-layout metadata and had 5694 + 5776 request bytes;
sending the exact ordered original parts once reduced that overhead
without dropping context. Both new requests still carry the old
per-call max_tokens=192. The substantially larger response is a
blocking budget/feasibility concern: do not assume it fits. Explore a
compact reference-based wire representation and test strict native
schema compatibility (including nested unions/definitions) and actual
tokens with a pinned free-only transport before runtime adoption.
Independent requests do not establish statistical independence.

Validation: Core 393/393, new contract 9/9 and selected existing
integration/replay 29/29; strict Core Clippy/fmt pass. The old strict
14-case reference-client replay has identical scored rows including
requests, decisions, citations and finalization. No provider calls.
The known-review 17-case old-runtime result remains 7/17; R01/R02
and actual long-document handling have not been corrected by this
prototype. R05 is partially implemented, pending binding the successor
to real acquisition, semantic interpretation, deterministic authority
floors and finalization. Existing 5b106f81 remote checks had 20 successes
and 3 cancelled macOS checks; full exact-head CI remains required.

## Compact advisory wire checkpoint

339c6b82e4d8a3bdcc4bbaa2ae09020f39a1fff8 adds
`reason-scoped-semantic-compact-advice-v2` in scoped_contract/compact.rs.
This is a new wire format, not a second semantic decision algorithm.
Each advisor provides its own scope table, short typed relation/time/
polarity/modality/part-role codes, explicit exact-target identity and
original part references. Decode resolves the table into existing
ScopedAdviceV1 facets and invokes the same comparison. Scope table
order is not semantic; invalid indices, duplicate dimensions/values/
table entries, unreferenced entries, missing mandatory fields, unknown
scope, contradictory values and incomplete results cannot produce new
support. Unknown scope/value must be explicit null; a known empty
scope is a separate table entry. Only exact canonical target identity
can be represented positively; other ownership requires abstention.
No broad equivalence to all verbose negative diagnostic representations
is claimed. Distinct contract-domain hash and stage prevent silent
cross-protocol use. The new schema is structurally tested; provider-native
acceptance is not established. No retry or fallback is implied.

Same synthetic sample: verbose 10800 -> compact 8051 serialized
request bytes (-25.5%); scripted responses 1680 -> 656 bytes (-61.0%).
Relative to legacy 9497 and 144 bytes: request -15.2%, response 4.56x.
These are byte counts, not provider token counts. Both stage request
limits remain 192 tokens. Actual generation feasibility, particularly
for multiple facets, and native provider schema support remain open.
Do not increase budget automatically or dispatch extra calls.

Core 393/393, contract tests 15/15 (6 new compact groups),
existing selected regression 29/29, strict Clippy/fmt pass.
Legacy 14-case strict replay remains identical. No provider calls.
The known 17-case review still has 10 false admissions in the legacy
runtime; compact wire is not yet integrated. Next gate is a bounded,
free-only transport evaluation with actual native schema and tokens,
and integration design preserving independent interpretation, original
source/condition binding, deterministic authority floors and canonical
finalization. A consistent advisory result is not sufficient authority.
Prior d842ea60 CI had 21 success, one cancelled, one in progress at
initial inspection. Exact new-head CI remains pending.

## Trust-boundary review and next integration contract (R06–R11)

Review of 68f52360 reproduced shared scope erasure, invented atomic
relation/value, relabeled governing parts, duplicate assertions, order
sensitivity and a one-token request accepted by the builder. No live
requests or answers were generated. R06/R07 are integration blockers;
R08 is a feasibility-runner blocker. R09/R10 are local comparator defects.

83bb1713 changes the experimental, unreleased comparison outcome to
AgreedUnverified. It never means semantically verified or admissible.
Known Harness-owned evidence scope limits every proposed requirement
and assertion on those dimensions; missing or expanded dimensions
fail closed. Explicit caller-owned required facets must all survive.
An optional independently established source constraint set binds
previously known roles on the exact source partition and known
assertions (including their governing references) before either
advisory request. It is not deserializable as a model response, is
bound to the input digest, and is not exposed to the advisors. This
reuses existing layout and assertion types rather than inventing a
second semantic vocabulary. The consumer is responsible for establishing
these constraints independently; neither the type nor the hash proves
that provenance. Unknown/partial anchors do not prove completeness.
Known scope metadata is a conservative ceiling, not evidence of
truth or arbitrary authority. The legacy API and its runtime remain
unchanged. Exact unordered comparison of distinct requirements and
assertions resolves R09; duplicate assertions are rejected (R10).
Source-part order and link identities remain exact.

A counterexample deliberately retains AgreedUnverified when BOTH
advisors omit all constraints in the absence of independent anchors.
Do not convert it to relevance, a receipt, a claim or a final answer.
R06/R07 are mitigated only where genuine owned constraints exist.
The free-text problem remains open; requiring callers to hand-author
all correct assertions is not an acceptable general runtime solution.

### R11: scoped groups and heterogeneous context

Do not treat the entire source as governed by one condition, or merely
remove the contrast/unclassified guard. Preserve the lossless partition.
The next interpretation contract must represent:
- global source restrictions and local operation/condition groups,
  including their exact governing and assertion part references;
- independently bound target facets, polarity, time role, and condition
  coverage per group; explicit exception or alternative applicability;
- coverage of every nonblank part, including non-supporting assertions;
- the supporting original-byte spans PLUS all necessary governing
  restrictions for each proposed claim. Do not cite an isolated span
  when dropping its condition changes the meaning.

Each group must satisfy the applicable global restrictions. Competing
groups may be excluded only by a demonstrated scope mismatch, not a
model-declared contrast label. Unknown coverage, overlapping conflicting
values, unresolved exception precedence, or missing upstream context
remain unresolved. No claim promotion on model consensus. Use the
existing downstream authority and source-attribution machinery rather
than a separate answer path. Validate this design on heterogeneous
sections before deciding on a successor wire contract. This is design,
not implemented group support.

### R08: feasibility measurement gate

Use a new bounded evaluator, not a retired executable workflow.
Before dispatch, pin exact runtime, requests, cohort, model and approved
free-only transport. Use the existing provider single-attempt controls,
timeouts, cumulative reservation and durable dispatch/outcome accounting.
No paid fallback, schema downgrade or retries. Fail closed on quota,
unknown usage, malformed/truncated output, or deadline. Compare semantic
interpretations against independently fixed expected facets and source
constraints, not agreement alone. Preserve per-stage output and
failure evidence. Begin with a minimal representative cohort; only
extend if native schema and budget are demonstrated. The new runner is
not implemented, and actual token feasibility is still unmeasured.

Validation at 83bb1713: 393 Core, 20 scoped contract, 29 existing
selected regressions, strict Clippy/fmt, and identical 14 legacy scored
rows. No live calls. Known legacy review remains 7/17.

## R11 grouped scope comparison checkpoint

073308f21c2e6959ad243f9ec152e276d5434699 adds the offline
ScopedGroupedAdviceV1 comparison in scoped_contract/grouped.rs.
It reuses ScopedAdviceV1, original part indices, finite scope coverage
and the same agreement/owned-constraint and facet comparison functions.
The two interpretations must agree on explicit global scope and
global governing parts. Local group membership derives from complete
effective assertion scope and governing links, not a second mutable
group registry. A separate digest domain prevents old flat responses
from being consumed as grouped advice.

Every nonblank part must be accounted for. All assertions must include
the global governing parts and preserve global applicability. A local
part cannot be assigned incompatible scopes; shared broader conditions
must be global or remain unresolved. Alternative claims are excluded
from a requested facet only when finite conjunctions on identical
dimension sets have a demonstrably disjoint value set. This is
disjointness of proposed typed scopes, not independent semantic proof.
Missing dimensions, unknown scope, overlapping competing values,
unresolved contrast, unlinked context and missing requested results
remain unresolved. Broad required scope is not inferred from an
unproven union of partial alternatives. A relevant assertion must serve
at least one requested facet. The diagnostic result carries per-facet
original assertion and governing byte spans in original order, including
global restrictions. These spans are not a citation and cannot be used
to authorize concatenating fragments or exposing an answer. Full source
and conflicting alternatives must remain available.

This bounded slice does not interpret neutral headings, nested exceptions,
arbitrary Boolean conditions, shared partial local scopes or temporal
freshness. No grouped model wire, real document extraction, execution
or downstream admission/attribution integration yet. Both advisors can
still share an erroneous interpretation; AgreedUnverified deliberately
does not certify truth. Known independent anchors constrain but do not
solve unrestricted free-text semantics. Do not solve the remaining
limitations by deleting guards or adding provider-specific exceptions.

Ten grouped control groups pass, including ID-present/absent operations,
separate requested results, global and local link omission, overlap,
broad-scope coverage, stale stage/digest, owned constraints and Japanese
UTF-8 spans. Core 393/393, existing flat/compact contract 20/20,
selected existing regressions 29/29, strict Clippy/fmt pass. Original
14-case legacy scored rows remain identical. No provider calls.
R11 typed comparison is implemented for the bounded cases; R06/R07
free-text validation and R08 measurement runner remain open.
Next gate: review this representation and derive the smallest grouped
transport extension with a bounded feasibility runner, before live
measurement or admission integration. Do not reimplement the comparator
in the transport. Old runtime review remains 7/17.

## R13 regression correction and grouped compact transport

Review of 81ab839e found R12 lexical false disjointness (e.g. absent
versus omitted), R13 directional availability regression, R14 detached
diagnostics, and R15 whole-section partition/neutral context limitations.
R13 is corrected in 8d726fb2: a weaker positive availability assertion
in the same scope is not a contradiction when the shared implication
relation establishes the reverse direction. It must still serve another
requested facet; it cannot prove the stronger claim. Negative polarity,
event mismatch and absent stronger evidence remain unresolved.

f994885a adds the minimal grouped compact wire wrapper around the
existing compact schema and decoder, sharing the scope table. Global
scope index and global part links are explicit. Grouped responses have
a separate digest domain; missing fields, invalid references and old
protocol/stage identities are rejected. Original ordered source parts
remain unchanged. No additional mandatory model requests or new
comparison algorithm. Sample grouped operation fixture: serialized
requests 5057 + 5144 bytes, scripted replies 607 + 607 bytes; 192 output
tokens per call remains unmeasured. These are byte counts, not tokens.

R12 remains a real semantic risk; the prompt requires consistent
condition meanings but cannot establish canonical disjointness. Measure
against fixed semantic gold before considering integration. R14 and R15
remain pre-integration work. Do not expand rules based only on scripted
examples. Proposed minimal feasibility cohort and limits are recorded
in evaluation/engine080-scoped-feasibility-v1/README.md. Exact live
runner and admission are pending. Local read-only quota report for seven
requests returned HOLD/no_monitoring_observation; no provider calls.

Validation: Core 393/393, existing flat/compact 20/20, grouped 13/13,
selected existing regressions 29/29, strict Clippy/fmt, identical 14
legacy scored rows. No consuming-path change; old review remains 7/17.

## Scoped feasibility rehearsal and quota observation checkpoint

e8a74614 freezes three developer-authored cases and six exact request
pins; adds a Rust plan/score/loopback-only example and bounded offline
evaluation. Both stage outputs are independently scored against fixed
typed gold, not merely compared for agreement. The R12 common-error
counterexample is rejected by the scorer despite AgreedUnverified.
Actual Google adapter native-schema transmission verified against the
local fixture endpoint, all six slots and three cases pass. Seven
runner test groups (including five fault classes) and example strict
Clippy/fmt pass. No real provider calls. Runtime semantics unchanged.

078fa624 adds an explicit conservative seven-day observation option
without changing the default 25-hour report or live admission.
25-hour monitoring had no observation; seven-day total 138, planned
7, reserve 100, daily cap 500, billing disabled/unlinked confirmed.
All 16 management-observation tests pass. Do not treat this report as
a credential or run authorization. Next: narrowly scoped admitted
live path using the pinned requests and independent scorer, fresh
management and key binding and physical attempt accounting; then
actual six-slot feasibility measurement. No further semantic expansion
before that gate. Current output budget is not yet validated on a
real model. R12/R14/R15 and unrestricted free-text semantics remain
pre-integration concerns.

## First real scoped feasibility observation and targeted correction

Run 48078792748: metadata identity and one HTTP 200 generation
succeeded; F01-binding incomplete at 674 input, 176 output, 850 total
reported tokens. Remaining five slots withheld, no complete gold score.
The initial 192 ceiling is not feasible for that observed response.
The exact partial response also shows wrong role/condition/value
extraction; truncation alone cannot explain all of the observed issues.
Preserved original artifacts at 13d39a0f.

ed44bc4b introduces grouped compact v2 with flat envelope and clearer
instructions, reduced redundant input (not reduced evidence or
ownership constraints), shared typed decoding/comparison. Distinct
version digest; old six request pins unchanged. The same three cases
are pinned with a diagnostic-only 768 ceiling to observe complete
response behavior. Aggregate serialized request bytes -9.2%, scripted
reply bytes -1.0%; actual token reduction unproven. The 768 cap is not
a production decision. The first cohort remains immutable and held.
New protocol and v1/v2 offline tests pass (17 groups), Core 393, flat 20,
grouped 14, related 29 and unchanged 14 legacy rows. No new model calls.
Next: separately reviewed successor route for a bounded v2 real
observation; no new semantic infrastructure before measuring.

## Second observation and source-part ownership correction

Run 48086622516 obtained a complete HTTP 200 first-stage response
(586 input, 391 output, 977 total reported tokens), rejected by
existing validation for incompatible source roles/references. The
global scope was also overbroad. Immutable archive dca79da2.
e80682af adds a separate v3 part-membership wire: one role per part,
claim membership lists, locally derived global governing links,
shared typed parser and comparator. No removal of failed semantic
checks, no automatic normalization of arbitrary labels, and no
runtime admission. All existing pins and cases remain unchanged;
v3 is a separate prospective 768-token diagnostic. Serialized size
is slightly larger than v2, not a claimed efficiency win.

The new one-shot route uses the existing failure policy to record
fully accounted model-output failures and continue only the other
independent fixed slots; malformed advice cannot enter pair
comparison or acceptance. Operational/accounting failures still
stop, and any failed slot holds the cohort. This addresses the
repeated first-slot information bottleneck without retrying prior
requests. Exact prior observations and one current dispatch are
required; old routes remain closed. 32 offline evaluation and 13
governance groups, Core 393, flat 20, grouped 14, related 29 and
unchanged 14 legacy replay rows pass. No new model observations yet.

## 2026-12-10 — owner-approved scope freeze after v3 measurement

Decision: continue Engine 0.8.0 as an incremental successor of the released
0.7.6 architecture. Do not integrate or extend the experimental scoped
advisory transport (verbose/compact/grouped v1–v3) into the product path.
Do not dispatch another feasibility variant or increase output ceilings to
rescue it under this scope. Historical observations and exact runtime
coordinates remain immutable. This supersedes the earlier prospective
integration plan; it does not retroactively change its experimental results.

Evidence: [run 48438802823](https://github.com/git-ksk/reasoning-harness/actions/runs/48438802823)
at cc5588e25924c55355041138c6447bb4521f2387, attempt 1. Six generation
slots and one metadata request, six HTTP 200 completions, zero scored
slots, five invalid-advice slots and one incomplete response. 3,787 input,
2,735 output and 6,522 total reported generation tokens, no retry/fallback
or unattempted slots, complete usage accounting. Diagnostic 768-token
ceiling; not a production budget. The original live and offline JSON/JSONL
records are preserved with SHA-256 manifest in
`evaluation/engine080-scoped-feasibility-v1/live-observation-48438802823`
(transient pacer file excluded). The raw outputs show duplicate or
incompatible facets and role/membership errors; precise rejection-path
attribution still requires offline review. No new release or live
authorization. The v3 one-shot dispatch is consumed.

### Frozen product requirements

- #634: preserve existing public APIs, provider-neutral advisory stages,
  deterministic authority, exact original evidence/conditions/citations,
  qualification, verification, finalization and budget guards. Retain
  behavior-preserving responsibility separation, source-span integrity and
  demonstrably useful typed helpers. Do not replace the architecture.
- #665/#666: address reproduced launch/platform and real-document
  operation-scope residuals with minimal composable changes, not
  service-specific exceptions, guessed semantic equivalence or relaxed
  evidence gates. Preserve negatives, unknowns, conflicts and multilingual
  coverage. Unresolved cases must remain unresolved when support cannot
  be demonstrated.
- #635: retain measured stage-cost audit. No mandatory extra model stage,
  no weakening independent judgment and no speculative cost optimization.
  Compare equal-outcome calls/tokens/latency separately from newly
  recovered answers; defer changes when no redundancy is established.
- #488/#489/#491 remain conditional, #531/#620 and CLI #637 gates unchanged.
  No changes to released tags or historical gold, no acceptance by
  agreement alone, no paid fallback.

### Execution order and acceptance gates

1. Reuse the already reproduced 0.7.6 residuals and pinned #665/#666
   observations; do not repeat baseline discovery or the three failed
   feasibility scenarios merely to rediscover them. Keep 0.7.6 as the
   final matched evaluation baseline. Retain the 14-case and 17-case
   diagnostics separately.
2. Separate unadopted experimental APIs, transport, comparator-specific
   code and evaluation routes from the release surface. Preserve original
   research source at immutable revision d2a8a7fea156faa8ba75284cbf1d3adebc76aeb2
   and retain all manifests, cases, pins and observations. Restore the
   exact pre-experiment manual workflow; its unrelated routes and gates
   must remain byte-identical. Verify archived evidence in existing CI.
   Retain shared helpers used by the existing product path.
3. Fix only evidenced residuals with small independent changes,
   prospective positive/adversarial negatives, full source/authority
   checks and no regression. No new universal semantic grammar.
4. Compare the actual affected product path on identical pinned inputs
   and provider conditions, measure quality, physical usage and latency,
   preserve failed slots. Require full locked CI/Clippy, exact citations,
   no unsupported exposure, appropriate L3/L4 and independent acceptance
   before merge/release. No claim of general superiority from known cases.

Freeze is a scope decision, not completion or a waiver. #634/#635/#665/
#666 remain open; the current PR remains Draft. Any substantial extension
requires a separate reviewed scope decision. The owner subsequently
approved the simplified sequence and separation; no release or new model
dispatch is authorized by this checkpoint alone.

### 2026-12-10 — source trust and responsibility checkpoint

Owner-approved direction after the complementary-outcome checkpoint
`1148056a`: stop adding source phrase patterns to recover the remaining
#666 full-document case. Reassess the existing two advisory stages and
materialization boundary before changing product behavior. This is a
limited refinement of the frozen incremental scope, not permission to
revive the rejected scoped transport.

Distinguish source-local attribution from independently verified truth.
A supplied official document can be treated as the working source for
an explicitly attributed answer; a relevance check need not prove its
claims independently. Official status must be established by existing
provenance/authority policy, not by document self-assertion or a model
label. Source-local attribution does not certify current applicability,
external truth, freshness or satisfy a hard-verification target. Keep
existing downstream authority, conflict, verification and finalization
requirements unchanged.

The existing binding-v5 and qualification-v8 contracts explicitly
classify coarse relation independently of source truth. Their agreement
alone cannot prove the requested operation, conditions or complete
outcome. For #666, review which semantic judgments can be made by the
existing advisory stages without expanding the output contract, and
which concrete structural checks must remain deterministic. Prefer the
existing source-attribution proposal/assessment and exact original
bindings where they can demonstrably preserve all governing context,
including explicit-ID contrast and contradictory or incomplete material.
Do not accept a whole section merely because one fragment matches,
remove a deterministic guard without equivalent demonstrated coverage,
or introduce a mandatory additional model call. If the existing coarse
advice cannot safely distinguish requested conditions, retain abstention
and document the limitation rather than guessing.

Next review: trace the exact #666 real-document rejection and downstream
attribution/finalization gates; inventory reusable current interfaces;
write prospective matched positive/adversarial controls for a narrowly
justified correction. Preserve the 31 known scored rows, previous
observations and all independent acceptance gates. No baseline rediscovery,
new provider dispatch, API expansion, release or issue closure at this
checkpoint. Latest previously verified head 1148056a: 23/23 CI checks PASS;
full captured document remains unresolved.
