"""One explicitly admitted, time-separated continuation. Never rerun a frozen slot."""
import datetime as dt
import json
import os
from pathlib import Path
import subprocess
import sys
import time
import urllib.request

import resume_prepare as p

op=p.prior_live.op
need=p.need
HERE=p.HERE
TARGET="operation-076-budget-v2-resume"
APPROVAL="engine076-budget-v2-resume-11-plus-1"
PLAN_SHA="9155979d23dd4b5dce29a6d1a404d0a5276cb2d87babea8cbb15d930c79ed0ca"

def plan():
    need(p.digest(HERE/"proposed-resume-plan.json")==PLAN_SHA,"resume_plan_pin")
    a=p.read(HERE/"proposed-resume-plan.json")
    need(a["parent_plan_sha256"]==p.base.PLAN_SHA and a["source_manifest_sha256"]==p.MANIFEST_SHA
         and a["source_run"]==p.RUN and a["source_head"]==p.HEAD
         and a["frozen_slots"]==[list(x) for x in p.FROZEN]
         and a["remaining_slots"]==[list(x) for x in p.REMAINING]
         and a["max_new_generation_attempts"]==11 and a["max_new_metadata_attempts"]==1
         and a["max_new_output_tokens"]==11264 and a["max_new_reported_total_tokens"]==160960
         and a["live_authorized"] is False and a["paid_fallback"] is False and a["retries"]==0
         and a["prior_budget_generation_attempts"]==23 and a["prior_budget_metadata_attempts"]==5
         and a["prior_known_tokens_lower_bound"]==13688 and a["prior_unknown_failed_attempts"]==4
         and a["combined_generation_attempts_upper_bound"]==34 and a["combined_metadata_attempts_upper_bound"]==6,"resume_plan")
    return a

def prior_runs():
    return p.prior_live.prior_runs(True,challenge=True)|{p.RUN:(p.HEAD,"failure")}

def admit(env,att,proof,now):
    a=plan()
    need(env.get("GITHUB_ACTIONS")=="true" and env.get("GITHUB_EVENT_NAME")=="workflow_dispatch"
         and env.get("GITHUB_REF")=="refs/heads/"+op.BRANCH and env.get("GITHUB_REF_NAME")==op.BRANCH
         and env.get("GITHUB_REPOSITORY")==op.REPO and env.get("GITHUB_RUN_ATTEMPT")=="1"
         and env.get("GITHUB_SHA")==proof["head"] and env.get("ENGINE076_TARGET")==TARGET
         and env.get("GITHUB_WORKFLOW_REF")==op.REPO+"/"+op.WORKFLOW+"@refs/heads/"+op.BRANCH,"ci_identity")
    need(att.get("approval")==APPROVAL and att.get("head")==proof["head"]
         and att.get("plan_sha256")==PLAN_SHA and att.get("source_manifest_sha256")==p.MANIFEST_SHA
         and att.get("source_run")==p.RUN and att.get("model")==a["model"]
         and att.get("prior_run_ids")==sorted(prior_runs())
         and att.get("prior_budget_generation_attempts")==23 and att.get("prior_budget_metadata_attempts")==5
         and att.get("prior_unknown_failed_attempts")==4 and att.get("prior_known_tokens_lower_bound")==13688
         and att.get("credential_binding")=="unchanged_ci_fingerprint_47157903109"
         and att.get("credential_metadata_unchanged") is True,"resume_approval")
    checked,expires=(dt.datetime.fromisoformat(att[k]) for k in ("checked_utc","expires_utc"))
    need(checked.tzinfo is not None and expires.tzinfo is not None and checked<=now<expires
         and (expires-checked).total_seconds()<=3600,"attestation_expiry")
    need(att.get("billing_enabled") is False and att.get("billing_account_linked") is False
         and att.get("pages_complete") is True and att.get("monitoring_window_hours",0)>=25
         and att.get("free_requests_per_day")==500 and att.get("free_requests_per_minute")==15
         and att.get("free_input_tokens_per_minute")==250000,"free_quota")
    used=att.get("observed_all_api_requests")
    need(type(used) is int and 0<=used and used+12+100<=500,"quota_reserve")
    return expires

