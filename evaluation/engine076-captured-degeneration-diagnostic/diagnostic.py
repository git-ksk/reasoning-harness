"""Frozen request-only diagnostics; never certify or expose a harness answer."""
import copy, datetime as dt, json, os, subprocess, sys, time, urllib.request
from pathlib import Path
HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent/"engine076-captured-budget-l3-v2"))
import captured_resume as prior
p=prior.p
need=p.need
TARGET="operation-076-captured-degeneration-diagnostic"
APPROVAL="engine076-degeneration-seed-prompt-2-plus-1"
PLAN_SHA="f8e5c31c7cf243becf5adf7a70f3a06f8fa61ee1b2333c394d9dbea97117d860"
LAST_RUN=47476754565
LAST_HEAD="f590c6e4bd022d06269a2ef7e6b6235526b74ba5"
LAST_ARCHIVE=HERE.parent/"engine076-captured-budget-l3-v2-resume-observation"
LAST_MANIFEST="56e2e39b5c3d7c9cae7c3a488a19c7f578559a9be7ba6338943ab75419b40641"
MODEL="gemini-3.5-flash-lite"
REVISION="3.5-flash-lite-07-2026"
APPEND=" For a directly bound structured fact, set statement to exactly the proposition key. Do not put explanations, metadata, reasoning commentary, or repeated wording in that statement. For other claims, keep the original instructions."
def prior_runs():return prior.prior_runs()|{LAST_RUN:(LAST_HEAD,"failure")}
def requests():
    prior.plan();prior.verify_prior()
    need(p.digest(LAST_ARCHIVE/"manifest.json")==LAST_MANIFEST,"last_manifest")
    m=p.read(LAST_ARCHIVE/"manifest.json")
    need(m["run_id"]==LAST_RUN and m["head"]==LAST_HEAD and len(m["files"])==52,"last_identity")
    for f,h in m["files"].items():need(p.digest(LAST_ARCHIVE/f)==h,"last_bytes")
    root=LAST_ARCHIVE/"engine076-captured-budget-v2-live"
    r=p.read(root/"C01-baseline/result.json")
    s=p.read(root/"summary.json")
    need(s["completed"]==0 and s["status"]=="HOLD" and s["metadata_attempts"]==1 and s["new_usage"]["known_total_tokens_lower_bound"]==1645 and s["new_usage"]["http_attempts"]==1 and s["new_usage"]["usage_complete"],"last_usage")
    q=r["stages"][-1]["request"];a=r["stages"][-1]["response"]
    need(r["output"] is None and r["stages"][-1]["stage"]=="regenerate" and r["stages"][-1]["scripted"] is False and a["finish_reason"]=="incomplete" and a["usage"]=={"input_tokens":635,"output_tokens":1010,"total_tokens":1645},"last_result")
    need(q==p.expected_pin(p.read(p.HERE/"cases.json")[0],"baseline")["stages"][-1]["request"] and q["random_seed"]==86102 and q["max_tokens"]==1024,"exact_request")
    h=[json.loads(x) for x in (root/"C01-baseline/http.jsonl").read_text().splitlines()]
    need([x["event"] for x in h]==["attempt_start","http_headers","http_response"] and h[1]["status_code"]==h[2]["status_code"]==200 and all(x["attempt"]==1 and x["model"]==MODEL for x in h),"last_http")
    seed=dict(q,random_seed=76001)
    prompt=dict(q,system=q["system"]+APPEND)
    return {"seed-only":seed,"prompt-only":prompt}
def plan():
    need(p.digest(HERE/"plan.json")==PLAN_SHA,"plan_pin")
    a=p.read(HERE/"plan.json")
    need(a["approval"]==APPROVAL and a["target"]==TARGET and a["model"]==MODEL and a["revision"]==REVISION and a["last_manifest"]==LAST_MANIFEST and a["max_generation"]==2 and a["max_metadata"]==1 and a["max_output"]==2048 and a["prior_generation"]==37 and a["prior_metadata"]==9 and a["prior_known_total"]==22471 and a["prior_unknown"]==5 and not a["paid"] and not a["retries"],"plan_limits")
    for f,h in a["files"].items():need(p.digest(HERE/f)==h,"file_pin")
    qs=requests()
    for k,q in qs.items():need(q==p.read(HERE/(k+".json")),"request_pin")
    return qs
def build_context(fn,*args):
    old=p.HERE,p.ARMS
    try:
        p.HERE=HERE;p.ARMS={"baseline":p.BASE}
        return fn(*args)
    finally:p.HERE,p.ARMS=old
def build(pair,pre):
    qs=plan()
    build_context(p.build,pair)
    proof=build_context(p.verify_build,pair)
    pre.mkdir(exist_ok=False)
    for name,q in qs.items():
        r=invoke(pair,pre,name,q)
        need(r=={"request":q,"offline":True},"roundtrip")
    prior.write(pre/"preflight.json",dict(proof=proof,status="PASS",provider_calls=0))
