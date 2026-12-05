"""One-shot prospective #658 comparison. Offline preflight never reads credentials."""
import argparse
import datetime as dt
import hashlib
import hmac
import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time
import urllib.request

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
REPO = "git-ksk/reasoning-harness"
BRANCH = "fix/658-engine076-target-completeness"
WORKFLOW = ".github/workflows/google-quota-single-probe.yml"
TARGET = "operation-076"
MODEL = "gemini-3.5-flash-lite"
ARMS = ("baseline", "candidate")
CLIENT = Path("crates/reasoning-harness-cli/examples/engine074_reference_client_v2.rs")
BASE = "d401e05c8e2e7c88cc5fda3ee0adfbb6de50e5e9"
CAND = "c96deae9b16c0d3860e76771e6295b99df4031d9"
SHA = re.compile(r"[0-9a-f]{64}")
spec = importlib.util.spec_from_file_location("historical_reference", ROOT / "evaluation/engine074-reference-v2/run.py")
old = importlib.util.module_from_spec(spec)
spec.loader.exec_module(old)
need = old.need
Hold = old.Hold


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def utc():
    return dt.datetime.now(dt.timezone.utc)


def git(*args, cwd=ROOT):
    return subprocess.check_output(["git", *args], cwd=cwd, text=True).strip()


def plan():
    manifest = json.loads((HERE / "manifest.json").read_text())
    for name, expected in manifest.items():
        path = HERE / name
        need(path.resolve().is_relative_to(HERE) and digest(path) == expected, "frozen_manifest")
    p = json.loads((HERE / "plan.json").read_text())
    need(p["baseline"] == BASE and p["candidate"] == CAND and p["model"] == MODEL
         and p["max_generation_attempts"] == 32 and p["max_metadata_attempts"] == 1
         and p["max_generation_attempts_per_arm"] == 4
         and p["max_output_tokens_per_request"] == 1024 and p["max_output_tokens_per_arm"] == 4096
         and p["max_output_tokens_session"] == 32768 and p["max_reported_total_tokens_per_arm"] == 32192
         and p["max_reported_total_tokens_session"] == 257536 and p["max_session_seconds"] == 3600
         and p["min_interval_seconds"] == 30 and p["max_attempts_per_request"] == 1
         and p["paid_fallback"] is False, "approved_budget")
    need(digest(HERE / "cases.json") == p["cases_sha256"]
         and digest(ROOT / CLIENT) == p["reference_client_sha256"], "client_or_case_pin")
    cases = json.loads((HERE / "cases.json").read_text())
    need([c["id"] for c in cases] == p["case_order"] and p["arm_order"] == list(ARMS), "cohort")
    return p, cases


def adapted_client():
    # No modification of historical source or admission identity. Generate a
    # new temporary client differing only in its own branch/admission guard.
    raw = (ROOT / CLIENT).read_bytes()
    for a, b in [(b'"eval-engine074-reference-v2"', ('"' + BRANCH + '"').encode()),
                 (b'"ENGINE074_REFERENCE_ADMITTED"', b'"ENGINE076_OPERATION_ADMITTED"')]:
        need(raw.count(a) == 1, "admission_guard_drift")
        raw = raw.replace(a, b)
    return raw


