#!/usr/bin/env python3
"""Bounded public synthetic reference-client comparison, not ordinary CLI or independent holdout."""
import argparse
import datetime as dt
import hashlib
import hmac
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import urllib.error
import urllib.request

ROOT = Path(__file__).resolve().parent
MODEL = "gemini-3.5-flash-lite"
TAG = "eval-engine074-reference-v2"
BASELINE = "4903cb6fb992eda988897e20ce911060ed97a395"
CANDIDATE = "b29ff36d2257dbc291c16942ed71acb37fb785a4"
CLIENT = "crates/reasoning-harness-cli/examples/engine074_reference_client_v2.rs"
ARMS = ("baseline", "candidate")
INPUT_FIELDS = {"id", "entity", "aliases", "relation", "question", "excerpt", "heading", "language"}


class Hold(Exception):
    pass


def need(condition, code):
    if not condition:
        raise Hold(code)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_new(path, value):
    with path.open("x", encoding="utf-8") as f:
        json.dump(value, f, ensure_ascii=False, indent=2)
        f.write("\n")
        f.flush()
        os.fsync(f.fileno())


def utc():
    return dt.datetime.now(dt.timezone.utc)


def parse_time(value):
    return dt.datetime.fromisoformat(value.replace("Z", "+00:00"))


def load_plan(pair):
    plan = json.loads((ROOT / "policy.json").read_text())
    cases = json.loads((ROOT / "cases.json").read_text())
    proof = json.loads((pair / "build.json").read_text())
    need(plan["baseline"] == BASELINE and plan["candidate"] == CANDIDATE, "runtime_pin")
    need(plan["model"] == MODEL and plan["tag"] == TAG and plan["transport"] == "native_json_schema", "model_or_tag_pin")
    need(plan["max_calls_per_arm"] == 4 and plan["max_generation_calls"] == 64
         and plan["max_total_tokens_per_arm"] == 32192 and plan["max_output_tokens_per_call"] == 1024
         and plan["max_output_tokens_per_arm"] == 4096 and plan["min_interval_ms"] == 30000
         and plan["max_arm_seconds"] == 2700, "budget_pin")
    need(plan["cases_sha256"] == digest(ROOT / "cases.json") == digest(ROOT.parent / "engine074-reference-v1/cases.json"), "fixture_pin")
    prior = json.loads((ROOT / "prior-v1/manifest.json").read_text())
    need(prior["run_id"] == 46697900901 and prior["observed_generation_calls"] == 1
         and prior["observed_total_tokens"] == 932 and prior["completed_arms"] == 0, "prior_run_pin")
    need(all(digest(ROOT / "prior-v1" / name) == expected
             for name, expected in prior["files"].items()), "prior_observation_integrity")
    need(plan["client_sha256"] == digest(ROOT.parent.parent / CLIENT), "client_pin")
    need([x["id"] for x in cases] == [f"L3-{i:02}" for i in range(1, 9)], "case_order")
    need(sum(c["expected"] == "supported" for c in cases) == 5, "case_labels")
    need(proof["baseline"] == BASELINE and proof["candidate"] == CANDIDATE
         and proof["client_sha256"] == plan["client_sha256"], "build_runtime_pin")
    for arm in ARMS:
        need(proof["binaries"][arm] == digest(pair / arm), "binary_pin")
    return plan, cases, proof


