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
TAG = "eval-engine074-reference-resume-v1"
BASELINE = "4903cb6fb992eda988897e20ce911060ed97a395"
CANDIDATE = "b29ff36d2257dbc291c16942ed71acb37fb785a4"
CLIENT = "crates/reasoning-harness-cli/examples/engine074_reference_resume.rs"
ARMS = ("baseline", "candidate")
PRIOR = ROOT / "prior-v2"
PARTIAL = ("L3-02", "baseline")
PRESERVED = [("L3-01", "baseline"), ("L3-01", "candidate"), ("L3-02", "candidate")]
NEW_CALL_CAP = 49
FAILED_RESERVE = 7397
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
         and plan["max_new_generation_calls"] == NEW_CALL_CAP
         and plan["failed_attempt_token_reserve"] == FAILED_RESERVE
         and plan["max_total_tokens_per_arm"] == 32192 and plan["max_output_tokens_per_call"] == 1024
         and plan["max_output_tokens_per_arm"] == 4096 and plan["min_interval_ms"] == 30000
         and plan["max_arm_seconds"] == 2700, "budget_pin")
    need(plan["cases_sha256"] == digest(ROOT / "cases.json") == digest(ROOT.parent / "engine074-reference-v1/cases.json"), "fixture_pin")
    prior = json.loads((ROOT.parent / "engine074-reference-v2/prior-v1/manifest.json").read_text())
    need(prior["run_id"] == 46697900901 and prior["observed_generation_calls"] == 1
         and prior["observed_total_tokens"] == 932 and prior["completed_arms"] == 0, "prior_run_pin")
    need(all(digest(ROOT.parent / "engine074-reference-v2/prior-v1" / name) == expected
             for name, expected in prior["files"].items()), "prior_observation_integrity")
    need(plan["client_sha256"] == digest(ROOT.parent.parent / CLIENT), "client_pin")
    need([x["id"] for x in cases] == [f"L3-{i:02}" for i in range(1, 9)], "case_order")
    need(sum(c["expected"] == "supported" for c in cases) == 5, "case_labels")
    need(proof["baseline"] == BASELINE and proof["candidate"] == CANDIDATE
         and proof["client_sha256"] == plan["client_sha256"], "build_runtime_pin")
    for arm in ARMS:
        need(proof["binaries"][arm] == digest(pair / arm), "binary_pin")
    need(plan["prior_manifest_sha256"] == digest(PRIOR / "manifest.json"), "prior_v2_manifest_pin")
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


def invoke(pair, out, arm, c, mode, initial_hashes=None, key=None, prefix=None):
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
    if prefix is not None:
        need((c["id"], arm) == PARTIAL, "resume_slot_mismatch")
        prefix_path = out / "resume-prefix.json"
        write_new(prefix_path, prefix)
        env["ENGINE074_REFERENCE_RESUME_PREFIX"] = str(prefix_path)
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
        if prefix is not None:
            need(stages[0] == {**prefix, "replayed": True}
                 and len(stages) == 2, "resume_prefix_mismatch")
            verify_http(out / f"{stem}.http.jsonl", stages[1:])
            journal = [json.loads(line) for line in (out / f"{stem}.stages.jsonl").read_text().splitlines()]
            need([e["event"] for e in journal] == ["replay", "dispatch", "response"]
                 and journal[0]["record"] == stages[0], "resume_journal_mismatch")
        else:
            need(not any(s.get("replayed") for s in stages), "unexpected_replay")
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
         and att["observed_all_api_requests"] + plan["max_new_generation_calls"] + 1 + 100 <= 500,
         "free_quota_insufficient")
    # Check for earlier runs of the immutable evaluation tag; reruns never dispatch.
    repo = os.environ["GITHUB_REPOSITORY"]
    run_id = int(os.environ["GITHUB_RUN_ID"])
    data = subprocess.check_output(["gh", "api", f"repos/{repo}/actions/runs", "--method", "GET",
                                    "-f", f"branch={TAG}", "-f", "event=push", "-f", "per_page=100"],
                                   stderr=subprocess.DEVNULL)
    runs = json.loads(data)
    need(runs["total_count"] <= 100, "run_history_partial")
    matches = [r for r in runs["workflow_runs"] if r["name"] == "engine074-reference-resume-v1"]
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