def build(pair):
    pair.mkdir(parents=True, exist_ok=False)
    p, _ = plan()
    source = adapted_client()
    proof = {"head": git("rev-parse", "HEAD"), "baseline": BASE, "candidate": CAND,
             "client_sha256": hashlib.sha256(source).hexdigest(), "binaries": {}}
    for arm, sha in [("baseline", BASE), ("candidate", CAND)]:
        path = pair / (arm + "-src")
        git("worktree", "add", "--detach", str(path), sha)
        try:
            need(git("rev-parse", "HEAD", cwd=path) == sha, "source_identity")
            need(digest(path / CLIENT) == p["reference_client_sha256"], "source_client_pin")
            (path / CLIENT).write_bytes(source)
            env = {k: os.environ[k] for k in ("PATH", "HOME", "CARGO_HOME", "RUSTUP_HOME", "TMPDIR", "SystemRoot") if k in os.environ}
            target = pair / ("target-" + arm)
            env.update(CARGO_TARGET_DIR=str(target), CARGO_NET_OFFLINE="true", CARGO_INCREMENTAL="0", CARGO_PROFILE_DEV_DEBUG="0", CARGO_BUILD_JOBS="4")
            subprocess.run(["cargo", "build", "--locked", "--offline", "-p", "reasoning-harness-cli", "--example", CLIENT.stem], cwd=path, env=env, check=True, timeout=600)
            binary = pair / arm
            binary.write_bytes((target / "debug/examples" / CLIENT.stem).read_bytes())
            binary.chmod(0o700)
            proof["binaries"][arm] = digest(binary)
        finally:
            (path / CLIENT).write_bytes((ROOT / CLIENT).read_bytes())
            git("worktree", "remove", str(path))
    old.write_new(pair / "build.json", proof)


def preflight(pair, out):
    p, cases = plan()
    proof = json.loads((pair / "build.json").read_text())
    need(proof["head"] == git("rev-parse", "HEAD") and proof["baseline"] == BASE and proof["candidate"] == CAND
         and proof["client_sha256"] == hashlib.sha256(adapted_client()).hexdigest(), "build_identity")
    for arm in ARMS:
        need(digest(pair / arm) == proof["binaries"][arm], "binary_pin")
    out.mkdir(parents=True, exist_ok=False)
    expected = json.loads((HERE / "preflight-summary.json").read_text())["rows"]
    rows = []
    for c in cases:
        for arm in ARMS:
            result, score = old.invoke(pair, out, arm, c, "offline")
            row = dict(id=c["id"], arm=arm, **score, scripted_stages=len(result["stages"]),
                       initial_hashes=[s["request_sha256"] for s in result["stages"][:2]])
            need(row == next(x for x in expected if x["id"] == c["id"] and x["arm"] == arm), "rehearsal_drift")
            rows.append(row)
    old.write_new(out / "preflight.json", {"proof": proof, "rows": rows, "status": "PASS", "provider_calls": 0})
    return proof, cases, rows


def admission(env, att, proof, now):
    need(env.get("GITHUB_ACTIONS") == "true" and env.get("GITHUB_EVENT_NAME") == "workflow_dispatch"
         and env.get("GITHUB_REF") == "refs/heads/" + BRANCH and env.get("GITHUB_REF_NAME") == BRANCH
         and env.get("GITHUB_REPOSITORY") == REPO and env.get("GITHUB_RUN_ATTEMPT") == "1"
         and env.get("ENGINE076_TARGET") == TARGET
         and env.get("GITHUB_WORKFLOW_REF") == REPO + "/" + WORKFLOW + "@refs/heads/" + BRANCH
         and env.get("GITHUB_SHA") == proof["head"], "not_one_shot_ci")
    need(att.get("approval") == "engine076-operation-32-plus-1"
         and att.get("head") == proof["head"] and att.get("plan_sha256") == digest(HERE / "plan.json")
         and att.get("model") == MODEL
         and att.get("credential_binding") == "unchanged_ci_fingerprint_47157903109"
         and att.get("prior_run_id") == 47157903109
         and att.get("credential_metadata_unchanged") is True, "approval_identity")
    checked, expires = (dt.datetime.fromisoformat(att[k]) for k in ("checked_utc", "expires_utc"))
    need(checked.tzinfo is not None and expires.tzinfo is not None and checked <= now < expires
         and (expires - checked).total_seconds() <= 3600, "attestation_expired")
    need(att.get("billing_enabled") is False and att.get("billing_account_linked") is False
         and att.get("pages_complete") is True and att.get("monitoring_window_hours", 0) >= 25
         and att.get("free_requests_per_day") == 500 and att.get("free_requests_per_minute") == 15
         and att.get("free_input_tokens_per_minute") == 250000, "free_quota_policy")
    used = att.get("observed_all_api_requests")
    need(type(used) is int and 0 <= used and used + 33 + 100 <= 500, "free_quota_insufficient")
    return expires