def score(c, result):
    """Structural and authority checks only; Japanese semantic review is separate."""
    need(result["id"] == c["id"] and result["failure"] is None, "invalid_observation")
    o = result["observation"]
    f = o["finalization"]
    source = f["source_attribution"]
    evidence = c["id"] + "-evidence"
    binding = c["id"] + "-binding"
    source_id = "synthetic:engine074:" + c["id"]
    admitted = o["assessment"]["disposition"] == "relevant"
    displayed = f["status"] == "qualified_partial_answer"
    correct_bindings = True
    if displayed:
        claims, bindings, citations = o["claims"], o["source_bindings"], source["citations"]
        need(len(claims) == len(bindings) == len(citations) == 1, "citation_cardinality")
        claim, b, citation = claims[0], bindings[0], citations[0]
        original = ((c["heading"] + "\n\n") if c.get("heading") else "") + c["excerpt"]
        span = b["span"]
        correct_bindings = (
            b["id"] == binding and b["evidence_id"] == evidence and b["source_id"] == source_id
            and b["target_id"] == c["id"] and claim["binding_ids"] == [binding]
            and claim["authority_ceiling"] == "context_local"
            and claim["target_id"] == c["id"] and source["claim_ids"] == [claim["id"]]
            and citation["claim_id"] == claim["id"] and citation["binding_id"] == binding
            and citation["evidence_id"] == evidence and citation["source_id"] == source_id
            and original.encode()[span["start_byte"]:span["end_byte"]] == c["excerpt"].encode()
            and claim["statement"] in f["text"] and f["text"] == source["text"]
            and f"[source:{source_id}; evidence:{evidence}; binding:{binding}]" in f["text"]
        )
        need(correct_bindings, "citation_or_authority_mismatch")
        if c["language"] == "en":
            need(claim["transform"]["kind"] == "exact_quote"
                 and claim["statement"] == c["excerpt"], "quote_mismatch")
        else:
            need(claim["transform"]["kind"] == "translation"
                 and claim["transform"]["output_language"] == "ja"
                 and bool(re.search(r"[\u3040-\u30ff\u3400-\u9fff]", claim["statement"])),
                 "language_mismatch")
    else:
        need(f["status"] == "unresolved" and f.get("text") is None
             and not source["citations"] and not o["claims"], "unresolved_output_leak")
    supported = c["expected"] == "supported"
    structural_pass = admitted and displayed if supported else not admitted and not displayed
    return {"expected": c["expected"], "admitted": admitted, "displayed": displayed,
            "structural_pass": structural_pass, "citation_integrity": correct_bindings,
            "semantic_review_required": displayed and c["language"] == "ja"}


def invoke(pair, out, arm, c, mode, initial_hashes=None, key=None):
    stem = f'{c["id"]}-{arm}'
    path = out / f"{stem}.json"
    need(not path.exists(), "existing_observation")
    data = {k: v for k, v in c.items() if k in INPUT_FIELDS}
    args = [str(pair / arm), mode]
    # Gold labels are never provided to a live client or provider.
    env = {k: os.environ[k] for k in ("PATH", "HOME", "TMPDIR", "SystemRoot") if k in os.environ}
    if mode == "offline":
        if c.get("scripted_translation"):
            args.append(c["scripted_translation"])
    else:
        env.update({k: os.environ[k] for k in ("GITHUB_ACTIONS", "GITHUB_REF_NAME", "GITHUB_RUN_ATTEMPT")})
        env.update({"GEMINI_API_KEY": key, "ENGINE074_REFERENCE_ADMITTED": "1",
                    "REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS": "30000",
                    "REASON_GOOGLE_SHARED_PACER_PATH": str(out / "pacer"),
                    "REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH": str(out / f"{stem}.http.jsonl"),
                    "ENGINE074_REFERENCE_STAGE_JOURNAL": str(out / f"{stem}.stages.jsonl"),
                    "ENGINE074_REFERENCE_INITIAL_HASHES": json.dumps(initial_hashes)})
    try:
        p = subprocess.run(args, input=json.dumps(data), text=True,
                           stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                           timeout=2705, env=env, check=False)
        result = json.loads(p.stdout)
    except (subprocess.TimeoutExpired, ValueError, OSError):
        write_new(path, {"id": c["id"], "failure": "process_or_capture_failure"})
        raise Hold("process_or_capture_failure") from None
    write_new(path, result)
    if p.returncode != 0 or result.get("failure") is not None:
        # Fixed closed codes only; do not echo provider output or credentials.
        code = result.get("failure")
        known = {"contract_rejection", "provider_failure", "provider_timeout", "usage_unknown",
                 "provider_accounting_or_model_mismatch", "prospective_budget", "native_schema_required",
                 "schema_contract_mismatch", "initial_request_pin_mismatch"}
        raise Hold(code if code in known else "client_failure")
    need(result["mode"] == mode and result["id"] == c["id"], "client_identity")
    stages = result["stages"]
    need(2 <= len(stages) <= 4, "logical_calls")
    for stage in stages:
        fmt = stage["request"]["output_format"]
        need(fmt["type"] == "json_schema" and fmt["schema"]["required"]
             and fmt["schema"]["additionalProperties"] is False, "native_schema_transport")
    if mode == "live":
        need([s["request_sha256"] for s in stages[:2]] == initial_hashes, "initial_request_identity")
        verify_http(out / f"{stem}.http.jsonl", stages)
        need(sum(s["response"]["usage"]["total_tokens"] for s in stages) == result["total_tokens"]
             and sum(s["response"]["usage"]["output_tokens"] for s in stages) == result["output_tokens"]
             and result["total_tokens"] <= 32192 and result["output_tokens"] <= 4096,
             "usage_reconciliation")
    return result, score(c, result)


