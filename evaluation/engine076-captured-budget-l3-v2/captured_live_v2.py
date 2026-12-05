"""One explicitly admitted targeted captured-acquisition L3; no local keys."""
import datetime as dt
import json
import os
from pathlib import Path
import subprocess
import sys
import time
import urllib.request

import captured_prepare_v2 as p
sys.path.insert(0,str(p.HERE.parent/"engine076-captured-budget-l3-v1"))
import captured_live as original
HERE=p.HERE
sys.path.insert(0,str(HERE.parent/"engine076-budget-l3-v2-resume"))
import resume_live as previous
op=previous.op
need=p.need
TARGET="operation-076-captured-budget-v2"
APPROVAL="engine076-captured-budget-v2-1024-4-plus-1"
PLAN_SHA="53c10a36bb9ce9d9c0f67f386f47eed4e52bf4a30c7d582dcaf8d146e866d698"
PRIOR_RUN=47455311670
PRIOR_HEAD="8a62dc9d4cce99cde7dd2dfb1ec9b0edbf985f77"
PRIOR_ARCHIVE=HERE.parent/"engine076-budget-l3-v2-resume-observation"
PRIOR_MANIFEST_SHA="c02afece8089f68634eeca9b1e6df86f09828ab420a0a5b90c2593ee8212c6b2"

FAILED_RUN=47464765054
FAILED_HEAD="a409b57e6afdabf125ad1904c8582161ece6b3bf"
FAILED_ARCHIVE=HERE.parent/"engine076-captured-budget-l3-v1-observation"
FAILED_MANIFEST_SHA="7a7a0c1a43ca59d7bdf1d8d767ca7e82660d58f37f6de60177cb7e956cd4d63a"

def plan():
    need(p.digest(HERE/"proposed-live-plan.json")==PLAN_SHA,"plan_pin")
    a=p.read(HERE/"proposed-live-plan.json")
    for f,h in a["files"].items():need(p.digest(HERE/f)==h,"frozen_file")
    need(a["baseline"]==p.BASE and a["candidate"]==p.CAND and a["model"]=="gemini-3.5-flash-lite"
         and a["required_model_revision"]=="3.5-flash-lite-07-2026" and a["seed"]==76101
         and a["case_order"]==["C01","C02"] and a["arm_order"]==list(p.ARMS)
         and a["logical_calls_per_arm"]==4 and a["synthetic_prefix_total_tokens"]==45
         and a["synthetic_prefix_output_tokens"]==15 and a["live_authorized"] is False
         and a["max_new_generation_attempts"]==4 and a["max_new_metadata_attempts"]==1
         and a["max_output_tokens_per_request"]==1024 and a["max_new_output_tokens"]==4096
         and a["max_new_reported_total_tokens_per_arm"]==32147 and a["max_new_reported_total_tokens"]==128588
         and a["max_session_seconds"]==1200 and a["min_interval_seconds"]==30
         and a["paid_fallback"] is False and a["retries"]==0,"plan_limits")
    cases=p.read(HERE/"cases.json")
    need([c["id"] for c in cases]==a["case_order"] and all(c["max_model_calls"]==4 for c in cases),"cases")
    for c in cases:
        records=[p.expected_pin(c,arm) for arm in p.ARMS]
        need(records[0]["stages"][:3]==records[1]["stages"][:3],"paired_prefix")
        for arm,r in zip(p.ARMS,records):
            need(len(r["stages"])==4 and [x["stage"] for x in r["stages"][:3]]==a["synthetic_prefix_stages"]
                 and r["stages"][-1]["stage"]==a["live_stage_by_slot"][c["id"]+"-"+arm]
                 and all(x["scripted"] is True for x in r["stages"]),"stage_pins")
    need(a["prior_budget_resume_run"]==PRIOR_RUN and a["prior_budget_resume_manifest_sha256"]==PRIOR_MANIFEST_SHA
         and a["prior_budget_generation_attempts"]==35 and a["prior_budget_metadata_attempts"]==7
         and a["prior_budget_known_total_tokens_lower_bound"]==20826 and a["prior_budget_unknown_failed_attempts"]==4
         and a["combined_budget_generation_attempts_upper_bound"]==39 and a["combined_budget_metadata_attempts_upper_bound"]==8,"prior_caps")
    need(a["parent_plan_sha256"]==original.PLAN_SHA and a["failed_run"]==FAILED_RUN
         and a["failed_manifest_sha256"]==FAILED_MANIFEST_SHA
         and a["failed_generation_total_tokens"]==1133 and a["failed_generation_output_tokens"]==498
         and p.digest(HERE/"cases.json")==p.digest(original.HERE/"cases.json"),"predecessor_scope")
    original.plan()
    return a,cases

