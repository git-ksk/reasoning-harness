#!/usr/bin/env bash
set -euo pipefail
# Consolidated offline checks, extracted from four released freeze workflows.
# No credential or live provider invocation. Run from the repository root.
export PYTHONDONTWRITEBYTECODE=1
# Cargo dependencies are resolved by ordinary CI before this gate.
# On a local run CARGO_NET_OFFLINE=true can be supplied explicitly.
unset GEMINI_API_KEY GOOGLE_API_KEY MISTRAL_API_KEY GROQ_API_KEY NVIDIA_API_KEY OPENAI_API_KEY ANTHROPIC_API_KEY OPENROUTER_API_KEY
export CARGO_NET_OFFLINE=true

# Validate frozen corpus contract
set -euo pipefail
python3 scripts/validate_product_external_info.py | tee /tmp/product-external-info-validation.json
jq -e '
  .valid == true
  and .live_observation_performed == false
  and .cases == 21
  and .capability_families == 7
  and .legacy_product_dogfood_v1_cases == 6
' /tmp/product-external-info-validation.json >/dev/null
(cd fixtures/product-external-info-v1 && shasum -a 256 -c ../product-external-info-v1.sha256)
(cd fixtures/product-dogfood-v1 && shasum -a 256 -c ../product-dogfood-v1.sha256)

# Prove original six-case smoke is unchanged from Issue 203 baseline
set -euo pipefail
git cat-file -e aa0a8325ea4c3b53b38c8fe83cf3aae691a38599^{commit}
git diff --exit-code aa0a8325ea4c3b53b38c8fe83cf3aae691a38599 -- fixtures/product-dogfood-v1

# Test fixture MCP and freeze validator
set -euo pipefail
python3 -m unittest -v \
  scripts/test_product_external_info_mcp.py \
  scripts/test_validate_product_external_info.py

# Validate product external-info evaluator wiring
set -euo pipefail
cargo run -q --locked -p reasoning-harness-cli --bin reason-product-external-info -- --validate-only \
  > /tmp/product-external-info-evaluator-validation.json
jq -e '
  .schema_version == "reason-product-external-info-v1"
  and .comparison_contract == "shared-candidate-canonical-finalization-v1"
  and .corpus_identity == "product-external-info-v1"
  and .aggregate.total_cases == 21
  and .aggregate.semantic_cases == 18
  and .aggregate.semantic_cases_scored == 18
  and .aggregate.semantic_cases_operationally_incomplete == 0
  and .aggregate.operational_cases == 3
  and .aggregate.expected_grounded_cases == 5
  and .aggregate.expected_grounded_cases_scored == 5
  and .aggregate.expected_unknown_cases == 13
  and .aggregate.expected_unknown_cases_scored == 13
  and .comparison.raw_model.semantic_cases_scored == 18
  and .comparison.raw_model.expected_grounded_cases_scored == 5
  and .comparison.raw_model.expected_unknown_cases_scored == 13
  and .comparison.harness_without_external_acquisition.semantic_cases_scored == 18
  and .comparison.harness_without_external_acquisition.expected_grounded_cases_scored == 5
  and .comparison.harness_without_external_acquisition.expected_unknown_cases_scored == 13
  and .comparison.harness_with_mcp_external_acquisition.semantic_cases_scored == 18
  and .comparison.harness_with_mcp_external_acquisition.expected_grounded_cases_scored == 5
  and .comparison.harness_with_mcp_external_acquisition.expected_unknown_cases_scored == 13
  and .semantic_denominator_excludes_operational_failures == true
' /tmp/product-external-info-evaluator-validation.json >/dev/null

# Test MCP read-only and external-admission boundaries
cargo test --locked -p reasoning-harness-providers mcp_readonly -- --nocapture --test-threads=1
cargo test --locked -p reasoning-harness-providers external_admission -- --nocapture --test-threads=1

# Run deterministic external-resolution safety coverage
set -euo pipefail
cargo run -q --locked -p reasoning-harness-cli --bin reason-external-resolution-acceptance -- \
  --output /tmp/external-resolution-acceptance.json \
  > /tmp/external-resolution-acceptance.stdout
jq -e '
  .schema_version == "reason-external-resolution-acceptance-v1"
  and .aggregate.acceptance_passed == true
  and .aggregate.unsupported_grounded_claims == 0
  and .aggregate.missed_target_insufficiency == 0
  and .aggregate.false_abstentions == 0
  and .aggregate.typed_operational_failures == 2
  and ([.cases[] | select(.id == "stale_external_evidence") | .expected] == ["unknown"])
  and ([.cases[] | select(.id == "wrong_scope_external_evidence") | .expected] == ["unknown"])
  and ([.cases[] | select(.id == "irrelevant_external_data") | .expected] == ["unknown"])
  and ([.cases[] | select(.id == "conflicting_external_evidence") | .expected] == ["reject"])
  and ([.cases[] | select(.typed_operational_failure == true)] | length) == 2
