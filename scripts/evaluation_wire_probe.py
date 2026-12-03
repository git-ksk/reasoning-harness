"""Read-only loopback wire proof; no real credential, provider, or live authorization."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess

from evaluation_checkpoint import need, strict_json, request_identity
from evaluation_pair_probe import verify_saved

ROOT = Path(__file__).resolve().parents[1]
PROFILE = ROOT / "evaluation/engine075-signed-numeric-v1/profile.json"
ARCHIVE = PROFILE.with_name("offline-observation.json")
ARCHIVE_SHA = "d9aa96d240ee3957dc96a2216ae94a66775d8018cc2b0a6233551489f5f1832a"
PROBE = ROOT / "evaluation/engine075-signed-numeric-wire-v1/probe.rs"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def verify_rows(saved, cases, rows):
    expected = {(r["case_id"], r["arm"]): r for r in saved["observations"] if r["outcome"] == "request"}
    faithful = {c["id"]: c["expected_faithful"] for c in cases}
    need(len(rows) == len(expected) == 10, "wire_coverage")
    seen = set()
    body_by_slot = {}
    for row in rows:
        slot = row["case_id"], row["arm"]
        need(slot in expected and slot not in seen, "wire_slot")
        seen.add(slot)
        request = request_identity(expected[slot]["record"])["request"]
        body = row["wire_body"].encode()
        actual = strict_json(body)
        want = {"model": "gemini-3.5-flash-lite", "input": request["task"],
                "response_format": {"type": "text", "mime_type": "application/json",
                                    "schema": request["output_format"]["schema"]},
                "generation_config": {"max_output_tokens": 1024, "seed": 74004, "temperature": 1.0},
                "store": False}
        if request.get("system") is not None:
            want["system_instruction"] = request["system"]
        need(actual == want and len(body) <= 16000, "wire_contract")
        response = row["response"]
        need(response["model"] == want["model"] and response["provider_attempts"] == 1
             and response["finish_reason"] == "completed"
             and response["usage"] == {"input_tokens":20,"output_tokens":10,"total_tokens":30},
             "scripted_response")
        assessment = strict_json(response["text"])
        desired = {"binding_attributions":["attributable"],"support":"fully_supported","disposition":"preserved"} if faithful[slot[0]] else {"binding_attributions":["not_attributable"],"support":"unsupported","disposition":"strengthened_or_unsupported"}
        need(assessment == desired, "scripted_assessment")
        body_by_slot[slot] = body
        row["wire_sha256"], row["wire_bytes"] = sha(body), len(body)
        row["model_request_sha256"] = expected[slot]["record"]["request_sha256"]
    for case in cases:
        if case["candidate_request_expected"]:
            need(body_by_slot[(case["id"],"baseline")] == body_by_slot[(case["id"],"candidate")], "paired_wire_drift")
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--target-dir", required=True, type=Path)
    args = parser.parse_args()
    need(not args.output.exists(), "existing_output")
    saved = verify_saved(PROFILE, ARCHIVE, ARCHIVE_SHA)
    # All runtime source and lock bytes are the same as the previously
    # observed correction; test-only and tooling changes are separate.
    need(not git("diff", "638be804c8780cd7a93f1bcbac18432152495c8f", "--",
                 "crates/reasoning-harness-providers/src", "crates/reasoning-harness-core/src",
                 "crates/reasoning-harness-cli/src", "Cargo.toml", "Cargo.lock"), "runtime_drift")
    cases = strict_json(PROFILE.with_name("cases.json").read_bytes())
    faithful = {c["id"]: c["expected_faithful"] for c in cases}
    inputs = [{"case_id":r["case_id"],"arm":r["arm"],"request":r["record"]["request"],
               "faithful":faithful[r["case_id"]]} for r in saved["observations"] if r["outcome"] == "request"]
    example = ROOT / "crates/reasoning-harness-providers/examples/engine075_wire_probe.rs"
    need(not example.exists(), "example_collision")
    example.parent.mkdir(exist_ok=True)
    env = {k:os.environ[k] for k in ("PATH","HOME","CARGO_HOME","RUSTUP_HOME","TMPDIR","SYSTEMROOT") if k in os.environ}
    env.update(CARGO_NET_OFFLINE="true", CARGO_INCREMENTAL="0", CARGO_PROFILE_DEV_DEBUG="0",
               CARGO_TARGET_DIR=str(args.target_dir.resolve()), NO_PROXY="127.0.0.1,localhost")
    source = PROBE.read_bytes()
    try:
        with example.open("xb") as f:
            f.write(source)
        result = subprocess.check_output(["cargo","run","--offline","--locked","-q","-p",
                    "reasoning-harness-providers","--example","engine075_wire_probe"],
                    cwd=ROOT,env=env,input=json.dumps(inputs),text=True,timeout=120)
    finally:
        if example.exists() and example.read_bytes() == source:
            example.unlink()
    rows = verify_rows(saved,cases,strict_json(result))
    out = {"schema":"engine075-loopback-wire-v1","runtime_source":git("rev-parse","HEAD"),
           "archived_observation_sha256":ARCHIVE_SHA,"probe_sha256":sha(source),"rows":rows,
           "loopback_requests":10,"real_provider_calls":0,"live_authorized":False,
           "scripted_usage_not_provider_usage":True}
    with args.output.open("x",encoding="utf-8") as f:
        json.dump(out,f,ensure_ascii=False,indent=2)
        f.write("\n")
    print(json.dumps({"loopback_requests":10,"bytes":sum(r["wire_bytes"] for r in rows),
                      "max_bytes":max(r["wire_bytes"] for r in rows),"real_provider_calls":0,
                      "live_authorized":False}))


if __name__ == "__main__":
    main()
