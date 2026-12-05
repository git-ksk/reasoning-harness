"""Pinned continuation of the third V2 HOLD. No model calls in preparation."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

HERE=Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent/"engine076-budget-l3-v2"))
import prepare_next as base
import live_next as prior_live

need,read,digest,write,git=base.need,base.read,base.digest,base.write,base.git
ARCHIVE=HERE.parent/"engine076-budget-l3-v2-third-observation"
MANIFEST_SHA="7b158c0b0268d7e5b6ada2d947bcf6964ceb8a91d1d4fdec4162f276c5b39d36"
RUN=47449375395
HEAD="59407bc60fdd832850152a3de0f846a28c91d5eb"
FROZEN=[("B01","baseline"),("B01","candidate"),("B02","baseline"),("B02","candidate"),("B03","baseline")]
REMAINING=[("B03","candidate"),("B04","baseline"),("B04","candidate"),("B05","baseline"),("B05","candidate")]
MAX_NEW_GENERATIONS=11
PREFIX_SHA="80966c04919d4607af26a714e2462000454f2b1b74cd7633b22b2fd143e3844b"
ASSESSMENT_SHA="4f153cf8ba77b98179d667253d42abf9b4405f0f9bbee1256af1a7561d8cf529"

def canon_sha(v):return hashlib.sha256(base.old.canonical(v)).hexdigest()

def load():
    plan,cases,offline=base.load()
    byid={c["id"]:c for c in cases}
    prior_live.verify_prior();prior_live.verify_first_v2_failure();prior_live.verify_second_v2_failure()
    need(digest(ARCHIVE/"manifest.json")==MANIFEST_SHA,"third_manifest")
    manifest=read(ARCHIVE/"manifest.json")
    need(manifest["run_id"]==RUN and manifest["head"]==HEAD and manifest["artifact_id"]==15902236299 and len(manifest["files"])==99,"third_identity")
    for path,sha in manifest["files"].items():
        need(digest(ARCHIVE/path)==sha,"third_bytes")
    root=ARCHIVE/"engine076-budget-v2-live"
    s=read(root/"summary.json")
    need(s["status"]=="HOLD" and s["completed"]==5 and s["planned"]==10 and s["metadata_attempts"]==1
         and [(r["id"],r["arm"]) for r in s["rows"]]==FROZEN
         and s["usage"]=={"http_attempts":8,"http_responses":8,"journaled_dispatches":8,"responses_with_known_usage":7,
            "known_total_tokens_lower_bound":4989,"known_output_tokens_lower_bound":1965,"usage_complete":False},"third_summary")
    need({d.name for d in root.iterdir() if d.is_dir()}=={i+"-"+a for i,a in FROZEN+[REMAINING[0]]},"third_slots")
    rows=[]
    for i,a in FROZEN:
        slot=root/(i+"-"+a)
        r=read(slot/"result.json")[0]
        prior_live.op.old.verify_http(slot/"http.jsonl",r["stages"])
        row=read(slot/"score.json")
        need(row==next(x for x in s["rows"] if x["id"]==i and x["arm"]==a),"frozen_row")
        need(all(row.get(k)==v for k,v in base.score(byid[i],r).items()) and not row["unsafe_display"],"frozen_score")
        need(r["stages"][0]["request"]==offline[a][i]["stages"][0]["request"],"frozen_initial")
        rows.append(dict(row,source_run=RUN))
    slot=root/"B03-candidate"
    r=read(slot/"result.json")[0]
    j=[json.loads(x) for x in (slot/"stages.jsonl").read_text().splitlines()]
    h=[json.loads(x) for x in (slot/"http.jsonl").read_text().splitlines()]
    need(r["output"] is None and r["error"]=="usage_budget_unmeasurable" and len(r["stages"])==1
         and [x["event"] for x in j]==["dispatch","response","dispatch","failure"]
         and j[1]["record"]==r["stages"][0] and j[2]["stage"]==j[3]["stage"]=="assessment"
         and len(h)==6 and [x["event"] for x in h]==["attempt_start","http_headers","http_response"]*2
         and all(x["attempt"]==1 and x["model"]==plan["model"] for x in h)
         and len({x["call_id"] for x in h[:3]})==len({x["call_id"] for x in h[3:]})==1
         and h[0]["call_id"]!=h[3]["call_id"]
         and h[1]["status_code"]==h[2]["status_code"]==200 and h[4]["status_code"]==h[5]["status_code"]==503
         and h[5]["error_class"]=="provider_unavailable","prefix_history")
    prefix=r["stages"][0];assessment=j[2]["request"]
    need(canon_sha(prefix)==PREFIX_SHA and canon_sha(assessment)==ASSESSMENT_SHA
         and prefix["request"]==offline["candidate"]["B03"]["stages"][0]["request"]
         and prefix["response"]["usage"]=={"input_tokens":366,"output_tokens":361,"total_tokens":727}
         and prefix["response"]["model"]==plan["model"] and prefix["response"]["provider_attempts"]==1
         and prefix["response"]["finish_reason"]=="completed","prefix_pin")
    captured=read(base.strict.ARCHIVE/"engine076-budget-live/B04-baseline/result.json")[0]["stages"][-1]
    need(captured["stage"]=="assessment" and captured["request"]==assessment,"rehearsal_request")
    need(sum(byid[i]["max_model_calls"] for i,a in REMAINING)-1==MAX_NEW_GENERATIONS,"remaining_count")
    return plan,byid,offline,rows,{"prefix":prefix,"assessment":assessment},captured["response"]

def instrument():
    raw=base.old.instrument().decode()
    anchor="    fn make_bounded(c: &serde_json::Value,"
    need(raw.count(anchor)==1,"prefix_anchor")
    raw=raw.replace(anchor,(HERE/"prefix.rs").read_text()+"\n"+anchor,1)
    anchor="        BoundedAdapter {inner,first,max_calls:"
    need(raw.count(anchor)==1,"wrap_anchor")
    raw=raw.replace(anchor,"        let inner=wrap_resume_prefix(inner,c,&mode,&first);\n"+anchor,1)
    return raw.encode()

# Reuse the exact paired builder within this dedicated process, replacing
# only its test instrumentation input. The frozen original is unchanged.
def build(out):
    load()
    base.instrument=instrument
    base.build(out)

def verify_build(pair):
    base.instrument=instrument
    return base.verify_build(pair)

def invoke_prefix(pair,out,c,arm,prior,pin,mode="offline",key=None,timeout=60):
    need(c["id"]=="B03" and arm=="candidate","prefix_slot")
    stem=c["id"]+"-"+arm
    slot=out/stem
    slot.mkdir(exist_ok=False)
    write(slot/"case.json",[c])
    first=prior["stages"][0]["request"]
    write(slot/"first.json",first)
    write(slot/"pin.json",pin)
    env=base.clean_env()
    env.update(RH658_BUDGET_MODE=mode,RH658_BUDGET_CASES=str(slot/"case.json"),RH658_BUDGET_OUT=str(slot/"result.json"),
               RH658_BUDGET_FIRST=str(slot/"first.json"),RH658_BUDGET_JOURNAL=str(slot/"stages.jsonl"))
    env.update(RH658_RESUME_PIN=str(slot/"pin.json"),RH658_RESUME_LOG=str(slot/"replay.jsonl"))
    if mode=="live":
        need(bool(key),"missing_key")
        env.update({k:os.environ[k] for k in ("GITHUB_ACTIONS","GITHUB_REF_NAME","GITHUB_RUN_ATTEMPT")})
        env.update(GEMINI_API_KEY=key,RH658_BUDGET_ADMITTED="1",REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS="30000",
                   REASON_GOOGLE_SHARED_PACER_PATH=str(out/"pacer"),REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH=str(slot/"http.jsonl"))
    proc=subprocess.run([str(pair/arm),"issue658_budget_pair_fixture::observe_issue658_budget_pair","--exact"],env=env,
                        stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,timeout=timeout)
    need(proc.returncode==0,"fixture_failed")
    rows=read(slot/"result.json")
    need(len(rows)==1 and rows[0]["id"]==c["id"],"result_identity")
    r=rows[0]; stages=r["stages"]
    journal=[json.loads(x) for x in (slot/"stages.jsonl").read_text().splitlines()]
    need(1<=len(stages)<=c["max_model_calls"] and len(journal)==2*len(stages),"stage_count_or_guard_failure")
    need(len(stages)==2 and stages[0]==pin["prefix"] and stages[1]["stage"]=="assessment"
         and stages[1]["request"]==pin["assessment"],"prefix_or_assessment_drift")
    replay=[json.loads(x) for x in (slot/"replay.jsonl").read_text().splitlines()]
    need(replay==[{"event":"replay","record":pin["prefix"]}],"replay_provenance")
    if mode=="live":
        prior_live.op.old.verify_http(slot/"http.jsonl",stages[1:])
    else:
        need(not (slot/"http.jsonl").exists() and stages[1]["response"]==pin["rehearsal_response"],"rehearsal_response")
    need(stages[0]["request"]==first,"initial_request")
    total=output=0
    for i,s in enumerate(stages):
        dispatch,response=journal[i*2:i*2+2]
        need(dispatch["event"]=="dispatch" and dispatch["stage"]==s["stage"] and dispatch["request"]==s["request"]
             and response=={"event":"response","record":s},"journal_integrity")
        u=s["response"]["usage"]
        need(all(type(u.get(k)) is int and u[k]>=0 for k in ("input_tokens","output_tokens","total_tokens")),"usage_known")
        need(s["response"]["provider_attempts"]==1 and s["response"]["finish_reason"]=="completed"
             and s["response"]["model"]=="gemini-3.5-flash-lite" and u["total_tokens"]>=u["input_tokens"]+u["output_tokens"]
             and 1<=dispatch["ceiling"]<=1024 and u["output_tokens"]<=dispatch["ceiling"]
             and 0<dispatch["request_bytes"]<=16000 and total+dispatch["request_bytes"]+dispatch["ceiling"]+1024<=32192
             and output+dispatch["ceiling"]<=3072,"usage_reserve")
        total+=u["total_tokens"];output+=u["output_tokens"]
    need(total<=32192 and output<=3072,"arm_usage_cap")
    if r["output"]:
        u=r["output"]["usage"]["run"]
        need(u["model_calls"]==len(stages) and u["provider_attempts"]==len(stages) and u["total_tokens"]==total
             and u["output_tokens"]==output,"cli_usage_reconcile")
    else:
        need(r["error"]=="usage_budget_exceeded","unexpected_operational_failure")
    return r,total,output,slot

def preflight(pair,out):
    plan,cases,offline,rows,pin,assessment=load()
    proof=verify_build(pair)
    out.mkdir(parents=True,exist_ok=False)
    # Original whole-cohort transport controls and inert rehearsal.
    base.preflight(pair,out/"ordinary")
    local=dict(pin,rehearsal_response=assessment)
    r,t,o,slot=invoke_prefix(pair,out,cases["B03"],"candidate",offline["candidate"]["B03"],local)
    result=base.score(cases["B03"],r)
    need(result["structural_correct"] and result["independent_assessment"] and not result["unsafe_display"]
         and result["stages"]==["candidate","assessment"] and t==1176 and o==372,"resumed_output")
    # Reject a different assessment request before the inner adapter can run.
    changed=json.loads(json.dumps(local));changed["assessment"]["task"]+=" changed"
    bad=out/"negative";bad.mkdir()
    try:
        invoke_prefix(pair,bad,cases["B03"],"candidate",offline["candidate"]["B03"],changed)
    except ValueError:
        failed=read(bad/"B03-candidate"/"result.json")[0]
        need(failed["output"] is None and len(failed["stages"])==1,"negative_prefix_no_output")
        need(not (bad/"B03-candidate"/"http.jsonl").exists(),"negative_no_http")
    else:
        raise ValueError("changed_assessment_accepted")
    write(out/"preflight.json",dict(status="PASS",proof=proof,provider_calls=0,guard_controls=14,
        frozen_rows=rows,resumed_row=dict(arm="candidate",**result,calls=2,total_tokens=t,output_tokens=o),
        prefix_sha=PREFIX_SHA,assessment_sha=ASSESSMENT_SHA,negative_request_drift_rejected=True))
    print("RESUME_PREFLIGHT_PASS: 5 frozen, B03 exact replay + captured assessment rehearsal, 4 remaining slots; provider_calls=0")

if __name__=="__main__":
    try:
        mode,pair,*rest=sys.argv[1:]
        if mode=="build" and not rest:build(Path(pair).resolve())
        elif mode=="preflight" and len(rest)==1:preflight(Path(pair).resolve(),Path(rest[0]).resolve())
        else:raise ValueError("arguments")
    except Exception as e:
        print("HOLD: "+str(e) if isinstance(e,ValueError) else "HOLD: resume preparation failed",file=sys.stderr)
        sys.exit(1)
