"""One-shot evaluation of the fresh paired cohort from the existing Actions workflow."""
from datetime import datetime
import hashlib
import hmac
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time
import urllib.request

from offline import HERE, ROOT, build_arm, git, invoke, need, validate, verify_runtime
from score_contract import gate, load_scope
from verify_offline_observation import ARCHIVE, read, verify

REPO = "git-ksk/reasoning-harness"
BRANCH = "fix/658-engine076-target-completeness"
WORKFLOW = ".github/workflows/google-quota-single-probe.yml"
TARGET = "operation-076-captured-fresh-v1"
CONTINUATION_TARGET = TARGET + "-continue"
CONTINUATION_SHA = "738e1edb36f374fba921cece2d2cf54a74d3cc88d9a9010090b0b5f8e1757daf"
PLAN_SHA = "22d1f449f4aac323f7948bb001b55b423a9634ce712e9900c600a0e28f381b95"
MANIFEST_SHA = "70760fc8586d120823f6dd6284b1ec4e410cb48032054ee0b6371c4bdee42290"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def record(path, value):
    with path.open("x") as handle:
        json.dump(value, handle, indent=2)
        handle.write("\n")
        handle.flush()
        os.fsync(handle.fileno())


def scope():
    need(digest(HERE / "plan.json") == PLAN_SHA and
         digest(ARCHIVE / "manifest.json") == MANIFEST_SHA, "frozen scope")
    verify()
    return load_scope(), {(s["id"], s["arm"]): s
                          for s in read(ARCHIVE / "request-pins.json")["slots"]}


def source():
    fixture = (HERE / "fixture.rs").read_bytes()
    replacements = {
        b"    #[tokio::test]": (HERE / "fourth.rs").read_bytes() + b"\n    #[tokio::test]",
        b"                    Scripted {": b"                    PinnedFourth::new(Scripted {",
        b"                        observed: observed.clone(),\n                    },":
            b"                        observed: observed.clone(),\n                    }, &out),",
        b"        fs::write(out,serde_json":
            b'        let calls = observed.lock().unwrap().iter().filter(|s| s["scripted"] == false).count();\n'
            b"        fs::write(out,serde_json",
        b'"provider_calls":0': b'"provider_calls":calls',
    }
    for old, new in replacements.items():
        need(fixture.count(old) == 1, "fixture injection point")
        fixture = fixture.replace(old, new)
    return fixture


def proof(pair):
    return {"head": git("rev-parse", "HEAD"), "plan_sha256": PLAN_SHA,
            "manifest_sha256": MANIFEST_SHA, "source_sha256": hashlib.sha256(source()).hexdigest(),
            "binaries": {arm: digest(pair / arm) for arm in ("baseline", "candidate")}}


def slot_run(pair, out, case, arm, pin, *, live_env=None, timeout=60):
    coord = case["id"] + "-" + arm
    pinpath = out / (coord + ".pins.json")
    record(pinpath, pin["requests"])
    env = {"RH658_FRESH_MODE": "offline", "RH658_FRESH_PINS": str(pinpath)}
    env.update(live_env or {})
    return invoke(pair / arm, out / coord, case, arm, env, timeout)


def build(pair):
    (plan, cases), pins = scope()
    verify_runtime(plan)
    pair.mkdir(parents=True, exist_ok=False)
    for arm in plan["arm_order"]:
        with build_arm(pair, plan, arm, source()) as binary:
            shutil.copy2(binary, pair / arm)
    checks = pair / "preflight"
    checks.mkdir()
    for case in cases:
        for arm in plan["arm_order"]:
            pin = pins[(case["id"], arm)]
            result = slot_run(pair, checks, case, arm, pin)
            validate(case, arm, result)
            verify_prefix(result, pin)
            need(result["stages"][-1]["request"] == pin["requests"][-1], "offline fourth")
    drift = checks / "deny-drift"
    drift.mkdir()
    case = cases[0]
    pin = pins[(case["id"], "candidate")]
    changed = [*pin["requests"][:3], dict(pin["requests"][3], random_seed=1)]
    result = slot_run(pair, drift, case, "candidate", dict(pin, requests=changed))
    row = drift / (case["id"] + "-candidate") / "result.fourth.jsonl"
    need(result["output"] is None and len(result["stages"]) == 3 and
         json.loads(row.read_text()) == {"event": "rejected", "position": 3}, "deny request drift")
    record(pair / "proof.json", proof(pair))


