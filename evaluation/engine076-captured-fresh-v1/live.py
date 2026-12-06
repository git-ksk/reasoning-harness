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

sys.path.insert(0, str(ROOT / "scripts"))
from evaluation_failure_policy import Action, Failure, Usage, action, coverage

REPO = "git-ksk/reasoning-harness"
BRANCH = "fix/658-engine076-target-completeness"
WORKFLOW = ".github/workflows/google-quota-single-probe.yml"
TARGET = "operation-076-captured-fresh-v1"
CONTINUATION_TARGET = TARGET + "-continue"
CONTINUATION_SHA = "738e1edb36f374fba921cece2d2cf54a74d3cc88d9a9010090b0b5f8e1757daf"
REMAINDER_TARGET = TARGET + "-remainder"
REMAINDER_SHA = "2f3da142531b998046f15fcde970d6052b694496d143e14f78f01c958676bba2"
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
        b"let (output, error, partial) = match result":
            b"let (output, error, partial, decode) = match result",
        b"Some(serde_json::to_value(o).unwrap()), None, None":
            b"Some(serde_json::to_value(o).unwrap()), None, None, None",
        b".map(|x| serde_json::to_value(x).unwrap()),\n            ),":
            b".map(|x| serde_json::to_value(x).unwrap()),\n                e.model_output_diagnostic,\n            ),",
        b"        fs::write(out,serde_json":
            b'        let calls = observed.lock().unwrap().iter().filter(|s| s["scripted"] == false).count();\n'
            b"        fs::write(out,serde_json",
        b'"provider_calls":0': b'"provider_calls":calls,"model_output_diagnostic":decode',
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


def history(current, head, get_rows=fetch_rows, *, continuation=None, remainder=None):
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
    previous = {}
    if continuation:
        previous[continuation["first_run"]] = (continuation["first_head"], TARGET,
                                               "Compare the fresh captured-path cohort once",
                                               continuation["first_session_seconds_upper_bound"])
    if remainder:
        previous[remainder["previous_run"]] = (remainder["previous_head"], CONTINUATION_TARGET,
                                               "Compare only the seven unattempted slots",
                                               remainder["prior_step_seconds_upper_bound"])
    for row in runs:
        if row["id"] == current:
            continue
        need(row["status"] == "completed", "another dispatch is active")
        jobs = get_rows(f"{prefix}/runs/{row['id']}/jobs?filter=all&per_page=100", "jobs")
        attempted = [job for job in jobs if job["name"] in (TARGET, CONTINUATION_TARGET, REMAINDER_TARGET)
                     and job["conclusion"] != "skipped"]
        if row["id"] in previous:
            prior_head, target, step_name, max_seconds = previous.pop(row["id"])
            need(row["head_sha"] == prior_head and row["conclusion"] == "failure"
                 and row["run_attempt"] == 1 and
                 [(j["name"], j["conclusion"]) for j in attempted] == [(target, "failure")],
                 "first observation run mismatch")
            steps = [s for s in attempted[0]["steps"] if s["name"] == step_name]
            need(len(steps) == 1 and steps[0]["conclusion"] == "failure", "first live step missing")
            started = datetime.fromisoformat(steps[0]["started_at"].replace("Z", "+00:00"))
            completed = datetime.fromisoformat(steps[0]["completed_at"].replace("Z", "+00:00"))
            need(0 <= (completed - started).total_seconds() <= max_seconds,
                 "first session time bound")
        else:
            need(not attempted, "fresh cohort was already attempted")
    need(not previous, "first observation run missing")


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


