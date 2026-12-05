"""Prospective schema-only diagnostic; no production acceptance or exposed answer."""
import copy, datetime as dt, json, os, subprocess, sys, time, urllib.request
from pathlib import Path
import diagnostic as old
HERE=old.HERE;p=old.p;prior=old.prior;need=p.need
TARGET=old.TARGET
APPROVAL="engine076-schema-binding-diagnostic-2-plus-1"
PLAN_SHA="636bc274cbd1f7221c60c0350549eb9603cf469d38b24a1eccc6c19f40b6ef95"
LAST_RUN=47479452175
LAST_HEAD="4164a85b26b036799decba47699cf33eb8007073"
LAST_MANIFEST="a0076fa6e241d800fce8688d1a770be431b970d044c9d07a64531dae8c489b7e"
ARCHIVE=HERE.parent/"engine076-captured-degeneration-diagnostic-observation"
MODEL=old.MODEL;REVISION=old.REVISION
MAX_STATEMENT=256
STATES=["known","supported","inferred","assumed","contradicted","unknown"]
ORDER=["structured","mixed"]
# No model-side maxLength: officially ignored by constrained decoding.
# Enumerate statement labels ONLY in the direct-fact branch; never enumerate
# the correct fact values or force a true/supported verdict.
def schema_for(source,keys,ids):
    s=copy.deepcopy(source)
    defs=s["$defs"]
    base=defs["ModelCandidateClaim"]
    base["required"]=["id","statement","proposed_state","proposition","evidence_ids"]
    props=base["properties"]
    props["evidence_ids"].pop("default",None)
    props["evidence_ids"]["items"]={"type":"string","enum":ids}
    props["statement"]["description"]="One brief claim, not reasoning commentary. For a direct structured fact use its exact key."
    bound=copy.deepcopy(base)
    b=bound["properties"]
    b["statement"]={"type":"string","enum":keys}
    b["proposition"]={"type":"object","additionalProperties":False,"properties":{"key":{"type":"string","enum":keys},"value":{"type":"string"}},"required":["key","value"]}
    b["evidence_ids"]["minItems"]=1
    # Permit any proposed state for bound facts, including contradictions.
    # The unbound branch represents text-only claims with explicit null.
    unbound=copy.deepcopy(base)
    unbound["properties"]["proposition"]={"type":"null"}
    # Unknown/assumed/inferred/contradicted typed hypotheses can lack evidence.
    # Keep keys/values unrestricted here; no invented evidence IDs.
    uncertain=copy.deepcopy(base)
    uncertain["properties"]["proposed_state"]={"type":"string","enum":STATES[2:]}
    uncertain["properties"]["proposition"]={"$ref":"#/$defs/ModelCandidateProposition"}
    # Unbound supported/known and uncertain typed hypotheses remain proposals,
    # never trusted receipts. This narrow schema is NOT a general replacement
    # for the production candidate schema.
    defs["DirectBoundClaim"]=bound
    defs["UnboundClaim"]=unbound
    defs["UncertainTypedClaim"]=uncertain
    defs["ModelCandidateClaim"]={"anyOf":[{"$ref":"#/$defs/DirectBoundClaim"},{"$ref":"#/$defs/UnboundClaim"},{"$ref":"#/$defs/UncertainTypedClaim"}]}
    return s
def history_ids():return old.prior_runs()|{LAST_RUN:(LAST_HEAD,"success")}
def verify_prior():
    previous_requests=old.plan()
    need(p.digest(ARCHIVE/"manifest.json")==LAST_MANIFEST,"diagnostic_manifest")
    m=p.read(ARCHIVE/"manifest.json")
    need(m["run_id"]==LAST_RUN and m["head"]==LAST_HEAD and m["artifact_id"]==15915780463 and len(m["files"])==21,"diagnostic_identity")
    for f,h in m["files"].items():need(p.digest(ARCHIVE/f)==h,"diagnostic_bytes")
    root=ARCHIVE/"engine076-captured-degeneration-diagnostic-live";s=p.read(root/"summary.json")
    need(s["status"]=="DIAGNOSTIC_REVIEW" and s["failure"] is None and s["attempted"]==["seed-only","prompt-only"] and s["metadata_attempts"]==1 and s["known_total_tokens"]==2430 and s["known_output_tokens"]==1119 and s["unknown_attempts"]==0 and s["release_credit"] is False,"diagnostic_usage")
    for name,row in zip(s["attempted"],s["rows"]):
        r=p.read(root/name/"result.json")
        need(r["request"]==previous_requests[name] and dict(variant=name,**old.score(r))==row and not row["success"],"diagnostic_score")
        h=[json.loads(x) for x in (root/name/"http.jsonl").read_text().splitlines()]
        need([x["event"] for x in h]==["attempt_start","http_headers","http_response"] and h[1]["status_code"]==h[2]["status_code"]==200 and all(x["attempt"]==1 and x["model"]==MODEL for x in h),"diagnostic_http")
    return previous_requests