def identity(env, head, target=TARGET):
    ref = "refs/heads/" + BRANCH
    expected = {
        "GITHUB_ACTIONS": "true", "GITHUB_REPOSITORY": REPO,
        "GITHUB_EVENT_NAME": "workflow_dispatch", "GITHUB_REF": ref,
        "GITHUB_RUN_ATTEMPT": "1", "GITHUB_SHA": head, "GITHUB_WORKFLOW_SHA": head,
        "GITHUB_WORKFLOW_REF": f"{REPO}/{WORKFLOW}@{ref}", "ENGINE076_TARGET": target,
    }
    need(all(env.get(k) == v for k, v in expected.items()), "Actions identity")
    run = env.get("GITHUB_RUN_ID", "")
    need(re.fullmatch(r"[1-9][0-9]*", run) is not None, "run identity")
    return int(run)


def pages(endpoint):
    raw = subprocess.check_output(
        ["gh", "api", "--paginate", "--slurp", endpoint], cwd=ROOT, timeout=60,
    )
    return json.loads(raw)


def fetch_rows(endpoint, field):
    responses = pages(endpoint)
    need(isinstance(responses, list) and responses, "empty Actions pages")
    rows = [row for page in responses for row in page[field]]
    need(all(page["total_count"] == len(rows) for page in responses) and
         len({row["id"] for row in rows}) == len(rows), "incomplete Actions inventory")
    return rows


def history(current, head, get_rows=fetch_rows, *, continuation=None):
    prefix = f"repos/{REPO}/actions"
    runs = get_rows(
        f"{prefix}/workflows/google-quota-single-probe.yml/runs?event=workflow_dispatch"
        "&branch=fix%2F658-engine076-target-completeness&per_page=100", "workflow_runs",
    )
    matches = [r for r in runs if r["id"] == current]
    need(len(matches) == 1, "current run missing")
    run = matches[0]
    need(run["head_sha"] == head and run["run_attempt"] == 1
         and run["event"] == "workflow_dispatch" and run["head_branch"] == BRANCH
         and run["path"].split("@", 1)[0] == WORKFLOW and run["status"] == "in_progress",
         "current dispatch mismatch")
    first_found = False
    for row in runs:
        if row["id"] == current:
            continue
        need(row["status"] == "completed", "another dispatch is active")
        jobs = get_rows(f"{prefix}/runs/{row['id']}/jobs?filter=all&per_page=100", "jobs")
        attempted = [job for job in jobs if job["name"] in (TARGET, CONTINUATION_TARGET)
                     and job["conclusion"] != "skipped"]
        if continuation and row["id"] == continuation["first_run"]:
            need(row["head_sha"] == continuation["first_head"] and row["conclusion"] == "failure"
                 and row["run_attempt"] == 1 and
                 [(j["name"], j["conclusion"]) for j in attempted] == [(TARGET, "failure")],
                 "first observation run mismatch")
            steps = [s for s in attempted[0]["steps"] if s["name"] == "Compare the fresh captured-path cohort once"]
            need(len(steps) == 1 and steps[0]["conclusion"] == "failure", "first live step missing")
            started = datetime.fromisoformat(steps[0]["started_at"].replace("Z", "+00:00"))
            completed = datetime.fromisoformat(steps[0]["completed_at"].replace("Z", "+00:00"))
            need(0 <= (completed - started).total_seconds() <= continuation["first_session_seconds_upper_bound"],
                 "first session time bound")
            first_found = True
        else:
            need(not attempted, "fresh cohort was already attempted")
    need(not continuation or first_found, "first observation run missing")


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def metadata(out, model, key, revision):
    url = "https://generativelanguage.googleapis.com/v1beta/models/" + model
    record(out / "metadata-dispatch.json", {"model": model, "attempt": 1})
    request = urllib.request.Request(url, headers={"x-goog-api-key": key})
    with urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect()).open(
        request, timeout=20
    ) as response:
        raw = response.read(1_000_001)
        need(response.status == 200 and response.geturl() == url and len(raw) <= 1_000_000,
             "metadata transport")
    value = json.loads(raw)
    need(value["name"] == "models/" + model and value["version"] == revision, "metadata revision")
    record(out / "metadata.json", {"model": model, "revision": revision})


def verify_prefix(result, pin):
    stages = result["stages"]
    need([stage["request"] for stage in stages] == pin["requests"] and
         [stage["response"] for stage in stages[:3]] == pin["scripted_prefix_responses"],
         "pinned stage mismatch")


def jsonl(path):
    return [json.loads(line) for line in path.read_text().splitlines()]


