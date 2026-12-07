# Engine 0.8.0 — scoped semantic architecture (#634, #665, #666, #635)

Status: approved development direction; staged implementation, not acceptance.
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