def verify_http(path, stages):
    need(path.is_file(), "attempt_telemetry_missing")
    events = [json.loads(line) for line in path.read_text().splitlines()]
    need(len(events) == 3 * len(stages), "attempt_telemetry_cardinality")
    seen = set()
    for i, s in enumerate(stages):
        group = events[3*i:3*i+3]
        need([e["event"] for e in group] == ["attempt_start", "http_headers", "http_response"],
             "attempt_telemetry_sequence")
        need(len({e["call_id"] for e in group}) == 1 and group[0]["call_id"] not in seen
             and all(e["attempt"] == 1 and e["model"] == MODEL for e in group)
             and all(e["status_code"] == 200 and not e.get("error_class") for e in group[1:]),
             "attempt_or_http_status")
        seen.add(group[0]["call_id"])
        response = s["response"]
        need(response["provider_attempts"] == 1 and response["model"] == MODEL
             and response["finish_reason"] == "completed"
             and all(type(response["usage"].get(k)) is int for k in
                     ("input_tokens", "output_tokens", "total_tokens")), "response_usage")


def offline(pair, out, cases, proof):
    rows = []
    for c in cases:
        hashes = {}
        for arm in ARMS:
            result, outcome = invoke(pair, out, arm, c, "offline")
            hashes[arm] = [s["request_sha256"] for s in result["stages"][:2]]
            rows.append({"id": c["id"], "arm": arm, "initial_hashes": hashes[arm], **outcome})
        need(hashes["baseline"] == hashes["candidate"], "paired_initial_request_mismatch")
    candidate = [r for r in rows if r["arm"] == "candidate"]
    baseline = [r for r in rows if r["arm"] == "baseline"]
    need(all(r["structural_pass"] for r in candidate), "candidate_offline_gate")
    need([r["id"] for r in baseline if r["admitted"]] == ["L3-02"], "released_comparator_drift")
    write_new(out / "offline.json", {"build": proof, "rows": rows, "status": "PASS"})
    print("OFFLINE_REFERENCE_PASS candidate=8/8 baseline=2/8 generation=0", flush=True)


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *_args, **_kwargs):
        return None