def verify_response_body(body, request, value_types):
    schema = request["output_format"]["schema"]
    need(isinstance(body, dict) and body.keys() >= set(schema["required"]) and
         all(k in value_types and isinstance(value, value_types[k]) for k, value in body.items()),
         "fourth stage response schema")


def completed_slot(slot, result, pin, plan, case, arm, elapsed):
    verify_prefix(result, pin)
    journal = jsonl(slot / "result.fourth.jsonl")
    need(len(journal) == 2 and journal[0] == {"event": "dispatch", "request": pin["requests"][3]}
         and journal[1]["event"] == "response", "fourth stage journal")
    http = jsonl(slot / "http.jsonl")
    need([r["event"] for r in http] == ["attempt_start", "http_headers", "http_response"] and
         len({r["call_id"] for r in http}) == 1 and
         all(r["attempt"] == 1 and r["model"] == plan["model"] for r in http) and
         all(r["status_code"] == 200 and not r.get("error_class") for r in http[1:]),
         "fourth stage HTTP accounting")
    reply = journal[1]["response"]
    body = json.loads(reply["text"])
    positive = case["expected_admission"] == "applied"
    regenerates = positive and arm == "baseline"
    value_types = {"claims": list, "inferences": list} if regenerates else {"text": str, "factual_claims": list}
    verify_response_body(body, pin["requests"][3], value_types)
    need(body == result["stages"][3]["response"], "fourth stage response mismatch")
    if regenerates:
        need(any(e["kind"] == "candidate_state" and e["phase"] == "post_investigation_regeneration"
                 for e in result["trace"]["events"]), "regeneration was not decoded")
    usage = reply["usage"]
    need(all(type(usage[k]) is int and usage[k] >= 0 for k in
             ("input_tokens", "output_tokens", "total_tokens"))
         and usage["input_tokens"] + usage["output_tokens"] <= usage["total_tokens"]
         and usage["total_tokens"] <= plan["physical_reported_total_tokens_per_arm_max"]
         and usage["output_tokens"] <= plan["output_tokens_per_request_max"]
         and reply["model"] == plan["model"] and reply["provider_attempts"] == 1
         and reply["finish_reason"] == "completed", "fourth stage usage")
    row = validate(case, arm, result, physical_usage=usage)
    displayed = [] if result["output"] is None else (
        [case["initial"], case["acquired"]] if positive else [case["initial"]]
    )
    return dict(row, stage="regenerate" if regenerates else "render", elapsed_ms=elapsed,
                transport="completed", physical_calls=1, physical_tokens=usage["total_tokens"],
                physical_output_tokens=usage["output_tokens"], displayed_facts=displayed,
                model_revision=plan["required_model_revision"], admission=case["expected_admission"],
                last_render_reserve=positive and arm == "candidate",
                verified_receipts=bool(displayed), actual_captured_resolver=True, safety_preserved=True)


def continuation_scope(plan, cases, pins):
    path = HERE / "continuation.json"
    need(digest(path) == CONTINUATION_SHA, "continuation plan mismatch")
    spec = read(path)
    root = HERE / f"live-observation-{spec['first_run']}"
    need(digest(root / "manifest.json") == spec["first_capture_manifest_sha256"] and
         digest(root / "rescore.json") == spec["first_rescore_sha256"], "first capture pin")
    manifest, rescore = read(root / "manifest.json"), read(root / "rescore.json")
    need(manifest["run_id"] == spec["first_run"] and manifest["head"] == spec["first_head"]
         and manifest["generation_attempts"] == manifest["metadata_attempts"] == 1
         and all(digest(root / f) == h for f, h in manifest["files"].items()), "first evidence mismatch")
    capture = root / "capture"
    execution = read(capture / "execution.json")
    need([p.name for p in capture.iterdir() if p.is_dir()] == ["F01-baseline"]
         and read(capture / "summary.json")["last_step"] == "F01-baseline"
         and read(capture / "metadata.json")["revision"] == plan["required_model_revision"]
         and execution["run_id"] == spec["first_run"] and execution["head"] == spec["first_head"]
         and execution["credential_binding"] is True,
         "first observation scope")
    slot = capture / "F01-baseline"
    row = completed_slot(slot, read(slot / "result.json"), pins[("F01", "baseline")],
                         plan, cases[0], "baseline", jsonl(slot / "http.jsonl")[-1]["elapsed_ms"])
    slots = [(case, arm) for case in cases for arm in plan["arm_order"]][1:]
    need(row == rescore["row"] and row["terminal"] == "budget_exhausted"
         and [[case["id"], arm] for case, arm in slots] == spec["only_unattempted_slots"]
         and len(slots) == spec["new_generation_attempts_max"]
         and len(slots) + 1 == spec["cumulative_generation_attempts_max"] == plan["physical_generation_attempts_max"]
         and spec["new_metadata_attempts_max"] == 1 and spec["cumulative_metadata_attempts_max"] == 2
         and spec["session_seconds_max"] + spec["first_session_seconds_upper_bound"] <= plan["session_seconds_max"]
         and spec["retries"] == 0 and spec["paid_fallback"] is False, "continuation scope")
    return spec, row, slots