def validate_prior(cases, pre):
    manifest = json.loads((PRIOR / "manifest.json").read_text())
    need(manifest["run_id"] == 46701549933 and manifest["artifact_id"] == 15517334137
         and manifest["head"] == "a66e6caf35f0f8a4579a162bc9e390cd786e2149"
         and manifest["completed_arms"] == 3 and manifest["attempts"] == 8
         and manifest["known_total_tokens"] == 5931 and manifest["unknown_usage_attempts"] == 1,
         "prior_v2_pin")
    need(set(manifest["files"]) == {str(p.relative_to(PRIOR)) for p in PRIOR.rglob("*")
                                   if p.is_file() and p.name != "manifest.json"}, "prior_v2_file_set")
    need(all(digest(PRIOR / n) == h for n, h in manifest["files"].items()), "prior_v2_integrity")
    old = json.loads((PRIOR / "offline/offline.json").read_text())
    need(old["status"] == "PASS" and old["build"]["head"] == manifest["head"]
         and old["build"]["baseline"] == BASELINE and old["build"]["candidate"] == CANDIDATE,
         "prior_v2_build")
    need(old["rows"] == pre["rows"], "prior_initial_request_or_offline_verdict_drift")
    live_dir = PRIOR / "live"
    admission_receipt = json.loads((live_dir / "admission.json").read_text())
    need(admission_receipt["status"] == "PASS" and admission_receipt["run_id"] == manifest["run_id"]
         and admission_receipt["head"] == manifest["head"]
         and admission_receipt["model"] == MODEL and admission_receipt["key_fingerprint_matched"]
         and admission_receipt["billing_disabled_attested"], "prior_admission")
    original = json.loads((live_dir / "summary.json").read_text())
    need(original["status"] == "HOLD" and original["failure"] == "provider_failure"
         and original["completed"] == 3 and original["planned"] == 16
         and [(r["id"], r["arm"]) for r in original["rows"]] == PRESERVED, "prior_v2_summary")
    pins = {(r["id"], r["arm"]): r["initial_hashes"] for r in pre["rows"]}
    by_id = {c["id"]: c for c in cases}
    for row in original["rows"]:
        slot = (row["id"], row["arm"])
        stem = "-".join(slot)
        result = json.loads((live_dir / f"{stem}.json").read_text())
        need(result["mode"] == "live" and result["failure"] is None, "prior_completed_invalid")
        stages = result["stages"]
        need([s["request_sha256"] for s in stages[:2]] == pins[slot], "prior_completed_request_drift")
        verify_http(live_dir / f"{stem}.http.jsonl", stages)
        outcome = score(by_id[slot[0]], result)
        need(all(row[k] == v for k, v in outcome.items())
             and row["logical_calls"] == len(stages) and row["total_tokens"] == result["total_tokens"]
             and row["elapsed_ms"] == result["elapsed_ms"], "prior_completed_score_drift")
    partial = json.loads((live_dir / "L3-02-baseline.json").read_text())
    need(partial["id"] == PARTIAL[0] and partial["mode"] == "live"
         and partial["failure"] == "provider_failure" and partial["observation"] is None
         and partial["elapsed_ms"] == 59808 and partial["total_tokens"] == 729
         and partial["output_tokens"] == 23, "prior_partial_identity")
    stages = partial["stages"]
    need(len(stages) == 2 and [s["stage"] for s in stages] == ["binding", "qualification"]
         and [s["request_sha256"] for s in stages] == pins[PARTIAL]
         and stages[1]["failure"] == "ProviderUnavailable" and "response" not in stages[1]
         and stages[1]["request_bytes"] + stages[1]["request"]["max_tokens"] + 1024 == FAILED_RESERVE,
         "prior_partial_stage_identity")
    prefix = stages[0]
    response = prefix["response"]
    need(response["model"] == MODEL and response["provider_attempts"] == 1
         and response["finish_reason"] == "completed"
         and response["usage"] == {"input_tokens": 706, "output_tokens": 23, "total_tokens": 729},
         "prior_prefix_usage")
    events = [json.loads(line) for line in (live_dir / "L3-02-baseline.http.jsonl").read_text().splitlines()]
    need(len(events) == 6 and [e["event"] for e in events] ==
         ["attempt_start", "http_headers", "http_response"] * 2
         and all(e["model"] == MODEL and e["attempt"] == 1 for e in events)
         and len({e["call_id"] for e in events[:3]}) == len({e["call_id"] for e in events[3:]}) == 1
         and events[0]["call_id"] != events[3]["call_id"]
         and all(e["status_code"] == 200 for e in events[1:3])
         and all(e["status_code"] == 503 for e in events[4:6])
         and events[5]["error_class"] == "provider_unavailable"
         and events[5]["rate_limit_headers"] == "retry-after=30", "prior_503_not_eligible")
    journal = [json.loads(line) for line in (live_dir / "L3-02-baseline.stages.jsonl").read_text().splitlines()]
    need([e["event"] for e in journal] == ["dispatch", "response", "dispatch", "failure"]
         and journal[1]["record"] == prefix and journal[3]["record"] == stages[1], "prior_partial_journal")
    usage = observed_usage(live_dir)
    need(usage == original["observed_usage"]
         and usage["http_attempts_observed"] == 8 and usage["known_total_tokens_lower_bound"] == 5931
         and usage["responses_with_known_usage"] == 7 and not usage["usage_complete"],
         "prior_usage")
    return original, prefix