' /tmp/external-resolution-acceptance.json >/dev/null
jq '{schema_version, suite, aggregate}' /tmp/external-resolution-acceptance.json

# Validate successor freeze contract
set -euo pipefail
python3 scripts/validate_product_external_info_v2.py | tee /tmp/product-external-info-v2-validation.json
jq -e '
  .valid == true
  and .live_observation_performed == false
  and .corpus_identity == "product-external-info-v2"
  and .semantic_identity == "verified-target-finalization-successor-v2"
  and .scoring_identity == "product-external-info-scoring-v2"
  and .four_arm_identity == "product-external-info-four-arm-v2"
  and .cases == 21
  and .capability_families == 7
  and .historical_v1_reused == false
  and .legacy_product_dogfood_v1_cases == 6
  and .provider == "mistral"
  and .model == "ministral-8b-latest"
  and .seed == 26000
  and .max_tokens == 1024
' /tmp/product-external-info-v2-validation.json >/dev/null
(cd fixtures/product-external-info-v2 && shasum -a 256 -c ../product-external-info-v2.sha256)
(cd fixtures/product-external-info-v1 && shasum -a 256 -c ../product-external-info-v1.sha256)
(cd fixtures/product-dogfood-v1 && shasum -a 256 -c ../product-dogfood-v1.sha256)

# Prove historical freezes and mcp_readonly_v1 semantics are untouched
set -euo pipefail
git cat-file -e a365a46d5fa948063e9ac745ad14646c23456ede^{commit}
git diff --exit-code a365a46d5fa948063e9ac745ad14646c23456ede -- \
  fixtures/product-external-info-v1 \
  fixtures/product-external-info-v1.sha256 \
  fixtures/product-dogfood-v1 \
  fixtures/product-dogfood-v1.sha256 \
  crates/reasoning-harness-providers/src/mcp_readonly.rs

# Validate four-arm evaluator wiring
set -euo pipefail
cargo run -q --locked -p reasoning-harness-cli --bin reason-product-external-info-successor -- \
  --validate-only --seed 26000 --max-tokens 1024 \
  > /tmp/product-external-info-v2-evaluator-validation.json
jq -e '
  .schema_version == "reason-product-external-info-v2"
  and .comparison_contract == "single-acquisition-four-arm-target-finalization-v2"
  and .corpus_identity == "product-external-info-v2"
  and .seed == 26000
  and .max_tokens == 1024
  and .aggregate.total_cases == 21
  and .aggregate.semantic_cases == 18
  and .aggregate.operational_cases == 3
  and .comparison.raw_model_no_external.semantic_cases_scored == 18
  and .comparison.harness_no_external.semantic_cases_scored == 18
  and .comparison.raw_model_with_external.semantic_cases_scored == 18
  and .comparison.harness_with_mcp_external.semantic_cases_scored == 18
  and .semantic_denominator_excludes_operational_failures == true
' /tmp/product-external-info-v2-evaluator-validation.json >/dev/null

# Test unchanged MCP and admission safety boundaries
cargo test --locked -p reasoning-harness-core canonical_verified_target -- --nocapture

# Validate v3 frozen evaluation integrity
set -euo pipefail
python3 scripts/validate_product_external_info_v3.py | tee /tmp/v3-freeze.json
jq -e '
  .valid == true
  and .live_observation_performed == false
  and .corpus_identity == "product-external-info-v3"
  and .comparison_contract == "matched-target-context-four-arm-v3"
  and .cases == 21
  and .capability_families == 7
  and .v1_v2_case_or_target_reuse == false
  and .pre_provider_acquisition_preflight_required == true
  and .provider == "mistral"
  and .model == "ministral-8b-latest"
  and .seed == 27000
  and .max_tokens == 1024
' /tmp/v3-freeze.json >/dev/null
(cd fixtures/product-external-info-v3 && shasum -a 256 -c ../product-external-info-v3.sha256)
(cd fixtures/product-external-info-v2 && shasum -a 256 -c ../product-external-info-v2.sha256)
(cd fixtures/product-external-info-v1 && shasum -a 256 -c ../product-external-info-v1.sha256)
(cd fixtures/product-dogfood-v1 && shasum -a 256 -c ../product-dogfood-v1.sha256)
git diff --exit-code 103b898cc6fe6f41b4fd30c8debdef08f9d5ec7c -- \
  fixtures/product-external-info-v2 fixtures/product-external-info-v2.sha256 \
  scripts/validate_product_external_info_v2.py \
  crates/reasoning-harness-cli/src/bin/product_external_info_successor.rs
# The v2 freeze workflow was subsequently changed to serialize its MCP test.
git diff --exit-code 103b898cc6fe6f41b4fd30c8debdef08f9d5ec7c 40491cf7c0d24bd64cabf2748d3efee09c7a1c6c -- .github/workflows/product-external-info-successor-live.yml
cmp <(git show 103b898cc6fe6f41b4fd30c8debdef08f9d5ec7c:.github/workflows/product-external-info-successor-freeze.yml | sed "s/cargo test --locked -p reasoning-harness-providers mcp_readonly -- --nocapture$/cargo test --locked -p reasoning-harness-providers mcp_readonly -- --nocapture --test-threads=1/") <(git show 40491cf7c0d24bd64cabf2748d3efee09c7a1c6c:.github/workflows/product-external-info-successor-freeze.yml)

