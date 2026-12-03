# Harness Engine 0.7.5 — Diagnostic and evaluation maturity

[日本語](engine-0.7.5-release.ja.md)

**Versioned candidate; not yet published.** Engine-only source release,
proposed tag `engine-v0.7.5`, normal source release with latest=false.
Published Reason CLI 0.5.5 / Engine 0.6.1 remains unchanged.

- #642: block unambiguous standalone numeric sign reversals before semantic
  assessment and materialization; preserve the existing assessment authority,
  exact quotations, mixed-sign/range ambiguity and error contract.
- #632/#633/#644/#645: improve diagnostic attribution, bounded evaluation
  checkpointing, archived quality-delta interpretation and release readiness.
- #636/#641: preserve frozen evidence and required CI gates while reducing
  workflow definitions from 138 to 18. This is an inventory reduction, not
  a demonstrated runner-time or billing saving. Common entrypoint work #656
  remains separate.
- #465: improve test-only legacy MCP fixture controls; original runtime,
  mandatory serial lane and historical evidence remain intact. The root
  cause of every historical intermittent transport failure remains unknown.

Focused L3: first [run 47157903109](https://github.com/git-ksk/reasoning-harness/actions/runs/47157903109),
Gemini 3.5 Flash-Lite, six paired synthetic source-local cases. Both arms
4/4 faithful finalizations and zero unsafe output; candidate blocks both
adverse proposals before dispatch. Generation requests 6→4 and tokens
2854→1904 on this slice; all usage accounted, zero retries. This is not
a general accuracy or independent certification result. See the
[first-observation archive](../evaluation/engine075-signed-numeric-live-v1-results/README.md).

#531/#620 and CLI adoption remain separate HOLD; #634/#635 remain planned
for 0.8.0. No additional live runs authorized. Exact versioned-head CI,
merged-tree acceptance and separate publication approval are still required.
