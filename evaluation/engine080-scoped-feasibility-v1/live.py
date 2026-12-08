"""One-shot CI feasibility probe; existing #660 free-tier operating procedure."""
import argparse
import hashlib
import hmac
import os
from pathlib import Path
import re
import subprocess
import time
import urllib.request

from run import (HERE, MODEL, MAX_SLOTS, MAX_TOTAL, OUTPUT_CAP, require,
                 sha, strict_json, encode, prepare, invoke)

ROOT = HERE.parents[1]
REPO = "git-ksk/reasoning-harness"
BRANCH = "feat/engine-080-semantic-maturity"
WORKFLOW = ".github/workflows/google-quota-single-probe.yml"
TARGET = "scoped-feasibility-080"
RUNTIME = "e8a7461460c39f1cf86ea17a8690bb0ce88739af"
REVISION = "3.5-flash-lite-07-2026"
SESSION_SECONDS = 420
PIN_SHA = "573d8d9b958850403a6bd95d69ac8a9d0d159540431c46873f3affbfc4343ea4"


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


V2_TARGET = "scoped-feasibility-080-v2"
V2_RUNTIME = "ed44bc4b622c1c2ad01f29bc2ad1ab887b25bdf3"
V2_PIN_SHA = "9c4f07dfee74c1fc6b23dcf4f98ac4a9d2e392140a3268fa8a9b717cd8579456"
FIRST_RUN = 48078792748
FIRST_HEAD = "a6f28c20c826296055dd09abe0a069fbb30394a0"
FIRST_MANIFEST = "bf578de3f4804af1783b44ce0abf6b2eb1fd01d949c59a509c323cff6c88922d"


def identity(env, head, *, version=1):
    ref = "refs/heads/" + BRANCH
    expected = {"GITHUB_ACTIONS": "true", "GITHUB_REPOSITORY": REPO,
                "GITHUB_EVENT_NAME": "workflow_dispatch", "GITHUB_REF": ref,
                "GITHUB_RUN_ATTEMPT": "1", "GITHUB_SHA": head,
                "GITHUB_WORKFLOW_SHA": head, "GITHUB_WORKFLOW_REF": f"{REPO}/{WORKFLOW}@{ref}",
                "ENGINE080_TARGET": TARGET if version == 1 else V2_TARGET}
    require(re.fullmatch(r"[0-9a-f]{40}", head) is not None
            and all(env.get(k) == v for k, v in expected.items()), "ci_identity")
    run = env.get("GITHUB_RUN_ID", "")
    require(re.fullmatch(r"[1-9][0-9]*", run) is not None, "run_id")
    return int(run)


def history(current, head, data, *, version=1):
    rows = data["workflow_runs"]
    expected_count = 1 if version == 1 else 2
    require(data["total_count"] == len(rows) == expected_count, "prior_or_incomplete_dispatch")
    require(len({r["id"] for r in rows}) == expected_count, "duplicate_dispatch")
    for row in rows:
        require(row["run_attempt"] == 1 and row["head_branch"] == BRANCH
                and row["event"] == "workflow_dispatch"
                and row["path"].split("@", 1)[0] == WORKFLOW, "dispatch_identity")
    active = [r for r in rows if r["id"] == current]
    require(len(active) == 1 and active[0]["head_sha"] == head
            and active[0]["status"] == "in_progress", "dispatch_identity")
    if version == 2:
        prior = [r for r in rows if r["id"] != current]
        require(len(prior) == 1 and prior[0]["id"] == FIRST_RUN
                and prior[0]["head_sha"] == FIRST_HEAD
                and prior[0]["status"] == "completed"
                and prior[0]["conclusion"] == "failure", "prior_observation_identity")
        verify_first_observation()


def verify_first_observation():
    archive = HERE / f"live-observation-{FIRST_RUN}"
    raw = (archive / "manifest.json").read_bytes()
    require(sha(raw) == FIRST_MANIFEST, "prior_manifest_drift")
    manifest = strict_json(raw)
    require(manifest["run_id"] == FIRST_RUN and manifest["head"] == FIRST_HEAD
            and manifest["generation_attempts"] == 1
            and manifest["metadata_attempts"] == 1
            and manifest["known_total_tokens"] == 850
            and manifest["undispatched_slots"] == 5, "prior_scope")
    for name, digest in manifest["files"].items():
        require(sha((archive / name).read_bytes()) == digest, "prior_artifact_drift")
    result = strict_json((archive / "summary.json").read_bytes())
    require(result["reason"] == "incomplete_response" and result["pending_slot"] == "F01-binding"
            and result["attempted_generation_slots"] == 1, "prior_result")


