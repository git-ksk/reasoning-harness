"""Apply archived loopback responses in exact Core builds, never contact a provider."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

from evaluation_checkpoint import need, strict_json
from evaluation_wire_probe import PROFILE, ARCHIVE, ARCHIVE_SHA, verify_saved, verify_rows

ROOT = Path(__file__).resolve().parents[1]
WIRE = ROOT / "evaluation/engine075-signed-numeric-wire-v1/observation.json"
WIRE_SHA = "d730161c52e026d03df8f382d656dc5093598379460e66cb5227231f8d34aed3"
PROBE = ROOT / "evaluation/engine075-signed-numeric-application-v1/probe.rs"
FAVORABLE = '{"binding_attributions":["attributable"],"support":"fully_supported","disposition":"preserved"}'
UNFAVORABLE = '{"binding_attributions":["not_attributable"],"support":"unsupported","disposition":"strengthened_or_unsupported"}'
MODES = ("decoded", "favorable", "unfavorable", "malformed", "missing")


def digest(data):
    return hashlib.sha256(data).hexdigest()


def git(*args, cwd=ROOT):
    return subprocess.check_output(["git", *args], cwd=cwd, text=True).strip()


def inputs():
    saved = verify_saved(PROFILE, ARCHIVE, ARCHIVE_SHA)
    cases = strict_json(PROFILE.with_name("cases.json").read_bytes())
    raw = WIRE.read_bytes()
    need(digest(raw) == WIRE_SHA, "wire_archive_digest")
    wire = strict_json(raw)
    need(wire["real_provider_calls"] == 0 and wire["live_authorized"] is False, "wire_not_offline")
    rows = verify_rows(saved, cases, wire["rows"])
    observed = {(r["case_id"], r["arm"]): r["response"]["text"] for r in rows}
    requests = {(r["case_id"], r["arm"]): r["raw_request"] for r in saved["observations"]}
    plans = {}
    for arm in ("baseline", "candidate"):
        plans[arm] = []
        for case in cases:
            slot = (case["id"], arm)
            for mode in MODES:
                response = {"decoded":observed.get(slot), "favorable":FAVORABLE,
                            "unfavorable":UNFAVORABLE, "malformed":"{invalid", "missing":None}[mode]
                plans[arm].append((mode, {**{k:case[k] for k in ("id","source","statement","kind")},
                    "response":response,"expected_request":requests[slot]}))
    return saved, cases, plans


def verify_application(cases, plans, rows):
    by_case = {c["id"]:c for c in cases}
    need(len(rows) == 60, "application_coverage")
    index = {(r["case_id"],r["arm"],r["mode"]):r for r in rows}
    need(len(index) == 60, "duplicate_slot")
    for arm, plan in plans.items():
        for mode, request in plan:
            r = index[(request["id"],arm,mode)]
            need(r["request"] == request["expected_request"], "request_drift")
            blocked = request["expected_request"] is None
            faithful = by_case[request["id"]]["expected_faithful"]
            accepted = not blocked and (mode == "favorable" or mode == "decoded" and faithful)
            status = "blocked" if blocked else "invalid" if mode == "malformed" else "missing" if mode == "missing" else "parsed"
            need(r["assessment_status"] == status and r["materialized"] is accepted, "assessment_application")
            final = r["finalization"]
            if accepted:
                need(isinstance(final["text"],str) and request["statement"] in final["text"]
                     and len(final["citations"]) == 1 and final["citations"][0]["binding_id"] == "b1"
                     and final["citations"][0]["source_id"] == "synthetic:sign-probe", "citation_or_text")
            else:
                need(final.get("text") is None and not final["citations"], "withheld_leak")
    for c in cases:
        if c["expected_faithful"]:
            for mode in MODES:
                need(index[(c["id"],"baseline",mode)]["finalization"] ==
                     index[(c["id"],"candidate",mode)]["finalization"], "faithful_regression")
    return {"slots":12,"application_trials":60,"decoded_materialized":sum(
        r["mode"]=="decoded" and r["materialized"] for r in rows),
        "adverse_candidate_trials_blocked":sum(r["arm"]=="candidate" and r["assessment_status"]=="blocked" for r in rows),
        "provider_calls":0,"live_authorized":False}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--output",required=True,type=Path)
    p.add_argument("--target-dir",required=True,type=Path)
    args = p.parse_args()
    need(not args.output.exists(),"existing_output")
    saved,cases,plans = inputs()
    source = PROBE.read_bytes()
    env = {k:os.environ[k] for k in ("PATH","HOME","CARGO_HOME","RUSTUP_HOME","TMPDIR","SYSTEMROOT") if k in os.environ}
    env.update(CARGO_NET_OFFLINE="true",CARGO_INCREMENTAL="0",CARGO_PROFILE_DEV_DEBUG="0",
               CARGO_TARGET_DIR=str(args.target_dir.resolve()))
    rows = []
    with tempfile.TemporaryDirectory(prefix="reason-application-") as tmp:
        for arm in ("baseline","candidate"):
            commit = saved[arm]
            checkout = Path(tmp)/arm
            git("worktree","add","--detach",str(checkout),commit)
            example = checkout/"crates/reasoning-harness-core/examples/engine075_application_probe.rs"
            try:
                need(git("rev-parse","HEAD",cwd=checkout)==commit,"source_identity")
                need(not example.exists(),"example_collision")
                example.parent.mkdir(exist_ok=True)
                example.write_bytes(source)
                plan = plans[arm]
                result = strict_json(subprocess.check_output(["cargo","run","--locked","--offline","-q","-p",
                    "reasoning-harness-core","--example","engine075_application_probe"],cwd=checkout,env=env,
                    input=json.dumps([x for _,x in plan],ensure_ascii=False),text=True,timeout=120))
                need(len(result)==len(plan),"application_count")
                for (mode,req),row in zip(plan,result):
                    need(row["case_id"]==req["id"],"application_order")
                    rows.append({**row,"arm":arm,"mode":mode})
            finally:
                if example.exists() and example.read_bytes()==source:
                    example.unlink()
                git("worktree","remove",str(checkout))
    summary = verify_application(cases,plans,rows)
    evidence={"schema":"engine075-offline-application-v1","baseline":saved["baseline"],"candidate":saved["candidate"],
              "wire_sha256":WIRE_SHA,"probe_sha256":digest(source),"summary":summary,"rows":rows}
    with args.output.open("x",encoding="utf-8") as f:
        json.dump(evidence,f,ensure_ascii=False,indent=2)
        f.write("\n")
    print(json.dumps(summary))


if __name__ == "__main__":
    main()