def resume_preflight(pair, out, cases, proof):
    pre = json.loads((out / "offline.json").read_text())
    original, prefix = validate_prior(cases, pre)
    test_dir = out / "resume-control"
    test_dir.mkdir()
    c = next(c for c in cases if c["id"] == PARTIAL[0])
    result, outcome = invoke(pair, test_dir, PARTIAL[1], c, "offline", prefix=prefix)
    need(result["stages"][0] == {**prefix, "replayed": True}
         and len(result["stages"]) == 2 and result["stages"][1]["scripted"]
         and result["total_tokens"] == 729, "offline_resume_prefix")
    expected = json.loads((out / "L3-02-baseline.json").read_text())
    need(result["observation"] == expected["observation"], "offline_resume_finalization")
    write_new(out / "resume-preflight.json", {"status": "PASS", "prior_completed": original["completed"],
              "prior_manifest_sha256": digest(PRIOR / "manifest.json"), "build": proof,
              "replayed_stage": "binding", "remaining_stage": "qualification"})
    print("RESUME_PREFLIGHT_PASS preserved=3 pending=13 prefix_replayed=1 generation=0", flush=True)


def live(pair, out, cases, plan, proof, offline_dir):
    pre = json.loads((offline_dir / "offline.json").read_text())
    control = json.loads((offline_dir / "resume-preflight.json").read_text())
    need(pre["status"] == control["status"] == "PASS" and pre["build"] == control["build"] == proof
         and control["prior_manifest_sha256"] == plan["prior_manifest_sha256"], "offline_preflight_identity")
    original, prefix = validate_prior(cases, pre)
    pins = {(r["id"], r["arm"]): r["initial_hashes"] for r in pre["rows"]}
    all_slots = [(c, arm) for i, c in enumerate(cases) for arm in (ARMS if i % 2 == 0 else ARMS[::-1])]
    slots = [(c, arm) for c, arm in all_slots if (c["id"], arm) not in PRESERVED]
    need(len(slots) == 13 and (slots[0][0]["id"], slots[0][1]) == PARTIAL
         and original["missing"] == [[c["id"], arm] for c, arm in slots], "resume_slot_order")
    need(sum(1 if (c["id"], a) == PARTIAL else 4 for c, a in slots) == NEW_CALL_CAP
         and 8 + NEW_CALL_CAP <= 64, "resume_call_cap")
    write_new(out / "planned.json", {"slots": [[c["id"], arm] for c, arm in slots],
              "preserved": [list(s) for s in PRESERVED], "prior_manifest_sha256": plan["prior_manifest_sha256"],
              "prefix": {"slot": list(PARTIAL), "stage": "binding", "request_sha256": prefix["request_sha256"]},
              "build": proof, "policy_sha256": digest(ROOT / "policy.json")})
    rows = [{**r, "origin": "original-v2"} for r in original["rows"]]
    failure = None
    attempts = 0
    known_total = 5931
    try:
        key = admission(plan, proof, out)
        for c, arm in slots:
            need(utc() < parse_time(plan["billing_attestation"]["expires_utc"]), "attestation_expired")
            resume = (c["id"], arm) == PARTIAL
            ceiling = 1 if resume else 4
            need(attempts + ceiling <= NEW_CALL_CAP and 8 + attempts + ceiling <= 64
                 and known_total + FAILED_RESERVE + 32192 <= 515072, "cohort_budget")
            result, outcome = invoke(pair, out, arm, c, "live", pins[(c["id"], arm)], key,
                                     prefix=prefix if resume else None)
            new_calls = len(result["stages"]) - int(resume)
            need(new_calls <= ceiling, "resume_attempt_overflow")
            attempts += new_calls
            known_total += result["total_tokens"] - (729 if resume else 0)
            rows.append({"id": c["id"], "arm": arm, "logical_calls": len(result["stages"]),
                         "total_tokens": result["total_tokens"],
                         "elapsed_ms": result["elapsed_ms"] + (59808 if resume else 0),
                         "origin": "resumed-v2-prefix" if resume else "continuation",
                         "historical_failed_attempts": int(resume), **outcome})
            print(f'REFERENCE_SLOT {c["id"]} {arm} structural_pass={outcome["structural_pass"]}', flush=True)
    except Hold as e:
        failure = str(e)
    except Exception:
        failure = "unexpected_runner_failure"
    completed = {(r["id"], r["arm"]) for r in rows}
    usage = observed_usage(out)
    complete = len(completed) == 16
    structural = complete and all(r["structural_pass"] for r in rows if r["arm"] == "candidate")
    if usage["http_attempts_observed"] > NEW_CALL_CAP or not usage["usage_complete"]:
        failure = failure or "new_usage_incomplete_or_over_cap"
    write_new(out / "summary.json", {"status": "REVIEW_REQUIRED" if structural and not failure else "HOLD",
              "failure": failure, "completed": len(completed), "planned": 16,
              "preserved_arms": 3, "new_completed_arms": len(completed) - 3,
              "rows": rows, "missing": [[c["id"], a] for c, a in all_slots if (c["id"], a) not in completed],
              "original_usage": original["observed_usage"], "continuation_usage": usage,
              "combined_attempts_observed": 8 + usage["http_attempts_observed"],
              "combined_known_total_tokens_lower_bound": 5931 + usage["known_total_tokens_lower_bound"],
              "combined_usage_complete": False, "historical_unknown_usage_attempts": 1,
              "historical_failed_attempt_token_reserve": FAILED_RESERVE,
              "note": "Preserved prior 503 and unknown usage; report complete successful logical path costs separately from failed-attempt overhead. Semantic, efficiency and release review mandatory."})
    if failure:
        print("REFERENCE_HOLD", failure, flush=True)
    return 0 if structural and not failure else 1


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
            resume_preflight(pair, out, cases, proof)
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
