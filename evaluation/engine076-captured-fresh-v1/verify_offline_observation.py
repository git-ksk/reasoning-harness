"""Verify archived scripted observations; no live execution or credential access."""
import hashlib
import json
from pathlib import Path

from offline import validate
from score_contract import load_scope

HERE = Path(__file__).resolve().parent
ARCHIVE = HERE / "offline-observation-47542819004"


def read(path):
    return json.loads(path.read_text())


def verify_stage_seeds(plan, case, arm, requests):
    seed = plan["seed"]
    regenerates = arm == "baseline" and case["expected_admission"] == "applied"
    expected = [seed, seed, seed + 1, seed + 10_001 if regenerates else seed]
    if [request["random_seed"] for request in requests] != expected:
        raise ValueError("stage seed mismatch")


def verify(root=ARCHIVE):
    plan, cases = load_scope()
    manifest = read(root / "manifest.json")
    actual = {str(p.relative_to(root)): hashlib.sha256(p.read_bytes()).hexdigest()
              for p in root.rglob("*") if p.is_file() and p != root / "manifest.json"}
    if actual != manifest["files"]:
        raise ValueError("archive file set/hash mismatch")
    if manifest["run_id"] != 47542819004 or manifest["status"] != "OFFLINE_PASS_ONLY" or manifest["provider_calls"] != 0:
        raise ValueError("archive identity")
    summary = read(root / "summary.json")
    if (summary["head"] != manifest["tested_merge_sha"]
            or summary["baseline"] != plan["baseline"] or summary["candidate"] != plan["candidate"]
            or summary["status"] != "OFFLINE_PASS_ONLY" or summary["provider_calls"] != 0
            or summary["fixture_sha256"] != hashlib.sha256((HERE / "fixture.rs").read_bytes()).hexdigest()):
        raise ValueError("summary identity")
    rows, pins = [], []
    for case in cases:
        paired = []
        for arm in plan["arm_order"]:
            slot = root / (case["id"] + "-" + arm)
            result = read(slot / "result.json")
            if read(slot / "case.json") != case or read(slot / "result.trace.json") != result["trace"]:
                raise ValueError("case/trace identity")
            rows.append(validate(case, arm, result))
            paired.append(result)
            requests = [x["request"] for x in result["stages"]]
            verify_stage_seeds(plan, case, arm, requests)
            pins.append({"id": case["id"], "arm": arm,
                         "requests": requests,
                         "scripted_prefix_responses": [x["response"] for x in result["stages"][:3]]})
        if paired[0]["stages"][:3] != paired[1]["stages"][:3]:
            raise ValueError("paired prefix mismatch")
    if sorted(rows, key=lambda r: (r["id"],r["arm"])) != sorted(summary["rows"], key=lambda r: (r["id"],r["arm"])):
        raise ValueError("summary row mismatch")
    if read(root / "request-pins.json") != {"kind": "offline_request_observations_only", "provider_calls": 0,
                                            "run_id": manifest["run_id"], "slots": pins}:
        raise ValueError("request pins mismatch")
    return {"status": "OFFLINE_PASS_ONLY", "files": len(actual), "slots": len(rows),
            "identical_paired_prefixes": len(cases)*3, "provider_calls": 0}


if __name__ == "__main__":
    print(json.dumps(verify(), indent=2))