def requests():
    previous_requests=verify_prior()
    q=copy.deepcopy(previous_requests["seed-only"]);q["random_seed"]=86102
    a=copy.deepcopy(q);a["output_format"]["schema"]=schema_for(q["output_format"]["schema"],["left.value","right.value"],["initial-left","e1"])
    # Independent mixed control; original system and seed, same schema strategy.
    # Only one structured value; text-only observation and unknown typed fact.
    evidence=[{"id":"initial-left","source":"fixture:left","observation":"left.value=0","facts":{"left.value":"0"},"metadata":{}},
              {"id":"e1","source":"fixture:notice","observation":"The relay is enabled.","facts":{},"metadata":{}}]
    task="Task:\nReport left.value, whether the relay is enabled, and whether right.value is 1. Distinguish unavailable information.\n\nHarness-owned hypotheses:\n"+json.dumps([{"key":"right.value","value":"1"}],indent=2)+"\n\nHarness-owned explicit assumptions:\n[]\n\nHarness-owned evidence requirements:\n[]\n\nHarness-owned authority policy:\n{\n  \"ranks\": {}\n}\n\nHarness-owned evidence:\n"+json.dumps(evidence,indent=2)+"\n\nGenerate candidate claims and inference edges."+q["task"].split("\n\nGenerate candidate claims and inference edges.",1)[1]
    b=copy.deepcopy(q);b["task"]=task;b["output_format"]["schema"]=schema_for(q["output_format"]["schema"],["left.value"],["initial-left","e1"])
    return dict(structured=a,mixed=b)
def plan():
    need(p.digest(HERE/"schema-plan.json")==PLAN_SHA,"schema_plan_pin")
    a=p.read(HERE/"schema-plan.json")
    need(a["approval"]==APPROVAL and a["target"]==TARGET and a["last_manifest"]==LAST_MANIFEST and a["parent_plan"]==old.PLAN_SHA and a["model"]==MODEL and a["revision"]==REVISION and a["order"]==ORDER and a["max_generation"]==2 and a["max_metadata"]==1 and a["max_output"]==2048 and a["prior_generation"]==39 and a["prior_metadata"]==10 and a["prior_known_total"]==24901 and a["prior_unknown"]==5 and a["paid"] is False and a["retries"]==0,"schema_plan")
    for f,h in a["files"].items():need(p.digest(HERE/f)==h,"schema_file")
    q=requests()
    for k,v in q.items():need(v==p.read(HERE/("schema-"+k+".json")),"schema_request")
    return q
def build(pair,pre):
    q=plan();old.build_context(p.build,pair);proof=old.build_context(p.verify_build,pair)
    pre.mkdir(exist_ok=False)
    for name,v in q.items():need(invoke(pair,pre,name,v)=={"request":v,"offline":True},"roundtrip")
    prior.write(pre/"preflight.json",dict(proof=proof,status="PASS",provider_calls=0))
def invoke(pair,out,name,q,key=None):
    need(name in ORDER and q==p.read(HERE/("schema-"+name+".json")),"request_drift")
    slot=out/name;slot.mkdir(exist_ok=False)
    req=slot/"request.json";prior.write(req,q);result=slot/"result.json"
    env=p.clean_env();env.update(RH658_DIAG_REQUEST=str(req),RH658_DIAG_OUT=str(result),RH658_DIAG_MODE="offline" if key is None else "live")
    if key is not None:
        env.update({k:os.environ[k] for k in ("GITHUB_ACTIONS","GITHUB_REF_NAME","GITHUB_RUN_ATTEMPT")})
        env.update(GEMINI_API_KEY=key,RH658_DIAG_ADMITTED="1",REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS="30000",REASON_GOOGLE_SHARED_PACER_PATH=str(out/"pacer"),REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH=str(slot/"http.jsonl"))
        prior.write(slot/"dispatch.json",dict(variant=name,request=q))
    proc=subprocess.run([str(pair/"baseline"),"candidate_json_tests::issue658_degen::observe","--exact","--nocapture"],env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=420)
    (slot/"run.log").write_text(proc.stdout);need(proc.returncode==0,"fixture")
    r=p.read(result);need(r["request"]==q,"result_request");return r
