"""Offline profile validation, not a live runner or dispatch authorization."""
import argparse
import hashlib
import json
import re
from pathlib import Path
from evaluation_checkpoint import strict_json, need, integer, request_identity, CheckpointError

SHA = re.compile(r"[0-9a-f]{40}")

def preflight(path, manifest=None):
    path = Path(path)
    p = strict_json(path.read_text())
    need(p["schema"] == "offline-evaluation-profile-v1", "profile_schema")
    for key in ("baseline", "candidate"):
        need(isinstance(p[key], str) and SHA.fullmatch(p[key]), "source_pin")
    need(p["baseline"] != p["candidate"], "same_arm")
    need(p["cases"] == "cases.json", "case_path")
    raw = (path.parent / p["cases"]).read_bytes()
    need(hashlib.sha256(raw).hexdigest() == p["cases_sha256"], "case_digest")
    cases = strict_json(raw)
    need(isinstance(cases, list) and bool(cases), "empty_cases")
    need(p["mode"] == "offline_only" and p["paid_fallback"] is False
         and p["approval_required"] is True and p["unknown_usage"] == "stop"
         and type(p["max_attempts_per_request"]) is int
         and p["max_attempts_per_request"] == 1, "unsafe_policy")
    need(p["provider"] == "google" and isinstance(p["model"], str)
         and bool(p["model"].strip()), "model_policy")
    for key in ("max_output_tokens", "max_request_bytes", "max_generation_calls",
                "max_metadata_calls", "min_interval_seconds", "seed"):
        need(integer(p[key]) and p[key] > 0, "invalid_budget")
    need(p["stage"] == "assessment" and p["min_interval_seconds"] >= 30
         and p["max_metadata_calls"] == 1, "stage_policy")
    slots = {}
    ids = set()
    for c in cases:
        i = c["id"]
        need(isinstance(i, str) and bool(i) and i not in ids, "case_identity")
        ids.add(i)
        for k in ("source", "statement"):
            need(isinstance(c[k], str) and bool(c[k].strip()), "case_text")
        need(c["kind"] in ("paraphrase", "translation"), "case_kind")
        need(type(c["expected_faithful"]) is bool, "case_expectation")
        for arm in ("baseline", "candidate"):
            expected = c[arm + "_request_expected"]
            need(type(expected) is bool, "request_expectation")
            slots[(i, arm)] = expected
    count = sum(slots.values())
    need(count == p["max_generation_calls"], "generation_budget_mismatch")
    if manifest is not None:
        m = strict_json(Path(manifest).read_text())
        need(m["profile_sha256"] == hashlib.sha256(path.read_bytes()).hexdigest(),
             "profile_digest")
        need(m["baseline"] == p["baseline"] and m["candidate"] == p["candidate"],
             "manifest_source_pin")
        seen = {}
        for row in m["observations"]:
            key = (row["case_id"], row["arm"])
            need(key in slots and key not in seen, "manifest_slot")
            seen[key] = True
            if slots[key]:
                need(row["outcome"] == "request", "expected_request")
                r = request_identity(row["record"])
                need(r["stage"] == p["stage"] and r["request_bytes"] <= p["max_request_bytes"]
                     and r["request"]["max_tokens"] == p["max_output_tokens"]
                     and r["request"].get("random_seed") == p["seed"], "request_profile")
            else:
                need(row["outcome"] == "blocked" and row["reason"] == "NumericPrecisionExpansion"
                     and "record" not in row, "expected_guard")
        need(set(seen) == set(slots), "manifest_incomplete")
    return {"profile": p["profile"], "cases": len(cases), "slots": len(slots),
            "planned_generation_calls": count, "planned_metadata_calls": p["max_metadata_calls"],
            "request_manifest_validated": manifest is not None,
            "profile_sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
            "live_authorized": False, "provider_calls": 0,
            "status": "HOLD", "reason": "offline_only_not_live_admission"}

def main():
    a = argparse.ArgumentParser(description=__doc__)
    a.add_argument("profile")
    a.add_argument("--manifest")
    args = a.parse_args()
    try:
        print(json.dumps(preflight(args.profile, args.manifest), indent=2))
    except (CheckpointError, KeyError, TypeError, OSError, ValueError) as exc:
        print(json.dumps({"status": "HOLD", "error": str(exc), "live_authorized": False}))
        return 1
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
