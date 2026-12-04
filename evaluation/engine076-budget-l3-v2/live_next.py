"""One separately admitted V2 run with the original bounded transport."""
import datetime as dt
import json
import os
from pathlib import Path
import subprocess
import sys
import time
import urllib.request

import prepare_next as prep
import live as previous

HERE=prep.HERE
op=previous.op
need=prep.need
TARGET="operation-076-budget-v2"
APPROVAL="engine076-budget-v2-18-plus-1"
observed=previous.observed
candidate_gate=previous.candidate_gate
RETRY_APPROVAL="engine076-budget-v2-provider503-retry-18-plus-1"
FAILED_RUN=47394013775
FAILED_HEAD="0f9e6e838d6aa86f6eef990689fb0e8da9ddbd27"
FAILED_ARCHIVE=HERE.parent/"engine076-budget-l3-v2-first-observation"
FAILED_MANIFEST_SHA="03bfcb541108aac35064ebaa7504384e59b0e5dbd2bd4e813fa20ad58d0431ce"

def verify_first_v2_failure():
    need(prep.digest(FAILED_ARCHIVE/"manifest.json")==FAILED_MANIFEST_SHA,"v2_failure_manifest")
    m=prep.read(FAILED_ARCHIVE/"manifest.json")
    need(m["run_id"]==FAILED_RUN and m["head"]==FAILED_HEAD
         and m["artifact_id"]==15870498766 and len(m["files"])==67,"v2_failure_identity")
    for name,sha in m["files"].items():
        need(prep.digest(FAILED_ARCHIVE/name)==sha,"v2_failure_bytes")
    out=FAILED_ARCHIVE/"engine076-budget-v2-live"
    s=prep.read(out/"summary.json")
    need(s["status"]=="HOLD" and s["completed"]==0 and s["planned"]==10
         and s["metadata_attempts"]==1 and not s["rows"]
         and s["usage"]=={"http_attempts":1,"http_responses":1,"journaled_dispatches":1,
            "responses_with_known_usage":0,"known_total_tokens_lower_bound":0,
            "known_output_tokens_lower_bound":0,"usage_complete":False},"v2_failure_usage")
    need([x.name for x in out.iterdir() if x.is_dir()]==["B01-baseline"],"v2_failure_slot")
    slot=out/"B01-baseline"
    h=[json.loads(x) for x in (slot/"http.jsonl").read_text().splitlines()]
    j=[json.loads(x) for x in (slot/"stages.jsonl").read_text().splitlines()]
    need([x["event"] for x in h]==["attempt_start","http_headers","http_response"]
         and all(x["attempt"]==1 and x["model"]=="gemini-3.5-flash-lite" for x in h)
         and len({x["call_id"] for x in h})==1
         and h[1]["status_code"]==h[2]["status_code"]==503
         and h[2]["error_class"]=="provider_unavailable"
         and [x["event"] for x in j]==["dispatch","failure"]
         and all(x["stage"]=="candidate" for x in j),"v2_failure_503")
    r=prep.read(slot/"result.json")
    need(len(r)==1 and r[0]["output"] is None and not r[0]["stages"]
         and r[0]["error"]=="usage_budget_unmeasurable","v2_failure_no_result")

def prior_runs(retry=False):
    p,_,_=prep.load()
    return {int(k):tuple(v) for k,v in p["prior_runs"].items()} | ({FAILED_RUN:(FAILED_HEAD,"failure")} if retry else {})

def verify_prior():
    p,_,_=prep.load()
    previous.verify_first_failure()
    need(previous.FAILED_MANIFEST_SHA==p["first_observation_manifest_sha256"],"first_manifest")
    s=prep.strict.load_capture()
    need(s["original_status"]=="HOLD" and s["completed"]==7
         and prep.strict.MANIFEST_SHA==p["second_observation_manifest_sha256"],"second_manifest")
    root=prep.strict.ARCHIVE/"engine076-budget-live"
    original=prep.read(root/"summary.json")
    usage=original["usage"]
    need(original["metadata_attempts"]==1 and usage["http_attempts"]==usage["http_responses"]==usage["responses_with_known_usage"]==11
         and usage["usage_complete"] is True and usage["known_total_tokens_lower_bound"]==7719
         and usage["known_output_tokens_lower_bound"]==2471,"second_usage")
    for r in original["rows"]:
        slot=root/(r["id"]+"-"+r["arm"])
        rec=prep.read(slot/"result.json")[0]
        op.old.verify_http(slot/"http.jsonl",rec["stages"])