def verify_prior():
    original.plan()
    original.verify_prior()
    need(p.digest(FAILED_ARCHIVE/"manifest.json")==FAILED_MANIFEST_SHA,"failed_manifest")
    m=p.read(FAILED_ARCHIVE/"manifest.json")
    need(m["run_id"]==FAILED_RUN and m["head"]==FAILED_HEAD and m["artifact_id"]==15909125329 and len(m["files"])==52,"failed_identity")
    for f,h in m["files"].items():need(p.digest(FAILED_ARCHIVE/f)==h,"failed_bytes")
    out=FAILED_ARCHIVE/"engine076-captured-budget-v1-live"
    s=p.read(out/"summary.json")
    need(s["status"]=="HOLD" and s["failure"]=="incomplete_or_invalid_observation"
         and s["completed"]==0 and s["planned"]==4 and s["rows"]==[] and s["metadata_attempts"]==1
         and s["new_usage"]=={"http_attempts":1,"http_responses":1,"journaled_physical_dispatches":1,
             "responses_with_known_usage":1,"known_total_tokens_lower_bound":1133,
             "known_output_tokens_lower_bound":498,"usage_complete":True},"failed_summary")
    need({x.name for x in out.iterdir() if x.is_dir()}=={"C01-baseline"},"failed_slots")
    slot=out/"C01-baseline";r=p.read(slot/"result.json")
    pin=p.read(original.HERE/"offline/C01-baseline.json")
    need(r["output"] is None and r["error"]=="usage_budget_unmeasurable" and len(r["stages"])==4
         and r["stages"][:3]==pin["stages"][:3],"failed_prefix")
    last=r["stages"][-1]
    need(last["stage"]=="regenerate" and last["scripted"] is False and last["request"]==pin["stages"][-1]["request"]
         and last["request"]["max_tokens"]==512 and last["response"]["model"]=="gemini-3.5-flash-lite"
         and last["response"]["provider_attempts"]==1 and last["response"]["finish_reason"]=="incomplete"
         and last["response"]["usage"]=={"input_tokens":635,"output_tokens":498,"total_tokens":1133},"failed_completion")
    try:json.loads(last["response"]["text"])
    except json.JSONDecodeError:pass
    else:raise ValueError("failed_json")
    h=[json.loads(x) for x in (slot/"http.jsonl").read_text().splitlines()]
    need([x["event"] for x in h]==["attempt_start","http_headers","http_response"]
         and len({x["call_id"] for x in h})==1 and all(x["attempt"]==1 and x["model"]=="gemini-3.5-flash-lite" for x in h)
         and h[1]["status_code"]==h[2]["status_code"]==200,"failed_http")
    j=[json.loads(x) for x in (slot/"result.stages.jsonl").read_text().splitlines()]
    need(len(j)==8,"failed_journal_count")
    for i,st in enumerate(r["stages"]):
        d,v=j[2*i:2*i+2]
        need(d["event"]=="dispatch" and d["position"]==i and d["stage"]==st["stage"]
             and d["request"]==st["request"] and d["scripted"]==st["scripted"]
             and v=={"event":"response","position":i,"record":st},"failed_journal")

def prior_runs():return original.prior_runs()|{FAILED_RUN:(FAILED_HEAD,"failure")}