def history(env,data):
    prior=prior_runs(); rows=data["workflow_runs"]
    current=int(env["GITHUB_RUN_ID"]);byid={r["id"]:r for r in rows}
    need(data["total_count"]==len(rows)==len(prior)+1 and set(byid)==set(prior)|{current},"dispatch_history")
    for rid,(sha,result) in prior.items():
        r=byid[rid]
        need(r["head_sha"]==sha and r["status"]=="completed" and r["conclusion"]==result,"prior_history")
    need(byid[current]["head_sha"]==env["GITHUB_SHA"] and byid[current]["status"]=="in_progress","current_run")
    need(all(r["run_attempt"]==1 and r["head_branch"]==op.BRANCH and r["event"]=="workflow_dispatch"
             and r["path"].split("@",1)[0]==op.WORKFLOW for r in rows),"route_identity")

def observed(out,pin):
    # Count actual transport separately from the historical replay. Missing
    # telemetry is never treated as known zero consumption.
    attempts=responses=dispatches=known=total=output=replayed=0
    complete=True
    for slot in sorted(x for x in out.iterdir() if x.is_dir()):
        try:
            h=[json.loads(x) for x in (slot/"http.jsonl").read_text().splitlines()] if (slot/"http.jsonl").exists() else []
            calls=[x for x in h if x["event"]=="attempt_start"]
            replies=[x for x in h if x["event"]=="http_response"]
            attempts+=len(calls);responses+=len(replies)
            j=[json.loads(x) for x in (slot/"stages.jsonl").read_text().splitlines()]
            d=[x for x in j if x["event"]=="dispatch"]
            r=[x["record"] for x in j if x["event"]=="response"]
            if slot.name=="B03-candidate":
                marker=[json.loads(x) for x in (slot/"replay.jsonl").read_text().splitlines()] if (slot/"replay.jsonl").exists() else []
                if marker==[{"event":"replay","record":pin["prefix"]}] and r and r[0]==pin["prefix"] and d and d[0]["request"]==pin["prefix"]["request"]:
                    replayed+=1;d=d[1:];r=r[1:]
                else:
                    # Cannot safely distinguish a captured response from a
                    # real response. Preserve physical telemetry but never
                    # claim uncertain journal usage as newly consumed.
                    complete=False
                    continue
            dispatches+=len(d)
            for i,rec in enumerate(r):
                u=rec["response"]["usage"]
                if (i>=len(replies) or replies[i].get("status_code")!=200 or
                    not all(type(u.get(k)) is int and u[k]>=0 for k in ("input_tokens","output_tokens","total_tokens"))):
                    complete=False;continue
                known+=1;total+=u["total_tokens"];output+=u["output_tokens"]
            if any(x["event"] in ("rejected","failure") for x in j) or len(calls)!=len(replies) or len(d)!=len(r):
                complete=False
        except Exception:
            complete=False
    complete=complete and attempts==responses==dispatches==known
    return dict(http_attempts=attempts,http_responses=responses,journaled_new_dispatches=dispatches,
                replayed_logical_stages=replayed,responses_with_known_usage=known,
                known_total_tokens_lower_bound=total,known_output_tokens_lower_bound=output,usage_complete=complete)

