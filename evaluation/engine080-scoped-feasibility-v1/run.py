"""Bounded offline rehearsal. No live mode, credential reads or external URLs."""
import argparse
import copy
import hashlib
import http.server
import json
import os
from pathlib import Path
import subprocess
import threading
import time

HERE = Path(__file__).resolve().parent
MODEL = "gemini-3.5-flash-lite"
OUTPUT_CAP = 192
MAX_SLOTS = 6
MAX_TOTAL = 120000
SESSION_SECONDS = 120
CALL_SECONDS = 17


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def strict_json(raw):
    def unique(pairs):
        result = {}
        for k, v in pairs:
            require(k not in result, "duplicate_key")
            result[k] = v
        return result
    return json.loads(raw, object_pairs_hook=unique,
                      parse_constant=lambda _: require(False, "nonfinite"))


def encode(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"), allow_nan=False)


def invoke(binary, mode, data, *args, timeout=CALL_SECONDS):
    env = {k: os.environ[k] for k in ("PATH", "HOME", "TMPDIR", "SYSTEMROOT")
           if k in os.environ}
    env["NO_PROXY"] = "127.0.0.1,localhost"
    return strict_json(subprocess.check_output([str(binary), mode, *args],
                       input=encode(data), text=True, env=env, timeout=timeout))


def part_membership_gold(original):
    """Lossless inversion of the fixed original gold, not a model repair."""
    w = original["w"]
    links = []
    for i, role in enumerate(w["p"]):
        claim_ids = [j for j,a in enumerate(w["a"]) if i in a["a"]]
        condition_ids = [j for j,a in enumerate(w["a"]) if i in a["g"]]
        if i in original["l"]:
            require(role == "g" and not claim_ids and condition_ids == list(range(len(w["a"]))), "gold_global")
            link = {"role": "global", "claims": []}
        elif role == "g":
            require(not claim_ids and condition_ids, "gold_local")
            link = {"role": "local", "claims": condition_ids}
        elif role == "a":
            require(claim_ids and not condition_ids, "gold_claim")
            link = {"role": "claim", "claims": claim_ids}
        else:
            require(not claim_ids and not condition_ids and role in ("c","u"), "gold_unknown")
            link = {"role": "contrast" if role == "c" else "unknown", "claims": []}
        links.append(link)
    return {**w, "p": links, "a": [a["f"] for a in w["a"]], "g": original["g"]}


def prepare(binary, *, version=1):
    require(version in (1, 2, 3), "unsupported_version")
    output_cap = OUTPUT_CAP if version == 1 else 768
    suffix = "" if version == 1 else f"-v{version}"
    cases_raw = (HERE / "cases.json").read_bytes()
    cases = strict_json(cases_raw)
    require([c["input"]["id"] for c in cases] == ["F01", "F02", "F03"], "case_identity")
    rows = []
    for c in cases:
        plan = invoke(binary, "plan" + suffix, c["input"])
        require(plan["case_id"] == c["input"]["id"], "plan_identity")
        require([s["stage"] for s in plan["stages"]] == ["binding", "qualification"], "stage_order")
        for stage in plan["stages"]:
            raw = stage["request_json"].encode()
            req = stage["request"]
            require(strict_json(raw) == req and len(raw) == stage["request_bytes"]
                    and sha(raw) == stage["request_sha256"] and len(raw) <= 16000
                    and req["max_tokens"] == output_cap
                    and req["output_format"]["type"] == "json_schema"
                    and req["output_format"]["name"] == f"reason-scoped-grouped-compact-advice-v{version}",
                    "request_pin")
            gold = copy.deepcopy(c["gold"])
            gold["w"]["h"] = plan["input_sha256"]
            gold["w"]["s"] = stage["code"]
            if version == 2:
                gold = {**gold["w"], "g": gold["g"], "l": gold["l"]}
            elif version == 3:
                gold = part_membership_gold(gold)
            rows.append({"case": c, "stage": stage, "scripted_reply": encode(gold)})
    require(len(rows) == MAX_SLOTS, "slot_count")
    return rows, {"case_sha256": sha(cases_raw), "model": MODEL, "output_cap": output_cap,
                  "slots": [{"case_id": r["case"]["input"]["id"], "stage": r["stage"]["stage"],
                             "request_sha256": r["stage"]["request_sha256"],
                             "request_bytes": r["stage"]["request_bytes"],
                             "scripted_reply_sha256": sha(r["scripted_reply"].encode())}
                            for r in rows]}


def expected_wire(request):
    return {"model": MODEL, "input": request["task"],
            "system_instruction": request["system"],
            "response_format": {"type": "text", "mime_type": "application/json",
                                "schema": request["output_format"]["schema"]},
            "generation_config": {"max_output_tokens": request["max_tokens"],
                                  "seed": request["random_seed"], "temperature": 1.0},
            "store": False}


def exchange(binary, row, *, fault=None):
    """Run the actual adapter against an exclusive loopback server."""
    request = row["stage"]["request"]
    observations = []
    reply = row["scripted_reply"]

    class Handler(http.server.BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_POST(self):
            try:
                length = int(self.headers["Content-Length"])
                require(0 < length <= 16000, "body_bound")
                raw = self.rfile.read(length)
                body = strict_json(raw)
                observations.append({"path": self.path, "body": body, "sha256": sha(raw), "bytes": len(raw)})
                require(len(observations) == 1 and self.path == "/v1beta/interactions"
                        and self.headers.get("x-goog-api-key") == "offline-fixture-only"
                        and body == expected_wire(request), "wire_identity")
                status = 429 if fault == "quota" else 200
                data = {"error": {"message": "fixture quota"}} if status != 200 else {
                    "model": MODEL, "status": "incomplete" if fault == "truncated" else "completed",
                    "steps": [{"type": "model_output", "content": [
                        {"type": "text", "text": "{" if fault == "invalid_json" else reply}]}],
                    "usage": {"total_input_tokens": 100,
                              "total_output_tokens": 20 if fault != "over_output" else request["max_tokens"] + 1,
                              "total_tokens": 120 if fault != "over_output" else request["max_tokens"] + 101}}
                if fault == "unknown_usage":
                    data.pop("usage")
            except Exception:
                status, data = 400, {"error": {"message": "fixture wire mismatch"}}
            out = encode(data).encode()
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(out)))
            self.end_headers()
            self.wfile.write(out)

    with http.server.HTTPServer(("127.0.0.1", 0), Handler) as server:
        thread = threading.Thread(target=server.serve_forever, kwargs={"poll_interval": 0.02}, daemon=True)
        thread.start()
        try:
            version = request["output_format"]["name"].rsplit("-", 1)[-1]
            mode = "loopback" if version == "v1" else f"loopback-{version}"
            result = invoke(binary, mode, request, str(server.server_port))
        finally:
            server.shutdown()
            thread.join(timeout=1)
    require(len(observations) == 1 and observations[0]["body"] == expected_wire(request), "wire_observation")
    return result, observations[0]


