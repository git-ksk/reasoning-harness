#!/usr/bin/env bash
set -euo pipefail
export V12_ADOPTION_FREEZE_COMMIT=49656e83316bdfc1dfe4cc4b84b75eab264924f9
export PYTHONDONTWRITEBYTECODE=1
export CARGO_NET_OFFLINE=true

# Verify canonical materialized source identity
set -euo pipefail
CHECKSUMS=fixtures/mcp-identity-context-v12-adoption.sha256
cmp "$CHECKSUMS" <(git show "$V12_ADOPTION_FREEZE_COMMIT:$CHECKSUMS")
grep -v '  Cargo.lock$' "$CHECKSUMS" | shasum -a 256 --check
EXPECTED_LOCK_SHA="$(awk '$2 == "Cargo.lock" {print $1}' "$CHECKSUMS")"
ACTUAL_FROZEN_LOCK_SHA="$(git show "$V12_ADOPTION_FREEZE_COMMIT:Cargo.lock" | shasum -a 256 | awk '{print $1}')"
test "$EXPECTED_LOCK_SHA" = "$ACTUAL_FROZEN_LOCK_SHA"
grep -Fq 'reason-mcp-identity-context-gate-benchmark-v12' \
  crates/reasoning-harness-cli/src/bin/mcp_identity_gate_benchmark.rs

# Refuse observed holdout material in adoption branch
set -euo pipefail
test ! -e fixtures/mcp-identity-context-v3-holdout-v1.json
test ! -e fixtures/mcp-identity-context-v3-holdout-selection.json
test ! -e scripts/apply_identity_context_holdout_v1_v14.py
test ! -e .github/workflows/mcp-identity-context-holdout-v1-once.yml

# Run deterministic Python contracts
set -euo pipefail
python3 -m py_compile \
  scripts/identity_gate_v2.py \
  scripts/test_identity_gate_v2.py \
  scripts/knowledge_search_fused_mcp.py \
  scripts/test_identity_tool_request_accounting.py
python3 -m unittest -v \
  scripts/test_identity_gate_v2.py \
  scripts/test_identity_tool_request_accounting.py

# Test materialized stable benchmark directly
set -euo pipefail
cargo test --locked -p reasoning-harness-cli --bin reason-mcp-identity-gate-benchmark
cargo check --locked -p reasoning-harness-cli --bin reason-mcp-identity-gate-benchmark

# Confirm tests do not rewrite the frozen source
set -euo pipefail
CHECKSUMS=fixtures/mcp-identity-context-v12-adoption.sha256
cmp "$CHECKSUMS" <(git show "$V12_ADOPTION_FREEZE_COMMIT:$CHECKSUMS")
grep -v '  Cargo.lock$' "$CHECKSUMS" | shasum -a 256 --check