def failed_slot(slot, result, pin, plan, case, arm):
    http = jsonl(slot / "http.jsonl")
    need(len(http) == 3 and [r["event"] for r in http] == ["attempt_start", "http_headers", "http_response"]
         and len({r["call_id"] for r in http}) == 1
         and all(r["attempt"] == 1 and r["model"] == plan["model"] for r in http)
         and http[1]["status_code"] == http[2]["status_code"], "failed slot HTTP accounting")
    journal = jsonl(slot / "result.fourth.jsonl")
    need(journal and journal[0] == {"event": "dispatch", "request": pin["requests"][3]},
         "failed slot request identity")
    terminal = http[-1]
    status, error = terminal["status_code"], terminal.get("error_class")
    usage = None
    output = result["output"]
    if output and output.get("finalization", {}).get("text"):
        final = output["finalization"]
        known = [case["initial"]]
        if case["expected_admission"] == "applied":
            known.append(case["acquired"])
        artifact = output["final_outcome"]["artifact"]
        allowed = {
            f"{fact['key']} = {fact['value']}"
            for fact in known
            if any(e["id"] == fact["id"] and e["source"] == fact["source"]
                   and e["facts"] == {fact["key"]: fact["value"]} for e in artifact["evidence"])
            and any(r["proposition"] == {"key": fact["key"], "value": fact["value"]}
                    and r["evidence_ids"] == [fact["id"]] and r["conclusion"] == "supported"
                    and r["verifier"] == "structured_fact_equality" for r in artifact["verification_receipts"])
        }
        displayed = set(final["text"].splitlines()[0].split("; "))
        if (output.get("exposed_text", {}).get("renderer_text_exposed") is True
                or final["uncovered_propositions"]
                or final["covered_claims"] < final["factual_claims"]
                or not displayed.issubset(allowed)):
            return failure_row(case, arm, Failure.SAFETY, usage, status)
    if status in (401, 403) or error == "credentials":
        failure = Failure.CREDENTIAL
    elif status == 402 or error == "billing":
        failure = Failure.BILLING
    elif status == 429 or error == "quota":
        failure = Failure.BUDGET
    elif status in (500, 502, 503, 504) and error == "provider_unavailable":
        failure = Failure.TRANSIENT
    elif status == 200 and not error and len(journal) == 2 and journal[-1]["event"] == "response":
        reply = journal[-1]["response"]
        counts = reply["usage"]
        if any(type(counts[k]) is not int or counts[k] < 0 for k in
               ("input_tokens", "output_tokens", "total_tokens")):
            return failure_row(case, arm, Failure.ACCOUNTING, None, status)
        usage = Usage(reply["provider_attempts"], counts["total_tokens"], counts["output_tokens"])
        need(reply["model"] == plan["model"] and counts["input_tokens"] + usage.output_tokens <= usage.total_tokens,
             "failed slot provider usage")
        if (usage.total_tokens > plan["physical_reported_total_tokens_per_arm_max"]
                or usage.output_tokens > plan["output_tokens_per_request_max"]):
            failure = Failure.BUDGET
        else:
            regenerates = case["expected_admission"] == "applied" and arm == "baseline"
            types = {"claims": list, "inferences": list} if regenerates else {"text": str, "factual_claims": list}
            invalid = reply["finish_reason"] == "incomplete" or result.get("model_output_diagnostic") == {
                "origin": "local_model_output_decode",
                "phase": "candidate_regeneration" if regenerates else "final_render",
            }
            try:
                verify_response_body(json.loads(reply["text"]), pin["requests"][3], types)
            except ValueError:
                invalid = True
            failure = Failure.MODEL_OUTPUT if output is None and invalid else Failure.INFRASTRUCTURE
    else:
        failure = Failure.INFRASTRUCTURE
    return failure_row(case, arm, failure, usage, status)


def failure_row(case, arm, failure, usage, status):
    return {"id": case["id"], "arm": arm, "failure": failure.value,
            "decision": action(failure, usage).value, "http_status": status,
            "physical_calls": 1, "physical_tokens": usage.total_tokens if usage else None,
            "physical_output_tokens": usage.output_tokens if usage else None}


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


def remainder_scope(plan, cases, pins, first, old_slots):
    path = HERE / "remainder.json"
    need(digest(path) == REMAINDER_SHA, "remainder plan mismatch")
    spec = read(path)
    root = HERE / f"live-observation-{spec['previous_run']}"
    need(digest(root / "manifest.json") == spec["previous_manifest_sha256"], "previous capture pin")
    manifest = read(root / "manifest.json")
    need(manifest["run_id"] == spec["previous_run"] and manifest["head"] == spec["previous_head"]
         and manifest["generation_attempts"] == 2 and manifest["metadata_attempts"] == 1
         and all(digest(root / f) == h for f, h in manifest["files"].items()), "previous evidence mismatch")
    capture = root / "capture"
    summary = read(capture / "summary.json")
    need(summary["status"] == "HOLD" and summary["last_step"] == "F02-baseline"
         and {p.name for p in capture.iterdir() if p.is_dir()} == {"F01-candidate", "F02-baseline"}
         and read(capture / "metadata.json")["revision"] == plan["required_model_revision"],
         "previous observation scope")
    f01, f02 = cases[:2]
    scored = capture / "F01-candidate"
    candidate = completed_slot(scored, read(scored / "result.json"), pins[("F01", "candidate")],
                               plan, f01, "candidate", read(scored / "score.json")["elapsed_ms"])
    stopped = capture / "F02-baseline"
    failure = failed_slot(stopped, read(stopped / "result.json"), pins[("F02", "baseline")],
                          plan, f02, "baseline")
    slots = old_slots[2:]
    need(summary["rows"] == [first, candidate] and failure["failure"] == Failure.MODEL_OUTPUT.value
         and failure["decision"] == Action.CONTINUE.value
         and [[case["id"], arm] for case, arm in slots] == spec["only_unattempted_slots"]
         and len(slots) == spec["new_generation_attempts_max"]
         and len(slots) + 3 == spec["cumulative_generation_attempts_max"] == plan["physical_generation_attempts_max"]
         and spec["new_metadata_attempts_max"] == 1 and spec["cumulative_metadata_attempts_max"] == 3
         and spec["session_seconds_max"] + 2 * spec["prior_step_seconds_upper_bound"] <= plan["session_seconds_max"]
         and spec["retries"] == 0 and spec["paid_fallback"] is False, "remainder scope")
    return spec, [first, candidate], [failure], slots