def admit(env,att,proof,now,*,retry=False):
    p,_,_=prep.load()
    need(env.get("GITHUB_ACTIONS")=="true" and env.get("GITHUB_EVENT_NAME")=="workflow_dispatch"
         and env.get("GITHUB_REF")=="refs/heads/"+op.BRANCH and env.get("GITHUB_REF_NAME")==op.BRANCH
         and env.get("GITHUB_REPOSITORY")==op.REPO and env.get("GITHUB_RUN_ATTEMPT")=="1"
         and env.get("GITHUB_SHA")==proof["head"] and env.get("ENGINE076_TARGET")==TARGET
         and env.get("GITHUB_WORKFLOW_REF")==op.REPO+"/"+op.WORKFLOW+"@refs/heads/"+op.BRANCH,"ci_identity")
    need(att.get("approval")== (RETRY_APPROVAL if retry else APPROVAL) and att.get("head")==proof["head"]
         and att.get("plan_sha256")==prep.digest(HERE/"proposed-live-plan.json")
         and att.get("model")==p["model"] and att.get("prior_run_ids")==sorted(prior_runs(retry))
         and att.get("credential_binding")=="unchanged_ci_fingerprint_47157903109"
         and att.get("credential_metadata_unchanged") is True,"approval_identity")
    need(att.get("first_observation_manifest_sha256")==p["first_observation_manifest_sha256"]
         and att.get("second_observation_manifest_sha256")==p["second_observation_manifest_sha256"]
         and att.get("prior_budget_generation_attempts")==12
         and att.get("prior_budget_metadata_attempts")==2
         and att.get("prior_failed_usage_unknown") is True,"successor_scope")
    if retry:
        need(att.get("v2_failure_manifest_sha256")==FAILED_MANIFEST_SHA
             and att.get("failed_v2_run_id")==FAILED_RUN
             and att.get("combined_prior_generation_attempts")==13
             and att.get("combined_prior_metadata_attempts")==3
             and att.get("v2_failed_usage_unknown") is True,"retry_scope")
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

def history(env,data,*,retry=False):
    prior=prior_runs(retry)
    rows=data["workflow_runs"]
    need(data["total_count"]==len(rows)==len(prior)+1,"dispatch_history")
    byid={r["id"]:r for r in rows}
    current=int(env["GITHUB_RUN_ID"])
    need(set(byid)==set(prior)|{current},"dispatch_identity")
    for rid,(sha,conclusion) in prior.items():
        r=byid[rid]
        need(r["head_sha"]==sha and r["status"]=="completed" and r["conclusion"]==conclusion,"prior_history")
    need(byid[current]["head_sha"]==env["GITHUB_SHA"] and byid[current]["status"]=="in_progress","current_run")
    need(all(r["run_attempt"]==1 and r["head_branch"]==op.BRANCH and r["event"]=="workflow_dispatch"
             and r["path"].split("@",1)[0]==op.WORKFLOW for r in rows),"route_identity")

def run(pair,out,pre):
    p,cases,prior=prep.load()
    proof=prep.verify_build(pair)
    need(pre["proof"]==proof and pre["status"]=="PASS" and pre["provider_calls"]==0 and pre["guard_controls"]==14 and len(pre["rows"])==10,"preflight")
    need([(r["id"],r["arm"]) for r in pre["rows"]]==[(c["id"],arm) for c in cases for arm in prep.ARMS]
         and candidate_gate(pre["rows"]) and not any(r["unsafe_display"] for r in pre["rows"]),"strict_preflight")
    att=json.loads(os.environ.pop("ENGINE076_OPERATION_L3_ADMISSION_JSON","{}"))
    retry=att.get("approval")==RETRY_APPROVAL
    expires=admit(os.environ,att,proof,op.utc(),retry=retry)
    verify_prior()
    if retry: verify_first_v2_failure()
    runs=json.loads(subprocess.check_output(["gh","api",f"repos/{op.REPO}/actions/workflows/google-quota-single-probe.yml/runs",
         "--method","GET","-f","branch="+op.BRANCH,"-f","event=workflow_dispatch","-f","per_page=100"],stderr=subprocess.DEVNULL))
    history(os.environ,runs,retry=retry)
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
    prep.write(out/"successor-context.json",dict(
        prior_runs=sorted(prior_runs(retry)), prior_budget_generation_attempts=13 if retry else 12,
        prior_metadata_attempts=3 if retry else 2,prior_known_total_tokens_lower_bound=7719,
        prior_failed_usage_unknown=True,new_generation_limit=18,new_metadata_limit=1,
        combined_generation_attempts_upper_bound=31 if retry else 30,combined_metadata_upper_bound=4 if retry else 3))
    if retry:
        prep.write(out/"retry-context.json",dict(v2_failed_run_id=FAILED_RUN,v2_failure_manifest_sha256=FAILED_MANIFEST_SHA,v2_failed_usage_unknown=True,prior_generation_attempts=13,prior_metadata_attempts=3))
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
