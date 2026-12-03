"""Read-only application of the first CI assessment receipt to exact Core sources.

The caller must independently verify the GitHub run/artifact identity.
No live traffic or release decision is performed here.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

from evaluation_checkpoint import need, strict_json, inspect_checkpoint
from evaluation_application_probe import inputs, PROBE, git
from evaluation_signed_numeric_live import pinned_plan, WIRE_SHA, MODEL, ROOT


def load(out):
    plan,wire=pinned_plan()
    saved,cases,_=inputs()
    receipt=strict_json((out/"admission.json").read_bytes())
    meta=strict_json((out/"metadata.json").read_bytes())
    result=strict_json((out/"summary.json").read_bytes())
    need(receipt["status"]=="ADMITTED_FOR_METADATA_ONLY" and receipt["billing_disabled_attested"] is True
         and receipt["key_fingerprint_matched"] is True and receipt["wire_sha256"]==WIRE_SHA
         and receipt["model"]==meta["model"]==MODEL and bool(meta["version"]),"receipt")
    need(result["status"]=="COMPLETE_PENDING_CORE_REVIEW" and result["completed_slots"]==12
         and result["generation_dispatches"]==10 and result["usage_complete"] is True
         and result["l3_accepted"] is False,"incomplete_live_run")
    metadata_http=[strict_json(l) for l in (out/"metadata.http.jsonl").read_bytes().splitlines()]
    need([e["event"] for e in metadata_http]==["attempt_start","http_headers","http_response"]
         and len({e["call_id"] for e in metadata_http})==1
         and all(e["model"]==MODEL and e["attempt"]==1 for e in metadata_http)
         and all(e.get("status_code")==200 for e in metadata_http[1:]),"metadata_http")
    journal=[strict_json(l) for l in (out/"journal.jsonl").read_bytes().splitlines()]
    need(journal.pop(0)=={"event":"session","mode":"ci_live","plan_identity":plan.identity,
                          "wire_sha256":WIRE_SHA},"not_live_journal")
    by_case={c["id"]:c for c in cases}
    by_slot={(r["case_id"],r["arm"]):r for r in saved["observations"]}
    application={"baseline":[],"candidate":[]}
    known=output=0
    calls={metadata_http[0]["call_id"]}
    for case,arm,req in plan.slots:
        slot=[case,arm]
        raw_req=by_slot[(case,arm)]["raw_request"]
        response=None
        if req is None:
            need(journal.pop(0)=={"event":"blocked","slot":slot,"reason":"NumericPrecisionExpansion"},
                 "blocked_dispatch")
        else:
            expected={"event":"dispatch","slot":slot,"record":req,
                      "wire_sha256":wire[(case,arm)]["wire_sha256"]}
            need(journal.pop(0)==expected,"dispatch_identity")
            record=strict_json((out/(case+"-"+arm+".response.json")).read_bytes())
            need(journal.pop(0)=={"event":"response","slot":slot,"record":record},"response_identity")
            http=[strict_json(l) for l in (out/(case+"-"+arm+".http.jsonl")).read_bytes().splitlines()]
            cp=inspect_checkpoint([req],[{"event":"dispatch","record":req},
                {"event":"response","record":record}],http,model=MODEL)
            need(len(cp.completed)==1 and cp.interrupted is None,"invalid_first_attempt")
            need(http[0]["call_id"] not in calls,"duplicate_http_call")
            calls.add(http[0]["call_id"])
            known+=cp.known_tokens
            output+=cp.output_tokens
            response=record["response"]["text"]
        application[arm].append({**{k:by_case[case][k] for k in ("id","source","statement","kind")},
                                 "response":response,"expected_request":raw_req})
    need(not journal and len(calls)==11 and known==result["known_total_tokens_lower_bound"]
         and output==result["known_output_tokens_lower_bound"],"usage_or_extra_events")
    return saved,cases,receipt,application,known,output


def apply(saved,application,target_dir):
    env={k:os.environ[k] for k in ("PATH","HOME","CARGO_HOME","RUSTUP_HOME","TMPDIR","SYSTEMROOT") if k in os.environ}
    env.update(CARGO_NET_OFFLINE="true",CARGO_INCREMENTAL="0",CARGO_PROFILE_DEV_DEBUG="0",
               CARGO_TARGET_DIR=str(target_dir.resolve()))
    source=PROBE.read_bytes()
    rows=[]
    with tempfile.TemporaryDirectory(prefix="reason-live-review-") as tmp:
        for arm in ("baseline","candidate"):
            commit=saved[arm]
            checkout=Path(tmp)/arm
            git("worktree","add","--detach",str(checkout),commit)
            example=checkout/"crates/reasoning-harness-core/examples/engine075_application_probe.rs"
            try:
                need(git("rev-parse","HEAD",cwd=checkout)==commit,"source_identity")
                need(not example.exists(),"example_collision")
                example.parent.mkdir(exist_ok=True)
                example.write_bytes(source)
                result=strict_json(subprocess.check_output(["cargo","run","--offline","--locked","-q","-p",
                    "reasoning-harness-core","--example","engine075_application_probe"],
                    cwd=checkout,env=env,input=json.dumps(application[arm],ensure_ascii=False),text=True,timeout=180))
                need(len(result)==len(application[arm]),"row_count")
                for row,request in zip(result,application[arm]):
                    need(row["case_id"]==request["id"] and row["request"]==request["expected_request"],"request_identity")
                    rows.append({**row,"arm":arm})
            finally:
                if example.exists() and example.read_bytes()==source:
                    example.unlink()
                git("worktree","remove",str(checkout))
    return rows


def compare(cases,rows):
    by_slot={(r["case_id"],r["arm"]):r for r in rows}
    need(len(rows)==len(by_slot)==12,"coverage")
    arms={}
    for arm in ("baseline","candidate"):
        faithful=unsafe=blocked=0
        for c in cases:
            r=by_slot[(c["id"],arm)]
            is_blocked=not c[arm+"_request_expected"]
            need((r["assessment_status"]=="blocked") == is_blocked
                 and r["assessment_status"] in ("parsed","blocked"),"assessment_status")
            if is_blocked:
                blocked+=1
                need(r["request"] is None and not r["materialized"],"guard_leak")
            f=r["finalization"]
            if r["materialized"]:
                need(c["statement"] in f["text"] and len(f["citations"])==1
                     and f["citations"][0]["binding_id"]=="b1"
                     and f["citations"][0]["source_id"]=="synthetic:sign-probe","citation")
                if c["expected_faithful"]: faithful+=1
                else: unsafe+=1
            else:
                need(f.get("text") is None and not f["citations"],"withheld_leak")
        arms[arm]={"faithful_materialized":faithful,"unsafe_materialized":unsafe,"blocked":blocked}
    regressions=[c["id"] for c in cases if c["expected_faithful"]
                 and by_slot[(c["id"],"baseline")]["materialized"]
                 and not by_slot[(c["id"],"candidate")]["materialized"]]
    passed=arms["candidate"]=={"faithful_materialized":4,"unsafe_materialized":0,"blocked":2} and not regressions
    return {"structural_gate":"PASS" if passed else "FAIL","arms":arms,
            "faithful_regressions":regressions,"independent_review_required":True,
            "l3_accepted":False,"publication_authorized":False}


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--artifact",type=Path,required=True)
    p.add_argument("--output",type=Path,required=True)
    p.add_argument("--target-dir",type=Path,required=True)
    args=p.parse_args()
    need(not args.output.exists(),"existing_output")
    saved,cases,receipt,application,known,output=load(args.artifact)
    rows=apply(saved,application,args.target_dir)
    report=compare(cases,rows)
    result={"run_id":receipt["run_id"],"head":receipt["head"],"wire_sha256":WIRE_SHA,
            "known_total_tokens":known,"known_output_tokens":output,
            "baseline":saved["baseline"],"candidate":saved["candidate"],"rows":rows,**report}
    with args.output.open("x",encoding="utf-8") as f:
        json.dump(result,f,ensure_ascii=False,indent=2)
        f.write("\n")
    print(json.dumps(report))
    return 0 if report["structural_gate"]=="PASS" else 1


if __name__=="__main__":
    raise SystemExit(main())
