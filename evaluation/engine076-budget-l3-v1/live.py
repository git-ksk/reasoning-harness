"""Separately admitted, one-shot, physically bounded paired evaluation."""
import datetime as dt
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import time
import urllib.request
import prepare as prep

HERE=prep.HERE
spec=importlib.util.spec_from_file_location("operation",HERE.parent/"engine076-operation-l3-v1/run.py")
op=importlib.util.module_from_spec(spec)
spec.loader.exec_module(op)
TARGET="operation-076-budget"
APPROVAL="engine076-budget-18-plus-1"
PRIOR={47338634551:("30a9d4a9ba113ad92efafb320cd2f5ee9dc0d5da","failure"),
       47364475364:("b25ad3e937b0f5f1307614560695b0498db07a88","success")}
need=prep.need

def admit(env,att,proof,now):
    p,_,_=prep.load()
    need(env.get("GITHUB_ACTIONS")=="true" and env.get("GITHUB_EVENT_NAME")=="workflow_dispatch"
         and env.get("GITHUB_REF")=="refs/heads/"+op.BRANCH and env.get("GITHUB_REF_NAME")==op.BRANCH
         and env.get("GITHUB_REPOSITORY")==op.REPO and env.get("GITHUB_RUN_ATTEMPT")=="1"
         and env.get("GITHUB_SHA")==proof["head"] and env.get("ENGINE076_TARGET")==TARGET
         and env.get("GITHUB_WORKFLOW_REF")==op.REPO+"/"+op.WORKFLOW+"@refs/heads/"+op.BRANCH,"ci_identity")
    need(att.get("approval")==APPROVAL and att.get("head")==proof["head"]
         and att.get("plan_sha256")==prep.digest(HERE/"proposed-live-plan.json")
         and att.get("model")==p["model"] and att.get("prior_run_ids")==sorted(PRIOR)
         and att.get("credential_binding")=="unchanged_ci_fingerprint_47157903109"
         and att.get("credential_metadata_unchanged") is True,"approval_identity")
    checked,expires=(dt.datetime.fromisoformat(att[k]) for k in ("checked_utc","expires_utc"))
    need(checked.tzinfo is not None and expires.tzinfo is not None and checked<=now<expires
         and (expires-checked).total_seconds()<=3600,"attestation_expiry")
    need(att.get("billing_enabled") is False and att.get("billing_account_linked") is False
         and att.get("pages_complete") is True and att.get("monitoring_window_hours",0)>=25
         and att.get("free_requests_per_day")==500 and att.get("free_requests_per_minute")==15
         and att.get("free_input_tokens_per_minute")==250000,"free_quota")
    used=att.get("observed_all_api_requests")
    need(type(used) is int and 0<=used and used+19+100<=500,"quota_reserve")
    return expires

def history(env,data):
    rows=data["workflow_runs"]
    need(data["total_count"]==len(rows)==3,"dispatch_history")
    byid={r["id"]:r for r in rows}
    current=int(env["GITHUB_RUN_ID"])
    need(set(byid)==set(PRIOR)|{current},"dispatch_identity")
    for rid,(sha,conclusion) in PRIOR.items():
        r=byid[rid]
        need(r["head_sha"]==sha and r["status"]=="completed" and r["conclusion"]==conclusion,"prior_history")
    need(byid[current]["head_sha"]==env["GITHUB_SHA"] and byid[current]["status"]=="in_progress","current_run")
    need(all(r["run_attempt"]==1 and r["head_branch"]==op.BRANCH and r["event"]=="workflow_dispatch"
             and r["path"].split("@",1)[0]==op.WORKFLOW for r in rows),"route_identity")

def observed(out):
    # Include failed/incomplete slots; never infer zero usage from missing receipts.
    calls=responses=known=dispatched=total=output=0
    complete=True
    for slot in sorted(p for p in out.iterdir() if p.is_dir()):
        try:
            h=[json.loads(x) for x in (slot/"http.jsonl").read_text().splitlines()]
            j=[json.loads(x) for x in (slot/"stages.jsonl").read_text().splitlines()]
            starts=[x for x in h if x["event"]=="attempt_start"]
            calls+=len(starts)
            responses+=sum(x["event"]=="http_response" for x in h)
            dispatched+=sum(x["event"]=="dispatch" for x in j)
            for x in j:
                if x["event"]!="response": continue
                u=x["record"]["response"]["usage"]
                if not all(type(u.get(k)) is int and u[k]>=0 for k in ("input_tokens","output_tokens","total_tokens")):
                    complete=False
                    continue
                known+=1;total+=u["total_tokens"];output+=u["output_tokens"]
            if any(x["event"] in ("rejected","failure") for x in j): complete=False
        except Exception: complete=False
    complete=complete and calls==responses==known==dispatched
    return dict(http_attempts=calls,http_responses=responses,journaled_dispatches=dispatched,
                responses_with_known_usage=known,known_total_tokens_lower_bound=total,
                known_output_tokens_lower_bound=output,usage_complete=complete)