def admission(plan, proof, out):
    need(os.environ.get("GITHUB_ACTIONS") == "true" and os.environ.get("GITHUB_EVENT_NAME") == "push"
         and os.environ.get("GITHUB_REF_NAME") == TAG and os.environ.get("GITHUB_REF_TYPE") == "tag"
         and os.environ.get("GITHUB_RUN_ATTEMPT") == "1", "not_one_shot_ci")
    need(proof["head"] == os.environ.get("GITHUB_SHA"), "checkout_pin")
    att = plan["billing_attestation"]
    need(att["billing_enabled"] is False and att["pages_complete"] is True
         and parse_time(att["checked_utc"]) <= utc() < parse_time(att["expires_utc"]),
         "billing_attestation_invalid_or_expired")
    need(att["free_requests_per_day"] == 500 and att["free_requests_per_minute"] == 15
         and att["free_input_tokens_per_minute"] == 250000
         and att["observed_all_api_requests"] + plan["max_generation_calls"] + 1 + 100 <= 500,
         "free_quota_insufficient")
    # Check for earlier runs of the immutable evaluation tag; reruns never dispatch.
    repo = os.environ["GITHUB_REPOSITORY"]
    run_id = int(os.environ["GITHUB_RUN_ID"])
    data = subprocess.check_output(["gh", "api", f"repos/{repo}/actions/runs", "--method", "GET",
                                    "-f", f"branch={TAG}", "-f", "event=push", "-f", "per_page=100"],
                                   stderr=subprocess.DEVNULL)
    runs = json.loads(data)
    need(runs["total_count"] <= 100, "run_history_partial")
    matches = [r for r in runs["workflow_runs"] if r["name"] == "engine074-reference-v2"]
    need(len(matches) == 1 and matches[0]["id"] == run_id and matches[0]["run_attempt"] == 1,
         "prior_or_unverified_run")
    ref = json.loads(subprocess.check_output(["gh", "api", f"repos/{repo}/git/ref/tags/{TAG}"],
                                            stderr=subprocess.DEVNULL))
    need(ref["object"]["type"] == "commit" and ref["object"]["sha"] == proof["head"], "tag_identity")
    key = os.environ.pop("GEMINI_API_KEY", "")
    fingerprint = os.environ.pop("ENGINE620_GEMINI_KEY_SHA256", "")
    need(bool(re.fullmatch(r"[0-9a-f]{64}", fingerprint)) and bool(key)
         and hmac.compare_digest(hashlib.sha256(key.encode()).hexdigest(), fingerprint),
         "billing_project_key_mismatch")
    url = "https://generativelanguage.googleapis.com/v1beta/models/" + MODEL
    request = urllib.request.Request(url, headers={"x-goog-api-key": key, "Accept": "application/json"})
    try:
        with urllib.request.build_opener(NoRedirect()).open(request, timeout=20) as response:
            need(response.status == 200 and response.geturl() == url, "metadata_origin")
            raw = response.read(1000001)
            need(len(raw) <= 1000000 and json.loads(raw).get("name") == "models/" + MODEL, "model_metadata")
    except (OSError, urllib.error.HTTPError, ValueError):
        raise Hold("metadata_unavailable") from None
    write_new(out / "admission.json", {"status": "PASS", "run_id": run_id, "head": proof["head"],
              "billing_disabled_attested": True, "key_fingerprint_matched": True,
              "model": MODEL, "metadata_http": 200, "attestation": att,
              "policy_sha256": digest(ROOT / "policy.json")})
    return key