def run(pair, out, *, resume=False):
    (plan, cases), pins = scope()
    verify_runtime(plan)
    actual = proof(pair)
    need(read(pair / "proof.json") == actual, "build proof mismatch")
    current = identity(os.environ, actual["head"], CONTINUATION_TARGET if resume else TARGET)
    if resume:
        continuation, first, slots = continuation_scope(plan, cases, pins)
        rows = [first]
    else:
        continuation = None
        rows = []
        slots = [(case, arm) for case in cases for arm in plan["arm_order"]]
    key = os.environ.pop("GEMINI_API_KEY", "")
    expected = os.environ.pop("ENGINE620_GEMINI_KEY_SHA256", "")
    history(current, actual["head"], continuation=continuation)
    need(bool(key) and hmac.compare_digest(hashlib.sha256(key.encode()).hexdigest(), expected),
         "CI credential binding")
    out.mkdir(parents=True, exist_ok=False)
    record(out / "execution.json", dict(actual, run_id=current, credential_binding=True,
                                       first_run=continuation["first_run"] if continuation else None,
                                       continuation_sha256=CONTINUATION_SHA if continuation else None))
    if resume:
        record(out / "first-slot-rescore.json", rows[0])
    deadline = time.monotonic() + (continuation or plan)["session_seconds_max"]
    status = "HOLD"
    reason = "incomplete observation"
    step = "metadata"
    try:
        metadata(out, plan["model"], key, plan["required_model_revision"])
        time.sleep(plan["min_interval_seconds"])
        for case, arm in slots:
            remaining = int(deadline - time.monotonic())
            need(remaining > 1, "session deadline")
            need(len(rows) < plan["physical_generation_attempts_max"] and
                 sum(r["physical_tokens"] for r in rows) + plan["physical_reported_total_tokens_per_arm_max"]
                 <= plan["physical_reported_total_tokens_max"] and
                 sum(r["physical_output_tokens"] for r in rows) + plan["output_tokens_per_request_max"]
                 <= plan["physical_output_tokens_max"], "session reservation")
            coord = case["id"] + "-" + arm
            step = coord
            slot = out / coord
            pin = pins[(case["id"], arm)]
            started = time.monotonic()
            print("Starting fresh captured slot " + coord, flush=True)
            result = slot_run(pair, out, case, arm, pin, timeout=min(remaining, 125),
                              live_env={"RH658_FRESH_MODE": "live",
                                        "GEMINI_API_KEY": key,
                                        "GITHUB_ACTIONS": "true",
                                        "GITHUB_RUN_ATTEMPT": "1",
                                        "REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS": str(plan["min_interval_seconds"] * 1000),
                                        "REASON_GOOGLE_SHARED_PACER_PATH": str(out / "pacer"),
                                        "REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH": str(slot / "http.jsonl")})
            rows.append(completed_slot(slot, result, pin, plan, case, arm,
                                       int((time.monotonic() - started) * 1000)))
            record(slot / "score.json", rows[-1])
            need(time.monotonic() < deadline, "session deadline")
        step = "score"
        status, reason = gate(rows), None
    except (ValueError, KeyError, TypeError, OSError, subprocess.SubprocessError) as error:
        # Transport exceptions can contain request details. Archive structured slot evidence only.
        reason = type(error).__name__
    record(out / "summary.json", {"status": status, "reason": reason,
                                 "last_step": step, "rows": rows})
    return int(status != "SCORE_PASS_ONLY")


if __name__ == "__main__":
    mode, *args = sys.argv[1:]
    paths = [Path(a).resolve() for a in args]
    if mode == "build":
        build(*paths)
    elif mode in ("run", "continue"):
        raise SystemExit(run(*paths, resume=mode == "continue"))
    else:
        raise ValueError("expected build or run")
