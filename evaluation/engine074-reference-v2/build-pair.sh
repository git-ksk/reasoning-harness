#!/usr/bin/env bash
# Build both published/candidate cores with the same evaluation-only reference
# client and dependency lock. This entry point has no credentials or model calls.
set -euo pipefail
BASELINE=4903cb6fb992eda988897e20ce911060ed97a395
CANDIDATE=b29ff36d2257dbc291c16942ed71acb37fb785a4
CLIENT=crates/reasoning-harness-cli/examples/engine074_reference_client_v2.rs
repo="$(git rev-parse --show-toplevel)"
cd "$repo"
pair="$1"
mkdir -p "$pair"
pair="$(cd "$pair" && pwd)"
test ! -e "$pair/build.json"
test "$(git rev-parse 'engine-v0.7.3^{commit}')" = "$BASELINE"
git diff --quiet "$CANDIDATE" HEAD -- crates/reasoning-harness-core crates/reasoning-harness-providers crates/reasoning-harness-cli/src Cargo.toml Cargo.lock
git diff --quiet "$BASELINE" "$CANDIDATE" -- crates/reasoning-harness-providers crates/reasoning-harness-cli Cargo.toml Cargo.lock
git diff --quiet HEAD -- "$CLIENT"
git ls-files --error-unmatch "$CLIENT" >/dev/null
head="$(git rev-parse HEAD)"
# Never share Cargo fingerprints/artifacts between different source roots.
# Both targets must be fresh, even if the operator exported CARGO_TARGET_DIR.
test ! -e "$pair/target-candidate"
test ! -e "$pair/target-baseline"
export CARGO_TARGET_DIR="$pair/target-candidate"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
cargo fetch --locked --target "$(rustc -vV | sed -n 's/^host: //p')"
cargo build --locked --offline -p reasoning-harness-cli --example engine074_reference_client_v2
cp "$CARGO_TARGET_DIR/debug/examples/engine074_reference_client_v2" "$pair/candidate"
work="$pair/baseline-src"
git worktree add --detach "$work" "$BASELINE"
trap 'git -C "$repo" worktree remove --force "$work"' EXIT
mkdir -p "$work/$(dirname "$CLIENT")"
cp "$CLIENT" "$work/$CLIENT"
cmp "$CLIENT" "$work/$CLIENT"
export CARGO_TARGET_DIR="$pair/target-baseline"
(cd "$work" && cargo build --locked --offline -p reasoning-harness-cli --example engine074_reference_client_v2)
cp "$CARGO_TARGET_DIR/debug/examples/engine074_reference_client_v2" "$pair/baseline"
python3 - "$pair" "$BASELINE" "$CANDIDATE" "$head" "$CLIENT" <<'PY'
import hashlib,json,sys,subprocess
from pathlib import Path
pair,baseline,candidate,head,client=sys.argv[1:]
p=Path(pair)
def digest(path):return hashlib.sha256(Path(path).read_bytes()).hexdigest()
with (p/'build.json').open('x') as f:
 json.dump(dict(baseline=baseline,candidate=candidate,head=head,client_sha256=digest(client),
                binaries={a:digest(p/a) for a in ('baseline','candidate')},
                rustc=subprocess.check_output(['rustc','--version'],text=True).strip()),f,indent=2)
PY