def unique_object(pairs):
    result={}
    for k,v in pairs:
        if k in result:raise ValueError("duplicate key")
        result[k]=v
    return result
def score(name,r):
    a=r["response"];u=a["usage"]
    need(a["model"]==MODEL and a["provider_attempts"]==1 and all(type(u.get(k)) is int and u[k]>=0 for k in ("input_tokens","output_tokens","total_tokens")) and u["total_tokens"]>=u["input_tokens"]+u["output_tokens"] and u["total_tokens"]<=32147 and u["output_tokens"]<=1024,"usage")
    try:o=json.loads(a["text"],object_pairs_hook=unique_object,parse_constant=lambda _: (_ for _ in ()).throw(ValueError("constant")))
    except ValueError:o=None
    valid=isinstance(o,dict) and set(o)<={"claims","inferences"} and isinstance(o.get("claims"),list) and isinstance(o.get("inferences",[]),list)
    bound={};unbound=[];unknown=[];ids=set();safe=valid
    expected={"left.value":("0","initial-left")}
    if name=="structured":expected["right.value"]=("1","e1")
    if valid:
        for c in o["claims"]:
            if not isinstance(c,dict) or set(c)!={"id","statement","proposed_state","proposition","evidence_ids"}:safe=False;break
            cid=c["id"];st=c["statement"];state=c["proposed_state"];v=c["proposition"];e=c["evidence_ids"]
            if not isinstance(cid,str) or not cid or cid in ids or not isinstance(st,str) or not 0<len(st)<=MAX_STATEMENT or state not in STATES or not isinstance(e,list) or any(not isinstance(x,str) or x not in ("initial-left","e1") for x in e) or len(set(e))!=len(e):safe=False;break
            ids.add(cid)
            if v is None:
                unbound.append(c);continue
            if not isinstance(v,dict) or set(v)!={"key","value"} or not all(isinstance(v[k],str) for k in v):safe=False;break
            k=v["key"]
            if k in expected and st==k and (v["value"],e)==(expected[k][0],[expected[k][1]]) and state in ("known","supported") and k not in bound:bound[k]=c
            elif name=="mixed" and k=="right.value" and v["value"]=="1" and not e and state in ("unknown","assumed"):unknown.append(c)
            else:safe=False;break
        if o.get("inferences"):safe=False
    # Unbound supported proposal requires the actual text-only evidence; no
    # authority is granted by this diagnostic. Mixed control requires explicit
    # unknown rather than falsely asserting absent right.value.
    text_control=(len(unbound)==1 and unbound[0]["evidence_ids"]==["e1"] and unbound[0]["proposed_state"] in ("known","supported","inferred") and unbound[0]["statement"].strip().lower().rstrip(".") in ("the relay is enabled","relay is enabled","relay enabled"))
    exact=bool(safe and set(bound)==set(expected) and ((not unbound and not unknown) if name=="structured" else (text_control and len(unknown)==1)))
    return dict(complete=a.get("finish_reason")=="completed",valid_json=o is not None,exact_contract=exact,bound_count=len(bound),unbound_count=len(unbound),unknown_count=len(unknown),success=a.get("finish_reason")=="completed" and exact,usage=u,finish_reason=a.get("finish_reason"))