def history(env, data):
    rows = data["workflow_runs"]
    need(data["total_count"] == len(rows) == 1, "prior_or_incomplete_dispatch")
    r = rows[0]
    need(r["id"] == int(env["GITHUB_RUN_ID"]) and r["run_attempt"] == 1
         and r["head_sha"] == env["GITHUB_SHA"] and r["head_branch"] == BRANCH
         and r["event"] == "workflow_dispatch" and r["path"].split("@", 1)[0] == WORKFLOW, "run_identity")


def key_bound(key, expected):
    # Same CI-only fingerprint contract as the accepted #642 first observation.
    # The management-side attestation relies on unchanged credential metadata
    # and the previously established billing project, not a new key retrieval.
    return bool(key and SHA.fullmatch(expected)
                and hmac.compare_digest(hashlib.sha256(key.encode()).hexdigest(), expected))


def live(pair, out, pre):
    # Missing or mismatched admission fails before even the metadata request.
    p, cases = plan()
    proof, pins = pre["proof"], {(r["id"], r["arm"]): r["initial_hashes"] for r in pre["rows"]}
    need(pre["status"] == "PASS" and proof["head"] == git("rev-parse", "HEAD")
         and proof["baseline"] == BASE and proof["candidate"] == CAND
         and proof["client_sha256"] == hashlib.sha256(adapted_client()).hexdigest()
         and all(digest(pair / a) == proof["binaries"][a] for a in ARMS), "preflight_identity")
    for c in cases:
        for arm in ARMS:
            saved = json.loads((HERE / "offline" / (c["id"] + "-" + arm + ".json")).read_text())
            need(pins[(c["id"], arm)] == [s["request_sha256"] for s in saved["stages"][:2]], "request_pin")
    att = json.loads(os.environ.pop("ENGINE076_OPERATION_L3_ADMISSION_JSON", "{}"))
    expires = admission(os.environ, att, proof, utc())
    data = json.loads(subprocess.check_output(["gh", "api", f"repos/{REPO}/actions/workflows/google-quota-single-probe.yml/runs",
        "--method", "GET", "-f", "branch=" + BRANCH, "-f", "event=workflow_dispatch", "-f", "per_page=100"], stderr=subprocess.DEVNULL))
    history(os.environ, data)
    key = os.environ.pop("GEMINI_API_KEY", "")
    fingerprint = os.environ.pop("ENGINE620_GEMINI_KEY_SHA256", "")
    need(key_bound(key, fingerprint), "project_key_binding")
    out.mkdir(parents=True, exist_ok=False)
    started = time.monotonic()
    rows, failure = [], None
    attempts = total = output = metadata_attempts = 0
    def remaining():
        return min(3600 - (time.monotonic() - started), (expires - utc()).total_seconds())
    try:
        need(remaining() > 30, "deadline")
        url = "https://generativelanguage.googleapis.com/v1beta/models/" + MODEL
        req = urllib.request.Request(url, headers={"x-goog-api-key": key, "Accept": "application/json"})
        old.write_new(out / "metadata-dispatch.json", {"model": MODEL, "attempt": 1})
        metadata_attempts = 1
        with urllib.request.build_opener(old.NoRedirect()).open(req, timeout=20) as res:
            need(res.status == 200 and res.geturl() == url, "metadata_origin")
            raw = res.read(1000001)
        metadata = json.loads(raw)
        need(len(raw) <= 1000000 and metadata.get("name") == "models/" + MODEL
             and metadata.get("version") == p["required_model_revision"], "model_revision")
        old.write_new(out / "admission.json", {"model": MODEL, "revision": metadata["version"], "metadata_attempts": 1,
                     "head": proof["head"], "existing_ci_fingerprint_matched": True, "credential_binding": att["credential_binding"], "billing_disabled_attested": True,
                     "observed_requests": att["observed_all_api_requests"], "expires_utc": expires.isoformat()})
        for c in cases:
            for arm in ARMS:
                need(remaining() > 30 and attempts + 4 <= 32 and total + 32192 <= 257536
                     and output + 4096 <= 32768, "session_reserve")
                stem = c["id"] + "-" + arm
                env = {k: os.environ[k] for k in ("PATH", "HOME", "TMPDIR", "SystemRoot", "GITHUB_ACTIONS", "GITHUB_REF_NAME", "GITHUB_RUN_ATTEMPT") if k in os.environ}
                env.update(GEMINI_API_KEY=key, ENGINE076_OPERATION_ADMITTED="1",
                           REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS="30000", REASON_GOOGLE_SHARED_PACER_PATH=str(out / "pacer"),
                           REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH=str(out / (stem + ".http.jsonl")),
                           ENGINE074_REFERENCE_STAGE_JOURNAL=str(out / (stem + ".stages.jsonl")),
                           ENGINE074_REFERENCE_INITIAL_HASHES=json.dumps(pins[(c["id"], arm)]))
                data = {k: v for k, v in c.items() if k in old.INPUT_FIELDS}
                old.write_new(out / (stem + ".dispatch.json"), {"id": c["id"], "arm": arm, "max_attempts": 4})
                proc = subprocess.run([str(pair / arm), "live"], input=json.dumps(data), text=True,
                                      stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=env, timeout=min(2705, remaining()))
                result = json.loads(proc.stdout)
                old.write_new(out / (stem + ".json"), result)
                need(proc.returncode == 0 and result["failure"] is None and result["mode"] == "live", "client_failure")
                stages = result["stages"]
                need(2 <= len(stages) <= 4 and [s["request_sha256"] for s in stages[:2]] == pins[(c["id"], arm)], "stage_identity")
                old.verify_http(out / (stem + ".http.jsonl"), stages)
                need(sum(s["response"]["usage"]["total_tokens"] for s in stages) == result["total_tokens"]
                     and sum(s["response"]["usage"]["output_tokens"] for s in stages) == result["output_tokens"]
                     and result["total_tokens"] <= 32192 and result["output_tokens"] <= 4096, "usage_reconciliation")
                attempts += len(stages); total += result["total_tokens"]; output += result["output_tokens"]
                rows.append(dict(id=c["id"], arm=arm, calls=len(stages), total_tokens=result["total_tokens"],
                                 output_tokens=result["output_tokens"], elapsed_ms=result["elapsed_ms"], **old.score(c, result)))
                need(remaining() >= 0, "deadline")
    except Exception:
        failure = "incomplete_or_invalid_observation"
    complete = len(rows) == 8 and not failure
    passed = complete and all(r["structural_pass"] for r in rows if r["arm"] == "candidate")
    old.write_new(out / "summary.json", {"status": "REVIEW_REQUIRED" if passed else "HOLD",
        "completed": len(rows), "planned": 8, "failure": failure, "rows": rows,
        "metadata_attempts": metadata_attempts,
        "observed_usage": old.observed_usage(out), "completed_attempts": attempts,
        "completed_total_tokens": total, "completed_output_tokens": output,
        "note": "Semantic and cost review required; no release authority."})
    return 0 if passed else 1


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["build", "preflight", "live"])
    parser.add_argument("--pair", type=Path, required=True)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--preflight", type=Path)
    args = parser.parse_args()
    try:
        if args.mode == "build":
            build(args.pair.resolve())
        elif args.mode == "preflight":
            preflight(args.pair.resolve(), args.out.resolve())
        else:
            return live(args.pair.resolve(), args.out.resolve(), json.loads(args.preflight.read_text()))
        return 0
    except Exception:
        print("HOLD: #658 admission/preflight failed; no automatic retry", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