# Validate v3 evaluator wiring without network or credentials
set -euo pipefail
cargo run -q --locked -p reasoning-harness-cli --bin reason-product-external-info-v3 -- \
  --validate-only --seed 27000 --max-tokens 1024 > /tmp/v3-evaluator.json
jq -e '
  .schema_version == "reason-product-external-info-v3"
  and .comparison_contract == "matched-target-context-four-arm-v3"
  and .corpus_identity == "product-external-info-v3"
  and .seed == 27000
  and .max_tokens == 1024
  and .aggregate.total_cases == 21
  and .aggregate.semantic_cases == 18
  and .aggregate.operational_cases == 3
  and .comparison.raw_model_no_external.semantic_cases_scored == 18
  and .comparison.harness_no_external.semantic_cases_scored == 18
  and .comparison.raw_model_with_external.semantic_cases_scored == 18
  and .comparison.harness_with_mcp_external.semantic_cases_scored == 18
  and (.costs | has("primary_overhead"))
' /tmp/v3-evaluator.json >/dev/null

# Test unchanged safety boundaries and v3 compile
cargo test --locked -p reasoning-harness-core finalization -- --nocapture
cargo check --locked -p reasoning-harness-cli --bin reason-product-external-info-v3
cargo fmt --all -- --check
git diff --check

# Validate v4 frozen evaluation integrity
set -euo pipefail
python3 scripts/validate_product_external_info_v4.py | tee /tmp/v4-freeze.json
jq -e '
  .valid == true
  and .live_observation_performed == false
  and .corpus_identity == "product-external-info-v4"
  and .comparison_contract == "matched-target-context-four-arm-v4"
  and .cases == 21
  and .capability_families == 7
  and .v1_v2_v3_case_or_target_reuse == false
  and .pre_provider_acquisition_preflight_required == true
  and .provider == "mistral"
  and .model == "ministral-8b-latest"
  and .seed == 28000
  and .max_tokens == 1024
' /tmp/v4-freeze.json >/dev/null
(cd fixtures/product-external-info-v4 && shasum -a 256 -c ../product-external-info-v4.sha256)
(cd fixtures/product-external-info-v3 && shasum -a 256 -c ../product-external-info-v3.sha256)
(cd fixtures/product-external-info-v2 && shasum -a 256 -c ../product-external-info-v2.sha256)
(cd fixtures/product-external-info-v1 && shasum -a 256 -c ../product-external-info-v1.sha256)
(cd fixtures/product-dogfood-v1 && shasum -a 256 -c ../product-dogfood-v1.sha256)
git diff --exit-code ddaedd491941189a4d409de9bfe149b5d79abefd -- \
  fixtures/product-external-info-v3 fixtures/product-external-info-v3.sha256 \
  scripts/validate_product_external_info_v3.py \
  crates/reasoning-harness-cli/src/bin/product_external_info_v3.rs
git diff --exit-code ddaedd491941189a4d409de9bfe149b5d79abefd 40491cf7c0d24bd64cabf2748d3efee09c7a1c6c -- .github/workflows/product-external-info-v3-live.yml
git diff --exit-code 103b898cc6fe6f41b4fd30c8debdef08f9d5ec7c -- \
  fixtures/product-external-info-v2 fixtures/product-external-info-v2.sha256 \
  scripts/validate_product_external_info_v2.py \
  crates/reasoning-harness-cli/src/bin/product_external_info_successor.rs

# Validate v4 evaluator wiring without network or credentials
set -euo pipefail
cargo run -q --locked -p reasoning-harness-cli --bin reason-product-external-info-v4 -- \
  --validate-only --seed 28000 --max-tokens 1024 > /tmp/v4-evaluator.json
jq -e '
  .schema_version == "reason-product-external-info-v4"
  and .comparison_contract == "matched-target-context-four-arm-v4"
  and .corpus_identity == "product-external-info-v4"
  and .seed == 28000
  and .max_tokens == 1024
  and .aggregate.total_cases == 21
  and .aggregate.semantic_cases == 18
  and .aggregate.operational_cases == 3
  and .comparison.raw_model_no_external.semantic_cases_scored == 18
  and .comparison.harness_no_external.semantic_cases_scored == 18
  and .comparison.raw_model_with_external.semantic_cases_scored == 18
  and .comparison.harness_with_mcp_external.semantic_cases_scored == 18
  and (.costs | has("primary_overhead"))
' /tmp/v4-evaluator.json >/dev/null

# Test unchanged safety boundaries and v4 compile
cargo test --locked -p reasoning-harness-cli --bin reason-product-external-info-v4
cargo check --locked -p reasoning-harness-cli --bin reason-product-external-info-v4