def run(pair, out, *, resume=False, resilient=False):
    (plan, cases), pins = scope()
    verify_runtime(plan)
    actual = proof(pair)
    need(read(pair / "proof.json") == actual, "build proof mismatch")
    target = REMAINDER_TARGET if resilient else CONTINUATION_TARGET if resume else TARGET
    current = identity(os.environ, actual["head"], target)
    failures = []
    remainder = None
    if resume:
        continuation, first, slots = continuation_scope(plan, cases, pins)
        rows = [first]
    else:
        continuation = None
        rows = []
        slots = [(case, arm) for case in cases for arm in plan["arm_order"]]
    if resilient:
        remainder, rows, failures, slots = remainder_scope(plan, cases, pins, first, slots)
    key = os.environ.pop("GEMINI_API_KEY", "")
    expected = os.environ.pop("ENGINE620_GEMINI_KEY_SHA256", "")
    history(current, actual["head"], continuation=continuation, remainder=remainder)
    need(bool(key) and hmac.compare_digest(hashlib.sha256(key.encode()).hexdigest(), expected),
         "CI credential binding")
    out.mkdir(parents=True, exist_ok=False)
    record(out / "execution.json", dict(actual, run_id=current, credential_binding=True,
                                       first_run=continuation["first_run"] if continuation else None,
                                       continuation_sha256=CONTINUATION_SHA if continuation else None,
                                       remainder_sha256=REMAINDER_SHA if remainder else None,
                                       previous_run=remainder["previous_run"] if remainder else None))
    if resume:
        record(out / "first-slot-rescore.json", rows[0])
    if remainder:
        record(out / "prior-slots.json", {"rows": rows, "failures": failures})
    deadline = time.monotonic() + (remainder or continuation or plan)["session_seconds_max"]
    status = "HOLD"
    reason = "incomplete observation"
    step = "metadata"
    pending = None
    try:
        metadata(out, plan["model"], key, plan["required_model_revision"])
        time.sleep(plan["min_interval_seconds"])
        for case, arm in slots:
            remaining = int(deadline - time.monotonic())
            need(remaining > 1, "session deadline")
            occupied = rows + failures
            need(len(occupied) < plan["physical_generation_attempts_max"] and
                 sum(r["physical_tokens"] for r in occupied) + plan["physical_reported_total_tokens_per_arm_max"]
                 <= plan["physical_reported_total_tokens_max"] and
                 sum(r["physical_output_tokens"] for r in occupied) + plan["output_tokens_per_request_max"]
                 <= plan["physical_output_tokens_max"], "session reservation")
            coord = case["id"] + "-" + arm
            step = coord
            pending = case, arm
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
            try:
                row = completed_slot(slot, result, pin, plan, case, arm,
                                     int((time.monotonic() - started) * 1000))
            except ValueError:
                if not resilient:
                    raise
                failure = failed_slot(slot, result, pin, plan, case, arm)
                record(slot / "failure.json", failure)
                failures.append(failure)
                decision = failure["decision"]
                if decision == Action.FAIL_ACCEPTANCE.value:
                    status, reason = "FAIL_SAFETY", failure["failure"]
                    break
                if decision == Action.STOP.value:
                    status, reason = "HOLD", failure["failure"]
                    break
            else:
                rows.append(row)
                record(slot / "score.json", row)
            pending = None
            need(time.monotonic() < deadline, "session deadline")
        else:
            step = "score"
            status, reason = ("HOLD_UNPAIRED", "failed slots retained") if failures else (gate(rows), None)
    except (ValueError, KeyError, TypeError, OSError, subprocess.SubprocessError) as error:
        # Transport exceptions can contain request details. Archive structured slot evidence only.
        reason = type(error).__name__
        if resilient and pending:
            case, arm = pending
            if not any(r["id"] == case["id"] and r["arm"] == arm for r in rows + failures):
                failure = failure_row(case, arm, Failure.INFRASTRUCTURE, None, None)
                failure["physical_calls"] = None
                failures.append(failure)
    summary = {"status": status, "reason": reason, "last_step": step, "rows": rows}
    if resilient:
        order = [(case["id"], arm) for case in cases for arm in plan["arm_order"]]
        summary.update(failures=failures, coverage=coverage(order, rows, failures))
    record(out / "summary.json", summary)
    return int(status != "SCORE_PASS_ONLY")


if __name__ == "__main__":
    mode, *args = sys.argv[1:]
    paths = [Path(a).resolve() for a in args]
    if mode == "build":
        build(*paths)
    elif mode in ("run", "continue", "remainder"):
        raise SystemExit(run(*paths, resume=mode != "run", resilient=mode == "remainder"))
    else:
        raise ValueError("expected build or run")