def validate_response(result, limit):
    require(result["real_provider_calls"] == 0 and "failure" not in result, "adapter_failure")
    response = result["response"]
    require(response["model"] == MODEL and response["provider_attempts"] == 1
            and response["finish_reason"] == "completed", "response_identity")
    usage = response["usage"]
    require(all(type(usage.get(k)) is int and usage[k] >= 0
                for k in ("input_tokens", "output_tokens", "total_tokens")), "unknown_usage")
    require(usage["total_tokens"] >= usage["input_tokens"] + usage["output_tokens"]
            and usage["output_tokens"] <= limit, "usage_bounds")
    return response


def rehearse(binary, destination, *, fault=None, version=1):
    rows, plan = prepare(binary, version=version)
    output_cap = plan["output_cap"]
    suffix = "" if version == 1 else f"-v{version}"
    pins = HERE / ("pins.json" if version == 1 else f"pins-v{version}.json")
    require(plan == strict_json(pins.read_bytes()), "plan_drift")
    destination.mkdir(parents=True, exist_ok=False)
    counts = {"attempts": 0, "completed": 0, "scripted_total_tokens": 0, "scripted_output_tokens": 0}
    scores, replies = [], []
    started = time.monotonic()
    stop = None
    with (destination / "journal.jsonl").open("x", encoding="utf-8") as journal:
        def record(value):
            journal.write(encode(value) + "\n")
            journal.flush()
            os.fsync(journal.fileno())
        record({"event": "session", "mode": "loopback_only", "plan": plan,
                "binary_sha256": sha(binary.read_bytes()), "real_provider_calls": 0})
        # Persist the directory entry before the first dispatch.
        if os.name == "posix":
            fd = os.open(destination, os.O_RDONLY)
            try:
                os.fsync(fd)
            finally:
                os.close(fd)
        for index, row in enumerate(rows):
            stage, case = row["stage"], row["case"]
            slot = [case["input"]["id"], stage["stage"]]
            try:
                reserve = stage["request_bytes"] + output_cap + 1024
                require(counts["attempts"] < MAX_SLOTS
                        and counts["scripted_total_tokens"] + reserve <= MAX_TOTAL
                        and counts["scripted_output_tokens"] + output_cap <= MAX_SLOTS * output_cap
                        and time.monotonic() - started + 2 * CALL_SECONDS <= SESSION_SECONDS,
                        "prospective_budget")
                record({"event": "dispatch", "slot": slot, "request_sha256": stage["request_sha256"]})
                counts["attempts"] += 1
                result, wire = exchange(binary, row, fault=fault if index == 0 else None)
                record({"event": "response", "slot": slot, "result": result, "wire": wire})
                response = validate_response(result, output_cap)
                usage = response["usage"]
                counts["scripted_total_tokens"] += usage["total_tokens"]
                counts["scripted_output_tokens"] += usage["output_tokens"]
                require(counts["scripted_total_tokens"] <= MAX_TOTAL
                        and counts["scripted_output_tokens"] <= MAX_SLOTS * output_cap, "observed_budget")
                replies.append(response["text"])
                score = invoke(binary, "score" + suffix, dict(case, responses=replies))
                record({"event": "score", "slot": slot, "score": score})
                require(score["stages"][-1]["score"] != "invalid", "invalid_advice")
                require(time.monotonic() - started <= SESSION_SECONDS, "session_deadline")
                counts["completed"] += 1
                if len(replies) == 2:
                    scores.append(score)
                    replies = []
            except (ValueError, OSError, subprocess.SubprocessError, KeyError, TypeError) as exc:
                stop = str(exc) if isinstance(exc, ValueError) else type(exc).__name__
                record({"event": "stop", "slot": slot, "reason": stop})
                break
        complete = counts["completed"] == MAX_SLOTS and stop is None
        report = {"status": "COMPLETE_SCRIPTED" if complete else "HOLD", **counts,
                  "strict_gold_pass": complete and all(s["strict_gold_pass"] for s in scores),
                  "case_scores": scores, "stop_reason": stop,
                  "real_provider_calls": 0, "live_authorized": False, "scripted_usage_not_provider_usage": True}
        record({"event": "summary", "report": report})
    with (destination / "result.json").open("x", encoding="utf-8") as f:
        f.write(encode(report) + "\n")
    return report


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--binary", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--version", type=int, choices=(1, 2, 3), default=1)
    args = p.parse_args()
    report = rehearse(args.binary.resolve(), args.out, version=args.version)
    print(encode(report))
    return 0 if report["strict_gold_pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