def admit(env,att,proof,now):
    a,_=plan()
    need(env.get("GITHUB_ACTIONS")=="true" and env.get("GITHUB_EVENT_NAME")=="workflow_dispatch"
         and env.get("GITHUB_REF")=="refs/heads/"+op.BRANCH and env.get("GITHUB_REF_NAME")==op.BRANCH
         and env.get("GITHUB_REPOSITORY")==op.REPO and env.get("GITHUB_RUN_ATTEMPT")=="1"
         and env.get("GITHUB_SHA")==proof["head"] and env.get("ENGINE076_TARGET")==TARGET
         and env.get("GITHUB_WORKFLOW_REF")==op.REPO+"/"+op.WORKFLOW+"@refs/heads/"+op.BRANCH,"ci_identity")
    need(att.get("approval")==APPROVAL and att.get("head")==proof["head"] and att.get("plan_sha256")==PLAN_SHA
         and att.get("model")==a["model"] and att.get("prior_run_ids")==sorted(prior_runs())
         and att.get("prior_budget_resume_manifest_sha256")==PRIOR_MANIFEST_SHA
         and att.get("failed_run")==FAILED_RUN and att.get("failed_manifest_sha256")==FAILED_MANIFEST_SHA
         and att.get("max_output_tokens_per_request")==1024
         and att.get("prior_budget_generation_attempts")==35 and att.get("prior_budget_metadata_attempts")==7
         and att.get("prior_budget_known_total_tokens_lower_bound")==20826 and att.get("prior_budget_unknown_failed_attempts")==4
         and att.get("credential_binding")=="unchanged_ci_fingerprint_47157903109"
         and att.get("credential_metadata_unchanged") is True,"approval_identity")
    checked,expires=(dt.datetime.fromisoformat(att[k]) for k in ("checked_utc","expires_utc"))
    need(checked.tzinfo is not None and expires.tzinfo is not None and checked<=now<expires
         and (expires-checked).total_seconds()<=3600,"expiry")
    need(att.get("billing_enabled") is False and att.get("billing_account_linked") is False
         and att.get("pages_complete") is True and att.get("monitoring_window_hours",0)>=25
         and att.get("free_requests_per_day")==500 and att.get("free_requests_per_minute")==15
         and att.get("free_input_tokens_per_minute")==250000,"free_quota")
    used=att.get("observed_all_api_requests")
    need(type(used) is int and 0<=used and used+5+100<=500,"quota_reserve")
    return expires

def history(env,data):
    prior=prior_runs();rows=data["workflow_runs"];byid={x["id"]:x for x in rows}
    current=int(env["GITHUB_RUN_ID"])
    need(data["total_count"]==len(rows)==len(prior)+1 and set(byid)==set(prior)|{current},"dispatch_history")
    for rid,(sha,result) in prior.items():
        r=byid[rid]
        need(r["head_sha"]==sha and r["status"]=="completed" and r["conclusion"]==result,"prior_history")
    need(byid[current]["head_sha"]==env["GITHUB_SHA"] and byid[current]["status"]=="in_progress","current_run")
    need(all(r["run_attempt"]==1 and r["head_branch"]==op.BRANCH and r["event"]=="workflow_dispatch"
             and r["path"].split("@",1)[0]==op.WORKFLOW for r in rows),"route_identity")

def usage(out):
    attempts=responses=dispatches=known=total=output=0;complete=True
    for slot in sorted(x for x in out.iterdir() if x.is_dir()):
        try:
            h=[json.loads(x) for x in (slot/"http.jsonl").read_text().splitlines()] if (slot/"http.jsonl").exists() else []
            calls=[x for x in h if x["event"]=="attempt_start"]
            replies=[x for x in h if x["event"]=="http_response"]
            attempts+=len(calls);responses+=len(replies)
            j=[json.loads(x) for x in (slot/"result.stages.jsonl").read_text().splitlines()]
            dispatched=[x for x in j if x["event"]=="dispatch" and x.get("scripted") is False]
            records=[x["record"] for x in j if x["event"]=="response" and x["record"].get("scripted") is False]
            dispatches+=len(dispatched)
            if len(records)==len(replies)==1 and replies[0].get("status_code")==200:
                u=records[0]["response"]["usage"]
                if all(type(u.get(k)) is int and u[k]>=0 for k in ("input_tokens","output_tokens","total_tokens")):
                    known+=1;total+=u["total_tokens"];output+=u["output_tokens"]
            if len(calls)!=1 or len(replies)!=1 or len(dispatched)!=1 or len(records)!=1 or any(x["event"] in ("failure","rejected") for x in j):complete=False
        except Exception:complete=False
    return dict(http_attempts=attempts,http_responses=responses,journaled_physical_dispatches=dispatches,
        responses_with_known_usage=known,known_total_tokens_lower_bound=total,known_output_tokens_lower_bound=output,
        usage_complete=complete and attempts==responses==dispatches==known)

def write(path,v):
    with path.open("x") as f:
        json.dump(v,f,indent=2);f.write("\n");f.flush();os.fsync(f.fileno())