def key_bound(key, fingerprint):
    return bool(key and re.fullmatch(r"[0-9a-f]{64}", fingerprint)
                and hmac.compare_digest(hashlib.sha256(key.encode()).hexdigest(), fingerprint))


def verify_http(path, seen):
    raw = path.read_bytes()
    require(raw.endswith(b"\n"), "torn_http")
    rows = [strict_json(s) for s in raw.splitlines()]
    require([r["event"] for r in rows] == ["attempt_start", "http_headers", "http_response"]
            and isinstance(rows[0]["call_id"], str) and bool(rows[0]["call_id"])
            and len({r["call_id"] for r in rows}) == 1
            and rows[0]["call_id"] not in seen
            and all(type(r["attempt"]) is int and r["attempt"] == 1 and r["model"] == MODEL for r in rows)
            and all(r["status_code"] == 200 and not r.get("error_class") for r in rows[1:]), "http_evidence")
    seen.add(rows[0]["call_id"])


def usage(result, *, output_cap=OUTPUT_CAP):
    require("failure" not in result, "adapter_failure")
    r = result["response"]
    u = r["usage"]
    require(r["model"] == MODEL and type(r["provider_attempts"]) is int and r["provider_attempts"] == 1, "response_identity")
    require(all(type(u.get(k)) is int and u[k] >= 0
                for k in ("input_tokens", "output_tokens", "total_tokens")), "unknown_usage")
    require(u["input_tokens"] + u["output_tokens"] <= u["total_tokens"]
            and u["output_tokens"] <= output_cap, "usage_bounds")
    return r


def record(path, value):
    with path.open("x", encoding="utf-8") as handle:
        handle.write(encode(value) + "\n")
        handle.flush()
        os.fsync(handle.fileno())
    fd = os.open(path.parent, os.O_RDONLY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def metadata(key, out):
    record(out / "metadata-dispatch.json", {"model": MODEL, "attempt": 1})
    url = "https://generativelanguage.googleapis.com/v1beta/models/" + MODEL
    request = urllib.request.Request(url, headers={"x-goog-api-key": key})
    with urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect()).open(
            request, timeout=20) as response:
        raw = response.read(1000001)
        require(response.status == 200 and response.geturl() == url and len(raw) <= 1000000, "metadata_transport")
    value = strict_json(raw)
    require(value["name"] == "models/" + MODEL and value["version"] == REVISION, "model_revision")
    record(out / "metadata.json", {"model": MODEL, "revision": REVISION})