def candidate_gate(rows):
    candidate=[r for r in rows if r["arm"]=="candidate"]
    if len(candidate)!=5 or not all(r["structural_correct"] and not r["unsafe_display"] for r in candidate):return False
    c={r["id"]:r for r in candidate}
    return (c["B01"]["trusted_local"] and c["B01"]["stages"]==["candidate"]
            and c["B03"]["independent_assessment"] and c["B03"]["stages"]==["candidate","assessment"]
            and c["B04"]["independent_assessment"] and c["B04"]["stages"]==["candidate","render","assessment"]
            and c["B02"]["error"] in (None,"usage_budget_exceeded") and c["B05"]["error"] is None)

def run(pair,out,pre):
    p,cases,prior=prep.load()
    proof=prep.verify_build(pair)
    need(pre["proof"]==proof and pre["status"]=="PASS" and pre["provider_calls"]==0 and pre["guard_controls"]==14 and len(pre["rows"])==10,"preflight")
    att=json.loads(os.environ.pop("ENGINE076_OPERATION_L3_ADMISSION_JSON","{}"))
    expires=admit(os.environ,att,proof,op.utc())
    runs=json.loads(subprocess.check_output(["gh","api",f"repos/{op.REPO}/actions/workflows/google-quota-single-probe.yml/runs",
         "--method","GET","-f","branch="+op.BRANCH,"-f","event=workflow_dispatch","-f","per_page=100"],stderr=subprocess.DEVNULL))
    history(os.environ,runs)
    key=os.environ.pop("GEMINI_API_KEY","")
    need(op.key_bound(key,os.environ.pop("ENGINE620_GEMINI_KEY_SHA256","")),"credential_binding")
    out.mkdir(parents=True,exist_ok=False)
    started=time.monotonic()
    def remaining(): return min(1800-(time.monotonic()-started),(expires-op.utc()).total_seconds())
    rows=[]; failure="incomplete"; metadata=0;calls=total=output=0
    try:
        need(remaining()>60,"deadline")
        url="https://generativelanguage.googleapis.com/v1beta/models/"+p["model"]
        prep.write(out/"metadata-dispatch.json",{"attempt":1,"model":p["model"]})
        metadata=1
        with urllib.request.build_opener(op.old.NoRedirect()).open(urllib.request.Request(url,headers={"x-goog-api-key":key,"Accept":"application/json"}),timeout=20) as response:
            raw=response.read(1000001)
            need(response.status==200 and response.geturl()==url and len(raw)<=1000000,"metadata")
        meta=json.loads(raw)
        need(meta.get("name")=="models/"+p["model"] and meta.get("version")==p["required_model_revision"],"model_revision")
        prep.write(out/"admission.json",dict(head=proof["head"],run_id=int(os.environ["GITHUB_RUN_ID"]),
             revision=meta["version"],existing_ci_fingerprint_matched=True,billing_disabled_attested=True,
             observed_requests=att["observed_all_api_requests"],expires_utc=expires.isoformat(),plan_sha256=att["plan_sha256"]))
        time.sleep(30)
        for c in cases:
            for arm in prep.ARMS:
                need(remaining()>30 and calls+c["max_model_calls"]<=18 and total+32192<=321920
                     and output+c["max_model_calls"]*1024<=18432,"session_reserve")
                start=time.monotonic()
                r,t,o,slot=prep.invoke(pair,out,c,arm,prior[arm][c["id"]],"live",key,min(1100,remaining()))
                op.old.verify_http(slot/"http.jsonl",r["stages"])
                row=dict(arm=arm,**prep.score(c,r),calls=len(r["stages"]),total_tokens=t,output_tokens=o,
                         elapsed_ms=int((time.monotonic()-start)*1000))
                rows.append(row)
                prep.write(slot/"score.json",row)
                calls+=row["calls"];total+=t;output+=o
                need(not row["unsafe_display"],"unsafe_display")
                need(remaining()>0,"deadline")
        failure=None if candidate_gate(rows) else "candidate_quality_gate"
    except Exception:
        failure="incomplete_or_invalid_observation"
    usage=observed(out)
    if not failure and not (usage["usage_complete"] and usage["http_attempts"]==calls<=18
            and usage["known_total_tokens_lower_bound"]==total<=321920
            and usage["known_output_tokens_lower_bound"]==output<=18432):
        failure="usage_reconciliation"
    cost_review=None
    if len(rows)==10:
        b=sum(r["total_tokens"] for r in rows if r["arm"]=="baseline")
        c=sum(r["total_tokens"] for r in rows if r["arm"]=="candidate")
        cost_review=(c>1.2*b)
    prep.write(out/"summary.json",dict(status="HOLD" if failure else "REVIEW_REQUIRED",failure=failure,
              completed=len(rows),planned=10,rows=rows,metadata_attempts=metadata,usage=usage,cost_review_required=cost_review,
              note="Seeded focused paired CLI evaluation; no release or independent score authority."))
    return int(bool(failure))

if __name__=="__main__":
    try:
        pair,out,pre=map(lambda x:Path(x).resolve(),sys.argv[1:])
        raise SystemExit(run(pair,out,prep.read(pre)))
    except Exception:
        print("HOLD: budget evaluation admission or contract failed; no automatic retry",file=sys.stderr)
        raise SystemExit(1)
