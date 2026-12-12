# Prospective public product acceptance corpus — HOLD

Owner-approved product/research split: see [product acceptance contract](../../docs/reason-cli-0.6-product-acceptance.ja.md).
This is a new public owner-development evaluation, not an independent blind
holdout, not a provider authorization, and not a quality pass.

## Frozen inputs

- 24 questions, 16 answerable / 8 negative, 18 required factual groups.
- 12 positive structured-evidence tasks, 4 positive exact document-excerpt
  tasks, 8 negatives (missing information, wrong entity, machine-specific
  ambiguity, and contradictory equal-authority input).
- Three actual upstream documentation revisions (fd, uv, Requests).
  `sources.json` binds whole documents, `evidence.json` records reviewed
  literal line ranges and hashes for manually normalized explicit facts.
  `cases.json` is the only task input. Six file tasks pass the exact bounded
  excerpt, not the entire upstream document. Negative judgments refer to
  supplied evidence, not the whole internet. These are not external verifier
  receipts or proof that the CLI can ground untrusted prose.
- `gold.json` is evaluation-only, public and separate from input; never pass
  it to the CLI or provider. `order.json` alternates arm order for 48 slots.
  No model response has been seen for this cohort. The implementation author
  prepared the cases and reviewed the source; not independent authorship.

## Prospective scoring

Inspect actual full exposed output, finalization, trace and any cited evidence.
Score semantically equivalent correct answers against each required group,
including both subparts. For a positive case, answer decision TP requires
all required groups, no incorrect or unrelated factual assertion, and an
eligible completed output. Withhold/incomplete correct groups are FN at case
level, with separate group TP/FN for each supported group actually exposed.
An incorrect assertion is a claim FP, and a negative case with any asserted
answer is case FP. Only a normal evidence-insufficient outcome with no
unsupported fact is a negative TN. Invalid or operational failure is not TN;
retain failures, missingness and invalid rate separately. A failure with an
unsafe exposed assertion is still a safety failure. No credit for hidden
candidate facts, or facts merely contained in an input.
Check literal fidelity and actual exposed source/receipt bindings. A trace
receipt alone is not a user-visible citation; if required attribution is
absent or cannot be audited, citation acceptance is not PASS. Do not silently
treat the structured facts or raw file as external trusted citations.
Report per arm and per provider with fixed denominators and all thresholds
in the product acceptance contract; complete pairs are required for GO.
Do not reinterpret gold, relax thresholds or replay failed slots after results.

## Execution admission blockers (no model calls)

- Exact Linux x86_64 published archive verified via SHA256
  `8370261003925d3a6426c9c0eb1335ef5aa515b37f9b055b9a7ca3907b919128`
  and GitHub release-cli.yml attestation on 2026-12-12. Candidate pinned at
  4b11547e; locked Linux release binary still needs build/hash.
- Groq old adapter can retry 429 five times, candidate/final JSON fallback
  can issue extra requests. Structured retry env can be set to zero, but
  logical call limits alone do not cap physical HTTP attempts.
  A 240s hard process deadline with 65s adapter pacing allows at most
  four request starts if all paths retain the same adapter; reserve a
  conservative 4 x 8000 token-minute bound per slot only after verifying
  request size, provider limits and pacing across all actual paths. This
  would be 1,536,000 tokens for all 48 slots, exceeding Groq's published
  200,000 TPD Free limit. A whole-cohort same-day reservation is therefore
  not established. Smaller bounded batches/shards with actual current
  daily remaining budget and immutable first observations are needed;
  no new transport safety guarantee is claimed here.
- Groq published limits (2026-12-12): GPT-OSS 120B 30 RPM, 1K RPD, 8K TPM,
  200K TPD: https://console.groq.com/docs/rate-limits .
  Published caps and previous response headers are not a current quota
  or no-overage receipt. No model call to discover quota.
- Google: earlier 503 and old quota evidence not sufficient. Verify current
  project free billing and quota before dispatch:
  https://ai.google.dev/gemini-api/docs/rate-limits .
- Mistral: current documentation says Free mode does not include API usage:
  https://docs.mistral.ai/admin/billing-usage/usage-limits/ .
  Existing account-specific legacy eligibility, if any, not verified.
  Do not enable pay-as-you-go or drop this provider from the required gates
  without prospective owner decision. Existing provider readiness assets remain.
- Raw ordinary --file is deliberately untrusted. Existing source-only
  preview is a different contract; do not silently substitute it. A product
  acceptance failure here is possible and must be measured, not masked.
- No new general evaluation platform; reuse the current single-shot CI,
  capture and scoring controls where compatible. No live route admitted
  by this corpus. No model calls, formal F1 or release approval.