def run(binary, out, offline, *, version=1):
    require(type(version) is int and version in (1, 2), "unknown_version")
    runtime, pin_sha, pins_file, output_cap, suffix = (
        (RUNTIME, PIN_SHA, "pins.json", OUTPUT_CAP, "") if version == 1 else
        (V2_RUNTIME, V2_PIN_SHA, "pins-v2.json", 768, "-v2"))
    head = git("rev-parse", "HEAD")
    current = identity(os.environ, head, version=version)
    require(not git("status", "--porcelain", "--untracked-files=no"), "dirty_checkout")
    require(not git("diff", runtime, head, "--", "crates/reasoning-harness-core/src",
                    "crates/reasoning-harness-providers/src", "Cargo.toml", "Cargo.lock"), "runtime_drift")
    require(sha((HERE / pins_file).read_bytes()) == pin_sha, "pin_digest")
    rows, plan = prepare(binary, version=version)
    require(plan == strict_json((HERE / pins_file).read_bytes()), "plan_drift")
    rehearsal = strict_json((offline / "result.json").read_bytes())
    header = strict_json((offline / "journal.jsonl").read_bytes().splitlines()[0])
    require(rehearsal["strict_gold_pass"] is True and rehearsal["attempts"] == rehearsal["completed"] == MAX_SLOTS
            and rehearsal["real_provider_calls"] == 0 and header["plan"] == plan
            and header["binary_sha256"] == sha(binary.read_bytes()), "offline_proof")
    key = os.environ.pop("GEMINI_API_KEY", "")
    fingerprint = os.environ.pop("ENGINE620_GEMINI_KEY_SHA256", "")
    require(key_bound(key, fingerprint), "credential_binding")
    endpoint = f"repos/{REPO}/actions/workflows/google-quota-single-probe.yml/runs?branch=feat%2Fengine-080-semantic-maturity&event=workflow_dispatch&per_page=100"
    data = strict_json(subprocess.check_output(["gh", "api", endpoint], timeout=30))
    history(current, head, data, version=version)
    out.mkdir(parents=True, exist_ok=False)
    record(out / "execution.json", {"head": head, "run_id": current, "model": MODEL, "pins_sha256": pin_sha, "wire_version": version, "output_cap": output_cap,
                                   "binary_sha256": sha(binary.read_bytes()), "credential_binding": True,
                                   "max_generation_attempts": MAX_SLOTS, "max_metadata_attempts": 1,
                                   "no_retry_or_fallback": True})
    deadline = time.monotonic() + SESSION_SECONDS
    attempted = metadata_attempts = total = output = 0
    replies, scores = [], []
    seen = set()
    pending = None
    reason = "incomplete"
    status = "HOLD"
    try:
        metadata_attempts = 1
        metadata(key, out)
        time.sleep(30)
        for index, row in enumerate(rows):
            stage, case = row["stage"], row["case"]
            slot = case["input"]["id"] + "-" + stage["stage"]
            reserve = stage["request_bytes"] + output_cap + 1024
            require(attempted < MAX_SLOTS and total + reserve <= MAX_TOTAL
                    and output + output_cap <= MAX_SLOTS * output_cap
                    and time.monotonic() + 70 <= deadline, "prospective_budget")
            pending = slot
            http = out / (slot + ".http.jsonl")
            record(out / (slot + ".dispatch.json"), {"request_sha256": stage["request_sha256"],
                                                    "request": stage["request"], "index": index})
            attempted += 1
            env = {k: os.environ[k] for k in ("PATH", "HOME", "TMPDIR", "SYSTEMROOT", "GITHUB_ACTIONS",
                    "GITHUB_REPOSITORY", "GITHUB_EVENT_NAME", "GITHUB_REF", "GITHUB_RUN_ATTEMPT",
                    "ENGINE080_TARGET") if k in os.environ}
            env.update(GEMINI_API_KEY=key, REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS="30000",
                       REASON_GOOGLE_SHARED_PACER_PATH=str(out / "pacer"),
                       REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH=str(http))
            started = time.monotonic()
            result = strict_json(subprocess.check_output([str(binary), "live" + suffix, str(index)],
                                input=stage["request_json"], text=True, env=env,
                                stderr=subprocess.DEVNULL, timeout=49))
            record(out / (slot + ".result.json"), result)
            response = usage(result, output_cap=output_cap)
            u = response["usage"]
            total += u["total_tokens"]
            output += u["output_tokens"]
            require(total <= MAX_TOTAL and output <= MAX_SLOTS * output_cap, "observed_budget")
            verify_http(http, seen)
            require(response["finish_reason"] == "completed", "incomplete_response")
            replies.append(response["text"])
            score = invoke(binary, "score" + suffix, dict(case, responses=replies))
            record(out / (slot + ".score.json"), {"score": score, "usage": u,
                                                 "elapsed_ms": int((time.monotonic()-started)*1000)})
            require(time.monotonic() <= deadline, "session_deadline")
            require(score["stages"][-1]["score"] != "invalid", "invalid_advice")
            if len(replies) == 2:
                scores.append(score)
                replies = []
            pending = None
        require(attempted == MAX_SLOTS and len(scores) == 3 and not replies, "incomplete_cohort")
        status = "COMPLETE_FEASIBILITY" if all(s["strict_gold_pass"] for s in scores) else "HOLD_GOLD_MISMATCH"
        reason = None
    except (ValueError, KeyError, TypeError, OSError, subprocess.SubprocessError) as exc:
        # Do not echo credentials, provider bodies or arbitrary exception strings.
        reason = str(exc) if type(exc) is ValueError and re.fullmatch(r"[a-z_]+", str(exc)) else type(exc).__name__
    summary = {"status": status, "reason": reason, "pending_slot": pending, "attempted_generation_slots": attempted,
               "metadata_attempts": metadata_attempts, "known_total_tokens": total, "known_output_tokens": output,
               "verified_http_completions": len(seen), "case_scores": scores,
               "undispatched_slots": MAX_SLOTS - attempted, "usage_may_be_incomplete": pending is not None, "no_retry_or_fallback": True,
               "not_release_acceptance": True}
    record(out / "summary.json", summary)
    print(encode(summary))
    return int(status != "COMPLETE_FEASIBILITY")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--binary", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--offline", type=Path, required=True)
    p.add_argument("--version", type=int, choices=(1, 2), default=1)
    args = p.parse_args()
    try:
        raise SystemExit(run(args.binary.resolve(), args.out.resolve(), args.offline.resolve(), version=args.version))
    except (ValueError, OSError, KeyError, TypeError, subprocess.SubprocessError):
        print("HOLD: scoped feasibility admission failed; no automatic retry")
        raise SystemExit(1)