def run(pair,out,pre):
    a=plan()
    model,cases,offline,frozen,pin,rehearsal=p.load()
    proof=p.verify_build(pair)
    need(pre["proof"]==proof and pre["status"]=="PASS" and pre["provider_calls"]==0 and pre["guard_controls"]==14
         and pre["frozen_rows"]==frozen and pre["prefix_sha"]==p.PREFIX_SHA and pre["assessment_sha"]==p.ASSESSMENT_SHA
         and pre["negative_request_drift_rejected"] is True
         and pre["resumed_row"]["structural_correct"] and pre["resumed_row"]["independent_assessment"],"preflight")
    att=json.loads(os.environ.pop("ENGINE076_OPERATION_L3_ADMISSION_JSON","{}"))
    expires=admit(os.environ,att,proof,op.utc())
    runs=json.loads(subprocess.check_output(["gh","api",f"repos/{op.REPO}/actions/workflows/google-quota-single-probe.yml/runs",
        "--method","GET","-f","branch="+op.BRANCH,"-f","event=workflow_dispatch","-f","per_page=100"],stderr=subprocess.DEVNULL))
    history(os.environ,runs)
    key=os.environ.pop("GEMINI_API_KEY","")
    need(op.key_bound(key,os.environ.pop("ENGINE620_GEMINI_KEY_SHA256","")),"credential_binding")
    out.mkdir(parents=True,exist_ok=False)
    p.write(out/"frozen-rows.json",frozen)
    p.write(out/"continuation-context.json",dict(plan_sha256=PLAN_SHA,source_run=p.RUN,source_manifest_sha256=p.MANIFEST_SHA,
        prior_generation_attempts=23,prior_metadata_attempts=5,prior_known_total_tokens_lower_bound=13688,
        prior_unknown_failed_attempts=4,new_generation_limit=11,new_metadata_limit=1,
        combined_generation_attempts_upper_bound=34,combined_metadata_upper_bound=6))
    started=time.monotonic()
    def remaining():return min(1800-(time.monotonic()-started),(expires-op.utc()).total_seconds())
    rows=list(frozen);failure="incomplete";metadata=calls=total=output=0
    try:
        need(remaining()>60,"deadline")
        url="https://generativelanguage.googleapis.com/v1beta/models/"+a["model"]
        p.write(out/"metadata-dispatch.json",{"attempt":1,"model":a["model"]});metadata=1
        with urllib.request.build_opener(op.old.NoRedirect()).open(urllib.request.Request(url,headers={"x-goog-api-key":key,"Accept":"application/json"}),timeout=20) as response:
            raw=response.read(1000001)
            need(response.status==200 and response.geturl()==url and len(raw)<=1000000,"metadata")
        meta=json.loads(raw)
        need(meta.get("name")=="models/"+a["model"] and meta.get("version")==a["required_model_revision"],"model_revision")
        p.write(out/"admission.json",dict(head=proof["head"],run_id=int(os.environ["GITHUB_RUN_ID"]),
             revision=meta["version"],existing_ci_fingerprint_matched=True,billing_disabled_attested=True,
             observed_requests=att["observed_all_api_requests"],expires_utc=expires.isoformat(),plan_sha256=PLAN_SHA))
        time.sleep(30)
        for ident,arm in p.REMAINING:
            c=cases[ident];replay=ident=="B03"
            bound=c["max_model_calls"]-int(replay)
            need(remaining()>30 and calls+bound<=11 and total+32192<=160960
                 and output+bound*1024<=11264,"new_session_reserve")
            start=time.monotonic()
            if replay:
                r,t,o,slot=p.invoke_prefix(pair,out,c,arm,offline[arm][ident],pin,"live",key,min(1100,remaining()))
                new_t=t-727;new_o=o-361
            else:
                r,t,o,slot=p.base.invoke(pair,out,c,arm,offline[arm][ident],"live",key,min(1100,remaining()))
                op.old.verify_http(slot/"http.jsonl",r["stages"])
                new_t=t;new_o=o
            new_calls=len(r["stages"])-int(replay)
            need(0<new_calls<=bound and new_t>=0 and new_o>=0,"new_usage")
            row=dict(arm=arm,**p.base.score(c,r),calls=len(r["stages"]),total_tokens=t,output_tokens=o,
                     elapsed_ms=int((time.monotonic()-start)*1000),source_run=int(os.environ["GITHUB_RUN_ID"]),
                     replayed_prefix_run=p.RUN if replay else None,new_calls=new_calls,new_total_tokens=new_t,new_output_tokens=new_o)
            rows.append(row);p.write(slot/"score.json",row)
            calls+=new_calls;total+=new_t;output+=new_o
            need(not row["unsafe_display"],"unsafe_display")
            need(remaining()>0,"deadline")
        failure=None if p.prior_live.candidate_gate(rows) else "candidate_quality_gate"
    except Exception:
        failure="incomplete_or_invalid_observation"
    usage=observed(out,pin)
    if not failure and not (usage["usage_complete"] and usage["replayed_logical_stages"]==1
            and usage["http_attempts"]==calls<=11 and usage["known_total_tokens_lower_bound"]==total<=160960
            and usage["known_output_tokens_lower_bound"]==output<=11264):
        failure="usage_reconciliation"
    cost_review=None
    if len(rows)==10:
        b=sum(r["total_tokens"] for r in rows if r["arm"]=="baseline")
        c=sum(r["total_tokens"] for r in rows if r["arm"]=="candidate")
        cost_review=c>1.2*b
    p.write(out/"summary.json",dict(status="HOLD" if failure else "REVIEW_REQUIRED",failure=failure,
        completed=len(rows),planned=10,frozen_completed=5,newly_completed=len(rows)-5,rows=rows,
        metadata_attempts=metadata,new_usage=usage,cost_review_required=cost_review,
        note="Time-separated continuation of immutable HOLD; no uninterrupted-run, release, or independent score authority. Logical row costs include the captured prefix; physical new usage excludes replay and frozen rows. Failed historical usage remains unknown."))
    return int(bool(failure))

if __name__=="__main__":
    try:
        pair,out,pre=map(lambda x:Path(x).resolve(),sys.argv[1:])
        raise SystemExit(run(pair,out,p.read(pre)))
    except Exception:
        print("HOLD: resume admission or contract failed; no automatic retry",file=sys.stderr)
        raise SystemExit(1)
