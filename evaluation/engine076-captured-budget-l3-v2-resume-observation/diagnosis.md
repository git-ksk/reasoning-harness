# Offline root-cause isolation (2026-12-05)

Run 47464765054 (512) and 47476754565 (1024) returned HTTP 200,
finish incomplete. Exact logical request differs only in max_tokens.
Both model revision checks passed. Seed 86102; adapter temperature
1.0; actual Interactions endpoint with native JSON schema, no fallback.
635 input tokens both; 498 and 1010 output; 1133 and 1645 total.
The 3708-character V1 text is the exact prefix of the 8165-character
resume text. The complete repeated phrase (see raw text)
appears 9 and 26 times respectively within the first unclosed
claims[0].statement string. No second claim or closed JSON produced.
Raising the limit extends the same degenerate generation rather than
making progress. No answer exposed.

The actual affected stage is Engine 0.7.5 post-investigation
regeneration; 0.7.6's captured read-only reserve path instead requests
a final-answer renderer (offline verified). Both versions use identical
Google adapter source. The candidate schema permits an unrestricted
statement string even though the prompt requests a short label. Four
distinct archived completed candidate generations (deduplicated exact
request+response) use the identical schema with seed 76001, output
361,83,505,42 tokens. Therefore a blanket schema rejection is not
supported. This is a request-specific generation degeneration;
causality of seed, prompt, schema, sampling, or provider behavior is
not independently established. The adapter concatenates model_output
text segments; archived text is adapter output, not raw wire bytes.
The trace's groq provider label is the test adapter's hardcoded label,
not the actual transport, which is Google (journal, model revision,
fixture and HTTP telemetry). No production engine change.

## Proposed minimal prospective isolation (not authorized or dispatched)

Use the exact failed baseline ModelRequest at 1024 and actual existing
Google adapter, same model revision, temperature, native schema and
evidence. No production response acceptance, no historical mutation,
no automatic retry, no paid fallback. Prior 512 and 1024 observations
are controls, not successful paired slots.

A: change only random_seed from 86102 to 76001 (historical successful
candidate-generation seed). If a complete exact two-fact candidate is
returned, seed/sampling sensitivity is demonstrated for this request;
not universal proof of causality. The alternate seed must not be
selected post hoc to certify candidate superiority.

B: if A completes transport but repeats or otherwise fails content,
restore 86102 and change only the system wording to require the
statement to be the exact proposition key for directly bound facts
without restating metadata or generating commentary. No schema
weakening or removal of unbound/uncertain claim handling. This is
diagnostic only. Distinguish valid JSON, exact bindings/values/IDs,
and completion; check for new unsupported or extra claims. Stop on
transport or usage failure. If both fail, consider separately scoped
schema string bounds or other provider/model controls, not another
ceiling increase. New max 2 generation +1 model metadata call; at most
2048 new output tokens. Fresh quota, exact CI binding, separate
approval and frozen plan required before transport. No release credit
for diagnostic variants or operational baseline failures. A proper
paired acceptance still required after a prospective justified change.