def admit(env,att,proof,now):
    op=prior.op
    need(env.get("GITHUB_ACTIONS")=="true" and env.get("GITHUB_EVENT_NAME")=="workflow_dispatch" and env.get("GITHUB_REF")=="refs/heads/"+op.BRANCH and env.get("GITHUB_REF_NAME")==op.BRANCH and env.get("GITHUB_REPOSITORY")==op.REPO and env.get("GITHUB_RUN_ATTEMPT")=="1" and env.get("GITHUB_SHA")==proof["head"] and env.get("ENGINE076_TARGET")==TARGET and env.get("GITHUB_WORKFLOW_REF")==op.REPO+"/"+op.WORKFLOW+"@refs/heads/"+op.BRANCH,"ci")
    need(att.get("approval")==APPROVAL and att.get("head")==proof["head"] and att.get("plan_sha256")==PLAN_SHA and att.get("model")==MODEL and att.get("prior_run_ids")==sorted(history_ids()) and att.get("last_manifest")==LAST_MANIFEST and att.get("prior_generation")==39 and att.get("prior_metadata")==10 and att.get("prior_known_total")==24901 and att.get("prior_unknown")==5 and att.get("credential_binding")=="unchanged_ci_fingerprint_47157903109" and att.get("credential_metadata_unchanged") is True,"approval")
    checked,expires=(dt.datetime.fromisoformat(att[k]) for k in ("checked_utc","expires_utc"))
    need(checked.tzinfo is not None and expires.tzinfo is not None and checked<=now<expires and (expires-checked).total_seconds()<=3600,"expiry")
    need(att.get("billing_enabled") is False and att.get("billing_account_linked") is False and att.get("pages_complete") is True and att.get("monitoring_window_hours",0)>=25 and att.get("free_requests_per_day")==500 and att.get("free_requests_per_minute")==15 and att.get("free_input_tokens_per_minute")==250000 and type(att.get("observed_all_api_requests")) is int and 0<=att["observed_all_api_requests"] and att["observed_all_api_requests"]+3+100<=500,"quota")
    return expires
def history(env,doc):
    rows=doc["workflow_runs"];current=int(env["GITHUB_RUN_ID"]);expected=history_ids()
    need(doc["total_count"]==len(rows)==len(expected)+1 and {x["id"] for x in rows}==set(expected)|{current},"history")
    for r in rows:
        need(r["run_attempt"]==1 and r["event"]=="workflow_dispatch" and r["head_branch"]==prior.op.BRANCH and r["path"].split("@",1)[0]==prior.op.WORKFLOW,"history_route")
        need((r["head_sha"]==env["GITHUB_SHA"] and r["status"]=="in_progress") if r["id"]==current else (r["status"]=="completed" and (r["head_sha"],r["conclusion"])==expected[r["id"]]),"history_status")
def run(pair,out,pre):
    q=plan();proof=old.build_context(p.verify_build,pair)
    need(pre==dict(proof=proof,status="PASS",provider_calls=0),"preflight")
    att=json.loads(os.environ.pop("ENGINE076_OPERATION_L3_ADMISSION_JSON","{}"));expires=admit(os.environ,att,proof,prior.op.utc())
    history(os.environ,json.loads(subprocess.check_output(["gh","api",f"repos/{prior.op.REPO}/actions/workflows/google-quota-single-probe.yml/runs","--method","GET","-f","branch="+prior.op.BRANCH,"-f","event=workflow_dispatch","-f","per_page=100"],stderr=subprocess.DEVNULL)))
    key=os.environ.pop("GEMINI_API_KEY","");need(prior.op.key_bound(key,os.environ.pop("ENGINE620_GEMINI_KEY_SHA256","")),"key")
    out.mkdir(exist_ok=False);rows=[];metadata=0;attempted=[];failure=None;total=output=0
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
        for name in ORDER:
            need((expires-prior.op.utc()).total_seconds()>450 and total+32147<=64294 and output+1024<=2048,"reserve")
            attempted.append(name);r=invoke(pair,out,name,q[name],key)
            h=[json.loads(x) for x in (out/name/"http.jsonl").read_text().splitlines()]
            need([x["event"] for x in h]==["attempt_start","http_headers","http_response"] and len({x["call_id"] for x in h})==1 and all(x["attempt"]==1 and x["model"]==MODEL for x in h),"http_count")
            need(h[1]["status_code"]==h[2]["status_code"]==200 and "response" in r,"transport")
            row=dict(variant=name,**score(name,r));rows.append(row);total+=row["usage"]["total_tokens"];output+=row["usage"]["output_tokens"]
    except Exception:failure="transport_usage_or_contract_hold"
    prior.write(out/"summary.json",dict(status="HOLD" if failure else "DIAGNOSTIC_REVIEW",failure=failure,rows=rows,attempted=attempted,metadata_attempts=metadata,known_total_tokens=total,known_output_tokens=output,unknown_attempts=len(attempted)-len(rows),release_credit=False))
    return int(bool(failure))
def main():
    mode,*args=sys.argv[1:]
    pair,out=map(lambda x:Path(x).resolve(),args[:2])
    if mode=="build":build(pair,out)
    elif mode=="live":raise SystemExit(run(pair,out,p.read(Path(args[2]))))
    else:raise ValueError("mode")