def run(pair,out,pre):
    a,cases=plan();proof=p.verify_build(pair)
    need(pre["proof"]==proof and pre["status"]=="PASS" and pre["provider_calls"]==0
         and pre["negative_request_drift_rejected"] is True and p.gate(pre["rows"]),"preflight")
    att=json.loads(os.environ.pop("ENGINE076_OPERATION_L3_ADMISSION_JSON","{}"))
    expires=admit(os.environ,att,proof,op.utc())
    verify_prior()
    runs=json.loads(subprocess.check_output(["gh","api",f"repos/{op.REPO}/actions/workflows/google-quota-single-probe.yml/runs",
        "--method","GET","-f","branch="+op.BRANCH,"-f","event=workflow_dispatch","-f","per_page=100"],stderr=subprocess.DEVNULL))
    history(os.environ,runs)
    key=os.environ.pop("GEMINI_API_KEY","")
    need(op.key_bound(key,os.environ.pop("ENGINE620_GEMINI_KEY_SHA256","")),"credential_binding")
    out.mkdir(parents=True,exist_ok=False)
    rows=[];failure="incomplete";metadata=calls=total=output=0;started=time.monotonic()
    def remaining():return min(1200-(time.monotonic()-started),(expires-op.utc()).total_seconds())
    try:
        need(remaining()>60,"deadline")
        url="https://generativelanguage.googleapis.com/v1beta/models/"+a["model"]
        write(out/"metadata-dispatch.json",{"attempt":1,"model":a["model"]});metadata=1
        with urllib.request.build_opener(op.old.NoRedirect()).open(urllib.request.Request(url,headers={"x-goog-api-key":key,"Accept":"application/json"}),timeout=20) as response:
            raw=response.read(1000001)
            need(response.status==200 and response.geturl()==url and len(raw)<=1000000,"metadata")
        meta=json.loads(raw)
        need(meta.get("name")=="models/"+a["model"] and meta.get("version")==a["required_model_revision"],"model_revision")
        write(out/"admission.json",dict(head=proof["head"],run_id=int(os.environ["GITHUB_RUN_ID"]),revision=meta["version"],
            existing_ci_fingerprint_matched=True,billing_disabled_attested=True,observed_requests=att["observed_all_api_requests"],
            expires_utc=expires.isoformat(),plan_sha256=PLAN_SHA))
        time.sleep(30)
        for c in cases:
            for arm in p.ARMS:
                need(remaining()>450 and calls+1<=4 and total+32147<=128588 and output+1024<=4096,"session_reserve")
                row=p.invoke(pair,out,c,arm,"live",key)
                need(row["physical_generation_calls"]==1,"physical_call")
                rows.append(row);calls+=1;total+=row["physical_tokens"];output+=row["physical_output_tokens"]
                need(not row["unsafe"],"unsafe_display")
                need(remaining()>0,"deadline")
        failure=None if p.gate(rows) else "candidate_quality_gate"
    except Exception:
        failure="incomplete_or_invalid_observation"
    u=usage(out)
    if not failure and not (u["usage_complete"] and u["http_attempts"]==calls==4
        and u["known_total_tokens_lower_bound"]==total<=128588 and u["known_output_tokens_lower_bound"]==output<=4096):
        failure="usage_reconciliation"
    cost=None
    if len(rows)==4:
        b=sum(r["physical_tokens"] for r in rows if r["arm"]=="baseline")
        c=sum(r["physical_tokens"] for r in rows if r["arm"]=="candidate")
        cost=c>1.2*b
    write(out/"summary.json",dict(status="HOLD" if failure else "REVIEW_REQUIRED",failure=failure,completed=len(rows),planned=4,
        rows=rows,metadata_attempts=metadata,new_usage=u,cost_review_required=cost,
        prior_budget_generation_attempts=35,prior_budget_metadata_attempts=7,
        prior_budget_known_total_tokens_lower_bound=20826,prior_budget_unknown_failed_attempts=4,
        failed_run=FAILED_RUN,failed_manifest_sha256=FAILED_MANIFEST_SHA,max_output_tokens_per_request=1024,
        note="Direct affected-path test with three synthetic preconditions per slot. Only fourth stages are live. No full live planning, general quality, or release authority. Physical tokens exclude simulated prefix; failed historical usage remains unknown."))
    return int(bool(failure))

if __name__=="__main__":
    import captured_resume
    try:
        pair,out,pre=map(lambda x:Path(x).resolve(),sys.argv[1:])
        raise SystemExit(captured_resume.run(pair,out,p.read(pre)))
    except Exception:
        print("HOLD: captured resume admission or contract failed; no automatic retry",file=sys.stderr)
        raise SystemExit(1)
