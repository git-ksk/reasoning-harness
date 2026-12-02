#!/usr/bin/env python3
"""Verify the release-version-only delta from the accepted 0.7.4 runtime."""
import hashlib
import json
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RUNTIME = "3b2af66ba5d941c7707ca93be6003fb3df894a06"
CLIENT = "crates/reasoning-harness-cli/examples/engine074_reference_transform.rs"
MANIFEST = "crates/reasoning-harness-core/Cargo.toml"
LOCK = "Cargo.lock"

def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)

def verify():
    paths = ["crates/reasoning-harness-core", "crates/reasoning-harness-providers",
             "crates/reasoning-harness-cli/src", "Cargo.toml", LOCK]
    changed = set(git("diff", "--name-only", RUNTIME, "--", *paths).decode().splitlines())
    assert changed == {MANIFEST, LOCK}, changed
    for name, old, new in [
        (MANIFEST, b'version = "0.7.3"', b'version = "0.7.4"'),
        (LOCK, b'name = "reasoning-harness-core"\nversion = "0.7.3"',
         b'name = "reasoning-harness-core"\nversion = "0.7.4"'),
    ]:
        historical = git("show", f"{RUNTIME}:{name}")
        assert historical.count(old) == 1
        assert (ROOT / name).read_bytes() == historical.replace(old, new), name
    archive = ROOT / "evaluation/engine074-reference-transform-v2-first-observation"
    manifest = json.loads((archive / "archive-manifest.json").read_text())
    assert manifest["run_id"] == 46768998395 and manifest["artifact_id"] == 15552485034
    assert manifest["runtime"] == RUNTIME and len(manifest["files"]) == 18
    for name, digest in manifest["files"].items():
        assert hashlib.sha256((archive / name).read_bytes()).hexdigest() == digest, name
    live = json.loads((archive / "live/summary.json").read_text())
    assert live["build"]["runtime"] == RUNTIME
    assert hashlib.sha256((ROOT / CLIENT).read_bytes()).hexdigest() == live["build"]["client_sha256"]
    assert live["new_usage"]["http_attempts_observed"] == 2
    assert live["new_usage"]["usage_complete"] and live["combined_attempts"] == 37
    assert len(live["rows"]) == 2 and all(r["structural_pass"] and r["citation_integrity"] for r in live["rows"])
    print("Engine 0.7.4 runtime version-only delta and successor archive integrity: PASS")

if __name__ == "__main__":
    verify()