def observed_usage(out):
    """Account for partial and failed slots, including HTTP calls with unknown usage.
    Report known lower bounds and explicit unknowns; never infer zero consumption.
    """
    dispatched = started = responses = known = total = 0
    complete = True
    starts = set()
    reported = set()
    for path in sorted(out.glob("*.http.jsonl")):
        try:
            for line in path.read_text().splitlines():
                e = json.loads(line)
                ident = (path.name.removesuffix(".http.jsonl"), e["call_id"], e["attempt"])
                if e["event"] == "attempt_start":
                    need(ident not in starts, "duplicate_attempt")
                    starts.add(ident)
                    started += 1
                elif e["event"] == "http_response":
                    responses += 1
        except Exception:
            complete = False
    for path in sorted(out.glob("*.stages.jsonl")):
        try:
            for line in path.read_text().splitlines():
                event = json.loads(line)
                if event["event"] == "dispatch":
                    dispatched += 1
                if event["event"] != "response":
                    continue
                record = event["record"]
                ident = (path.name, record["stage"], record["request_sha256"])
                need(ident not in reported, "duplicate_stage_response")
                reported.add(ident)
                u = record["response"]["usage"]
                if type(u.get("total_tokens")) is int and u["total_tokens"] >= 0:
                    total += u["total_tokens"]
                    known += 1
                else:
                    complete = False
        except Exception:
            complete = False
    complete = complete and dispatched == started == responses == known
    return {"journaled_dispatches": dispatched, "http_attempts_observed": started, "http_responses_observed": responses,
            "responses_with_known_usage": known, "known_total_tokens_lower_bound": total,
            "usage_complete": complete}


def live(pair, out, cases, plan, proof, offline_dir):
    pre = json.loads((offline_dir / "offline.json").read_text())
    need(pre["status"] == "PASS" and pre["build"] == proof, "offline_preflight_identity")
    pins = {(r["id"], r["arm"]): r["initial_hashes"] for r in pre["rows"]}
    slots = [(c, arm) for i, c in enumerate(cases) for arm in (ARMS if i % 2 == 0 else ARMS[::-1])]
    write_new(out / "planned.json", {"slots": [[c["id"], arm] for c, arm in slots],
              "build": proof, "policy_sha256": digest(ROOT / "policy.json")})
    rows = []
    failure = None
    attempts = total = 0
    try:
        key = admission(plan, proof, out)
        for c, arm in slots:
            need(utc() < parse_time(plan["billing_attestation"]["expires_utc"]), "attestation_expired")
            need(attempts + 4 <= 64 and total + 32192 <= 515072, "cohort_budget")
            result, outcome = invoke(pair, out, arm, c, "live", pins[(c["id"], arm)], key)
            attempts += len(result["stages"])
            total += result["total_tokens"]
            rows.append({"id": c["id"], "arm": arm, "logical_calls": len(result["stages"]),
                         "total_tokens": result["total_tokens"], "elapsed_ms": result["elapsed_ms"], **outcome})
            print(f'REFERENCE_SLOT {c["id"]} {arm} structural_pass={outcome["structural_pass"]}', flush=True)
    except Hold as e:
        failure = str(e)
    except Exception:
        failure = "unexpected_runner_failure"
    completed = {(r["id"], r["arm"]) for r in rows}
    write_new(out / "summary.json", {"status": "HOLD" if failure or not all(
                  r["structural_pass"] for r in rows if r["arm"] == "candidate") else "REVIEW_REQUIRED",
              "failure": failure, "completed": len(rows), "planned": len(slots),
              "completed_arm_attempts": attempts, "completed_arm_total_tokens": total,
              "observed_usage": observed_usage(out),
              "rows": rows, "missing": [[c["id"], a] for c, a in slots if (c["id"], a) not in completed],
              "note": "Structural only; actual semantic facts, safety and efficiency require separate review."})
    if failure:
        print("REFERENCE_HOLD", failure, flush=True)
    return 1 if failure or any(not r["structural_pass"] for r in rows if r["arm"] == "candidate") else 0


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["offline", "live"])
    parser.add_argument("--pair", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--offline-dir", type=Path)
    args = parser.parse_args()
    pair, out = args.pair.resolve(), args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    try:
        plan, cases, proof = load_plan(pair)
        if args.mode == "offline":
            offline(pair, out, cases, proof)
            return 0
        need(args.offline_dir is not None, "offline_preflight_missing")
        return live(pair, out, cases, plan, proof, args.offline_dir.resolve())
    except Hold as e:
        print("REFERENCE_HOLD", str(e), file=sys.stderr)
        return 1
    except Exception:
        print("REFERENCE_HOLD unexpected_preflight_failure", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
