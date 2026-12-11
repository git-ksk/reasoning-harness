# Engine 0.8.0 — remaining source-scope gate (#634, #665, #666)

2026-12-07. Developer design checkpoint, not a release acceptance.

The bounded corrections recover all seven supported and preserve all
seven withheld synthetic reference-client controls. They are not a
general document grammar: an actual heterogeneous versioning section
still returns Unresolved/Ambiguous. The latest raw-Markdown diagnostics
record URL, full-source hash, exact section byte range, section hash,
and decisions without copying the original documents. The added recovery
section is diagnostic only, not a new independently labeled case.
In the troubleshooting document, NULL-version and Object Lock caveats
also make a blanket retention assertion inappropriate without scope
review.

## Contract boundary

- EvidenceRelevanceCandidate currently carries source/evidence IDs and
  text signals, not a validated mapping of each proposition to original
  source byte ranges. SourceAttributionBinding already has SourceTextSpan
  and exact source/evidence identity, but is consumed later.
- Whole-section admission followed by whole-section quotation or
  translation cannot represent selective support and governing
  conditions safely merely by recognizing one favorable sentence.
- A support predicate, GA predicate, occurrence date, explanatory
  purpose, and operation condition/result are distinct propositions.
  A compatible adjacent clause can add a missing facet, but cannot
  borrow a different condition, owner or authority ceiling.

## Next implementation boundary (proposed, not yet implemented)

Reuse source-attribution spans and existing two-stage advisory flow.
Before promoting a scoped candidate, require a lossless, bounded view of
its original bytes with explicit source/evidence identity and governing
context. Distinguish fact spans, condition/governing spans, and
non-supporting contrast; do not allow a model-selected fragment alone
to clear contradictory or unclassified material. Deterministic
range/UTF-8/binding validation must precede use; unrecognized or
insufficient scope remains unresolved. Scope extraction does not itself
confer authority. Keep independent verification and citation checks.
Do not add a mandatory new model call; first assess whether the existing
requests can carry the required scope under the same budget. If an
advisory schema or public API must change, version the new contract and
preserve legacy callers/frozen replay, rather than silently altering
a consumer's required inputs.

Freeze separate development controls before runtime changes:
complete real sections with their actual headings and hashes; synthetic
cross-domain condition/action/result scope; omitted conditions,
overlapping/invalid/foreign spans, unknown or contradictory omitted
context, clipped UTF-8, quote/negation, title-only, injection, and
independent advice disagreement. Evaluate actual finalization and exact
citation to the original source, not only relevance. A supported subset
may be exposed only when the existing authority and all requested
facets warrant it; otherwise withhold without claiming that the whole
document is irrelevant.

No new mandatory stage, provider-specific allowlist, historical
fixture edit, production integration code, or release. Do not close
#665/#666 while full announcement/real-section handling and relevant
fresh affected-path evaluation are outstanding.

## Structural implementation checkpoint

Runtime b0303334f3479603948346230818edac6e699756 implements
`source_scope::SourceScopeLayoutV1` with the explicitly versioned
`reason-source-scope-layout-v1` contract. It binds source/evidence IDs
and a SHA-256 of the exact stored evidence observation (reuses the
workspace's locked sha2 version), then checks a gapless, ordered,
nonoverlapping, nonempty UTF-8 partition of at most 256 parts. The
validated view borrows immutable original bytes; it does not normalize
them, select favorable clauses, or infer semantic authority. A
layout's Assertion, GoverningContext, Contrast and Unclassified roles
are proposed annotations, not admission decisions. Serialized layouts
must be validated again against their evidence. The hash binds the
stored observation, not the authenticity or completeness of an upstream
document. Capture hashes once after structural validation.

The existing attribution excerpt extraction and state validation
share the same checked byte-span primitive; prior nonblank and
authority checks are retained. The new public layout contract does
not replace or change the v30 relevance request/response contract.
It is not yet used for semantic scope inference or scoped admission;
the three real-source diagnostic cases remain unresolved. A subsequent
phase must bind semantic roles, conditions and proposed citation ranges
to complete context through the actual consuming path, without treating
unreviewed annotations or absent context as proof.

Verification on the implementation coordinate: Core 390/390,
new structural/attribution controls 8/8, related reconciliation,
presentation, historical replay, launch and operation controls 20/20;
strict Core Clippy and fmt PASS. A fresh offline build of the existing
reference client reproduced all 14 previous scored rows exactly,
including initial request hashes, qualification, assessment,
byte spans, claims, citations and finalization. No new live calls.
No changes to frozen observations. New-head full CI and independent
acceptance remain required.

CI repair: the prior head 6c5624a7 failed the retired-route reference
guard because the new archived source-scope observations and read-only
cost aggregator contain historical route/contract identifiers. An
explicit manifest pins exactly the six reviewed files and matching
reference lines (4db7da99). No path exemption, route reactivation,
or change to historical manifests. Local retired-route verification
and the expanded governance suite passed, including file/manifest
tamper rejection (a5eebfa0). Exact-head CI must still pass.