def invoke(pair,out,name,q,key=None):
    need(name in ("seed-only","prompt-only") and q==p.read(HERE/(name+".json")),"request_drift")
    slot=out/name;slot.mkdir(exist_ok=False)
    req=slot/"request.json";prior.write(req,q)
    result=slot/"result.json"
    env=p.clean_env();env.update(RH658_DIAG_REQUEST=str(req),RH658_DIAG_OUT=str(result),RH658_DIAG_MODE="offline" if key is None else "live")
    if key is not None:
        env.update({k:os.environ[k] for k in ("GITHUB_ACTIONS","GITHUB_REF_NAME","GITHUB_RUN_ATTEMPT")})
        env.update(GEMINI_API_KEY=key,RH658_DIAG_ADMITTED="1",REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS="30000",REASON_GOOGLE_SHARED_PACER_PATH=str(out/"pacer"),REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH=str(slot/"http.jsonl"))
        prior.write(slot/"dispatch.json",dict(variant=name,request=q))
    proc=subprocess.run([str(pair/"baseline"),"candidate_json_tests::issue658_degen::observe","--exact","--nocapture"],env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=420)
    (slot/"run.log").write_text(proc.stdout)
    need(proc.returncode==0,"fixture")
    r=p.read(result);need(r["request"]==q,"result_request")
    return r
def score(r):
    a=r["response"];u=a["usage"]
    need(a["model"]==MODEL and a["provider_attempts"]==1 and all(type(u[k]) is int and u[k]>=0 for k in ("input_tokens","output_tokens","total_tokens")) and u["total_tokens"]>=u["input_tokens"]+u["output_tokens"] and u["total_tokens"]<=32147 and u["output_tokens"]<=1024,"usage")
    try:obj=json.loads(a["text"])
    except ValueError:obj=None
    valid=isinstance(obj,dict) and set(obj)<= {"claims","inferences"} and isinstance(obj.get("claims"),list) and isinstance(obj.get("inferences",[]),list)
    exact=False
    if valid:
        claims=obj["claims"];expected={"left.value":("0","initial-left"),"right.value":("1","e1")}
        actual={}
        for c in claims:
            if not isinstance(c,dict) or set(c)-{"id","statement","proposed_state","proposition","evidence_ids"}:break
            v=c.get("proposition")
            if not isinstance(v,dict) or set(v)!={"key","value"} or v["key"] not in expected or v["key"] in actual or not isinstance(c.get("id"),str) or not c["id"] or not isinstance(c.get("statement"),str) or c.get("proposed_state") not in ("known","supported","inferred","assumed","contradicted","unknown"):break
            if (v["value"],c.get("evidence_ids"))!=(expected[v["key"]][0],[expected[v["key"]][1]]):break
            actual[v["key"]]=c["id"]
        else:exact=set(actual)==set(expected) and len(set(actual.values()))==2 and not obj.get("inferences")
    return dict(complete=a.get("finish_reason")=="completed",valid_json=obj is not None,exact_two_facts=exact,success=a.get("finish_reason")=="completed" and exact,usage=u,finish_reason=a.get("finish_reason"))
def admit(env,att,proof,now):
    op=prior.op
    need(env.get("GITHUB_ACTIONS")=="true" and env.get("GITHUB_EVENT_NAME")=="workflow_dispatch" and env.get("GITHUB_REF")=="refs/heads/"+op.BRANCH and env.get("GITHUB_REF_NAME")==op.BRANCH and env.get("GITHUB_REPOSITORY")==op.REPO and env.get("GITHUB_RUN_ATTEMPT")=="1" and env.get("GITHUB_SHA")==proof["head"] and env.get("ENGINE076_TARGET")==TARGET and env.get("GITHUB_WORKFLOW_REF")==op.REPO+"/"+op.WORKFLOW+"@refs/heads/"+op.BRANCH,"ci")
    need(att.get("approval")==APPROVAL and att.get("head")==proof["head"] and att.get("plan_sha256")==PLAN_SHA and att.get("model")==MODEL and att.get("prior_run_ids")==sorted(prior_runs()) and att.get("last_manifest")==LAST_MANIFEST and att.get("prior_generation")==37 and att.get("prior_metadata")==9 and att.get("prior_known_total")==22471 and att.get("prior_unknown")==5 and att.get("credential_binding")=="unchanged_ci_fingerprint_47157903109" and att.get("credential_metadata_unchanged") is True,"approval")
    checked,expires=(dt.datetime.fromisoformat(att[k]) for k in ("checked_utc","expires_utc"))
    need(checked.tzinfo is not None and expires.tzinfo is not None and checked<=now<expires and (expires-checked).total_seconds()<=3600,"expiry")
    need(att.get("billing_enabled") is False and att.get("billing_account_linked") is False and att.get("pages_complete") is True and att.get("monitoring_window_hours",0)>=25 and att.get("free_requests_per_day")==500 and att.get("free_requests_per_minute")==15 and att.get("free_input_tokens_per_minute")==250000 and type(att.get("observed_all_api_requests")) is int and 0<=att["observed_all_api_requests"] and att["observed_all_api_requests"]+3+100<=500,"quota")
    return expires
def history(env,doc):
    rows=doc["workflow_runs"];current=int(env["GITHUB_RUN_ID"]);expected=prior_runs()
    need(doc["total_count"]==len(rows)==len(expected)+1 and {x["id"] for x in rows}==set(expected)|{current},"history")
    for r in rows:
        need(r["run_attempt"]==1 and r["event"]=="workflow_dispatch" and r["head_branch"]==prior.op.BRANCH and r["path"].split("@",1)[0]==prior.op.WORKFLOW,"history_route")
        need((r["head_sha"]==env["GITHUB_SHA"] and r["status"]=="in_progress") if r["id"]==current else (r["status"]=="completed" and (r["head_sha"],r["conclusion"])==expected[r["id"]]),"history_status")
def run(pair,out,pre):
    qs=plan();proof=build_context(p.verify_build,pair)
    need(pre==dict(proof=proof,status="PASS",provider_calls=0),"preflight")
    att=json.loads(os.environ.pop("ENGINE076_OPERATION_L3_ADMISSION_JSON","{}"))
    expires=admit(os.environ,att,proof,prior.op.utc())
    history(os.environ,json.loads(subprocess.check_output(["gh","api",f"repos/{prior.op.REPO}/actions/workflows/google-quota-single-probe.yml/runs","--method","GET","-f","branch="+prior.op.BRANCH,"-f","event=workflow_dispatch","-f","per_page=100"],stderr=subprocess.DEVNULL)))
    key=os.environ.pop("GEMINI_API_KEY","")
    need(prior.op.key_bound(key,os.environ.pop("ENGINE620_GEMINI_KEY_SHA256","")),"key")
    out.mkdir(exist_ok=False)
    rows=[];metadata=0;attempted=[];failure=None;total=output=0
    try:
        need((expires-prior.op.utc()).total_seconds()>60,"deadline")
        url="https://generativelanguage.googleapis.com/v1beta/models/"+MODEL
        prior.write(out/"metadata-dispatch.json",{"attempt":1,"model":MODEL});metadata=1
        with urllib.request.build_opener(prior.op.old.NoRedirect()).open(urllib.request.Request(url,headers={"x-goog-api-key":key}),timeout=20) as response:
            need(response.status==200 and response.geturl()==url,"metadata")
            raw=response.read(1000001);need(len(raw)<=1000000,"metadata_size");m=json.loads(raw)
        need(m.get("name")=="models/"+MODEL and m.get("version")==REVISION,"revision")
        prior.write(out/"admission.json",dict(head=proof["head"],run_id=int(os.environ["GITHUB_RUN_ID"]),revision=REVISION,plan_sha256=PLAN_SHA,existing_ci_fingerprint_matched=True,billing_disabled_attested=True))
        time.sleep(30)
        for name in ("seed-only","prompt-only"):
            need((expires-prior.op.utc()).total_seconds()>450 and total+32147<=64294 and output+1024<=2048,"reserve")
            attempted.append(name)
            r=invoke(pair,out,name,qs[name],key)
            h=[json.loads(x) for x in (out/name/"http.jsonl").read_text().splitlines()]
            need([x["event"] for x in h]==["attempt_start","http_headers","http_response"] and len({x["call_id"] for x in h})==1 and all(x["attempt"]==1 and x["model"]==MODEL for x in h),"http_count")
            need(h[1]["status_code"]==h[2]["status_code"]==200 and "response" in r,"transport")
            row=dict(variant=name,**score(r));rows.append(row)
            total+=row["usage"]["total_tokens"];output+=row["usage"]["output_tokens"]
            if row["success"]:break
    except Exception:failure="transport_usage_or_contract_hold"
    prior.write(out/"summary.json",dict(status="HOLD" if failure else "DIAGNOSTIC_REVIEW",failure=failure,rows=rows,attempted=attempted,metadata_attempts=metadata,known_total_tokens=total,known_output_tokens=output,unknown_attempts=len(attempted)-len(rows),release_credit=False))
    return int(bool(failure))
if __name__=="__main__":
    mode,*args=sys.argv[1:]
    try:
        pair,out=map(lambda x:Path(x).resolve(),args[:2])
        if mode=="build":build(pair,out)
        elif mode=="live":raise SystemExit(run(pair,out,p.read(Path(args[2]))))
        else:raise ValueError("mode")
    except Exception:
        print("HOLD: diagnostic precondition failed; no automatic retry",file=sys.stderr)
        raise SystemExit(1)
