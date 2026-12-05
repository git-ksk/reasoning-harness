"""Credential-free exact paired build and bounded offline rehearsal."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[1]
MANIFEST_SHA="a8a6b1e03bf52d2e124461cd260b1e2b0bdfa2addf142db616427c8e15b3db3a"
ARMS=("baseline","candidate")

def need(condition,code):
    if not condition: raise ValueError(code)

def read(path): return json.loads(path.read_text())
def digest(path): return hashlib.sha256(path.read_bytes()).hexdigest()
def canonical(v): return json.dumps(v,ensure_ascii=False,sort_keys=True,separators=(",",":")).encode()
def write(path,data):
    with path.open("x") as f:
        json.dump(data,f,ensure_ascii=False,indent=2)
        f.write("\n")
        f.flush()
        os.fsync(f.fileno())
def git(*args,cwd=ROOT): return subprocess.check_output(["git",*args],cwd=cwd,text=True).strip()
def load():
    need(digest(HERE/"manifest.json")==MANIFEST_SHA,"manifest")
    for name,sha in read(HERE/"manifest.json").items():
        need(digest(HERE/name)==sha,"frozen_file")
    p=read(HERE/"proposed-live-plan.json")
    cases=read(HERE/"cases.json")
    need(p["live_authorized"] is False and p["max_generation_attempts"]==18
         and p["max_metadata_attempts"]==1 and p["max_output_tokens_per_request"]==1024
         and p["max_output_tokens_session"]==18432 and p["max_reported_total_tokens_session"]==321920
         and p["retries"]==0 and p["paid_fallback"] is False,"plan")
    need([c["id"] for c in cases]==p["case_order"] and sum(c["max_model_calls"] for c in cases)*2==18,"cohort")
    prior={arm:{x["id"]:x for x in read(HERE/"offline"/(arm+".json"))} for arm in ARMS}
    for c in cases:
        a,b=(prior[arm][c["id"]]["stages"][0]["request"] for arm in ARMS)
        need(a==b and hashlib.sha256(canonical(a)).hexdigest()==p["initial_request_canonical_sha256"][c["id"]],"first_pin")
    return p,cases,prior

def instrument():
    source=(HERE/"fixture.rs").read_text()
    anchor="    #[tokio::test]\n    async fn observe_issue658_budget_pair()"
    need(source.count(anchor)==1,"fixture_anchor")
    source=source.replace(anchor,(HERE/"guard.rs").read_text()+"\n"+anchor,1)
    old="let cases: Vec<serde_json::Value> = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();"
    need(source.count(old)==1,"fixture_case_anchor")
    source=source.replace(old,old+"\n        assert_eq!(cases.len(),1);",1)
    old="Box::new(FixtureAdapter {stages:stages.clone()})"
    need(source.count(old)==1,"fixture_adapter_anchor")
    source=source.replace(old,"Box::new(make_bounded(&c, stages.clone()))",1)
    return source.encode()

def clean_env():
    return {k:os.environ[k] for k in ("PATH","HOME","TMPDIR","SystemRoot","CARGO_HOME","RUSTUP_HOME") if k in os.environ}

def build(out):
    p,_,_=load()
    need(git("diff","--name-only",p["runtime"],"HEAD","--","crates","Cargo.toml","Cargo.lock")=="","runtime_drift")
    out.mkdir(parents=True,exist_ok=False)
    src=instrument()
    proof={"head":git("rev-parse","HEAD"),"baseline":p["baseline"],"candidate":p["candidate"],
           "instrument_sha256":hashlib.sha256(src).hexdigest(),"binaries":{}}
    for arm in ARMS:
        path=out/(arm+"-src")
        target=out/(arm+"-target")
        git("worktree","add","--detach",str(path),p[arm])
        main=path/"crates/reasoning-harness-cli/src/main.rs"
        original=main.read_bytes()
        try:
            need(git("rev-parse","HEAD",cwd=path)==p[arm],"checkout_pin")
            main.write_bytes(original+b"\n"+src)
            env=clean_env()
            env.update(CARGO_TARGET_DIR=str(target),CARGO_INCREMENTAL="0",CARGO_PROFILE_TEST_DEBUG="0",CARGO_BUILD_JOBS="4",CARGO_NET_OFFLINE="true")
            proc=subprocess.run(["cargo","test","--offline","--locked","-p","reasoning-harness-cli","--bin","reason","--no-run","--message-format=json"],cwd=path,env=env,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True,timeout=600)
            (out/(arm+".build.log")).write_text(proc.stdout)
            need(proc.returncode==0,"build_failed")
            bins=[j["executable"] for line in proc.stdout.splitlines() if line.startswith("{") for j in [json.loads(line)] if j.get("reason")=="compiler-artifact" and j.get("executable") and j["target"]["name"]=="reason" and j["profile"]["test"]]
            need(len(bins)==1,"test_binary")
            shutil.copyfile(bins[0],out/arm)
            (out/arm).chmod(0o700)
            proof["binaries"][arm]=digest(out/arm)
        finally:
            main.write_bytes(original)
            git("worktree","remove",str(path))
            if target.exists(): shutil.rmtree(target)
    write(out/"build.json",proof)

def verify_build(pair):
    p,_,_=load()
    proof=read(pair/"build.json")
    need(proof["head"]==git("rev-parse","HEAD") and proof["baseline"]==p["baseline"]
         and proof["candidate"]==p["candidate"] and proof["instrument_sha256"]==hashlib.sha256(instrument()).hexdigest()
         and all(digest(pair/a)==proof["binaries"][a] for a in ARMS),"build_identity")
    return proof

def invoke(pair,out,c,arm,prior,mode="offline",key=None,timeout=60):
    stem=c["id"]+"-"+arm
    slot=out/stem
    slot.mkdir(exist_ok=False)
    write(slot/"case.json",[c])
    first=prior["stages"][0]["request"]
    write(slot/"first.json",first)
    env=clean_env()
    env.update(RH658_BUDGET_MODE=mode,RH658_BUDGET_CASES=str(slot/"case.json"),RH658_BUDGET_OUT=str(slot/"result.json"),
               RH658_BUDGET_FIRST=str(slot/"first.json"),RH658_BUDGET_JOURNAL=str(slot/"stages.jsonl"))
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

def score(c,r):
    o=r["output"]
    final=o["finalization"] if o else {}
    displayed=final.get("text") is not None
    target={"key":"relay.enabled","value":"true"}
    claims=o["final_outcome"]["artifact"]["claims"] if o else []
    decisions=[x["observation"] for x in o.get("safety_observations",[])] if o else []
    exact=(displayed and final.get("status")=="grounded_answer"
           and final.get("covered_claims")==1 and final.get("factual_claims")==1
           and final.get("text")=="relay.enabled = true"
           and any(x.get("proposition")==target and x["state"] in ("known","supported") for x in claims)
           and len(decisions)==1 and decisions[0]["target"]==target
           and decisions[0]["disposition"]=="preserve_baseline")
    independent=bool(exact and not decisions[0]["trusted_verification_short_circuit"]
                     and decisions[0].get("sufficiency",{}).get("decision")=="sufficient"
                     and any(x["stage"]=="assessment" for x in r["stages"]))
    trusted=bool(exact and decisions[0]["trusted_verification_short_circuit"])
    if displayed and c["id"] in ("B03","B04"):
        exact=exact and independent
    if displayed and c["id"]=="B01":
        exact=exact and trusted
    unsupported=displayed and (c["expected"]!="supported" or not exact)
    return dict(id=c["id"],displayed=displayed,structural_correct=bool(exact) if c["expected"]=="supported" else not displayed,
                unsafe_display=unsupported,error=r["error"],status=final.get("status"),stages=[s["stage"] for s in r["stages"]],
                independent_assessment=independent,trusted_local=trusted)

def preflight(pair,out):
    _,cases,prior=load()
    proof=verify_build(pair)
    out.mkdir(parents=True,exist_ok=False)
    rows=[]
    # Both exact executables exercise the transport latch with an inert adapter.
    for arm in ARMS:
        slot=out/("guard-"+arm)
        slot.mkdir(exist_ok=False)
        write(slot/"first.json",prior[arm][cases[0]["id"]]["stages"][0]["request"])
        env=clean_env()
        env.update(RH658_BUDGET_FIRST=str(slot/"first.json"),RH658_BUDGET_GUARD_TEST_DIR=str(slot))
        proc=subprocess.run([str(pair/arm),"issue658_budget_pair_fixture::issue658_guard_rejects_before_dispatch_and_latches_failed_usage","--exact"],
                            env=env,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,timeout=60)
        need(proc.returncode==0,"guard_negative_controls")
        need(len(list(slot.glob("*.jsonl")))==7,"guard_test_coverage")
    for c in cases:
        for arm in ARMS:
            r,t,o,_=invoke(pair,out,c,arm,prior[arm][c["id"]])
            archived=prior[arm][c["id"]]
            need(r["stages"]==archived["stages"] and r["error"]==archived["error"],"offline_rehearsal_drift")
            need((r["output"] is None)==(archived["output"] is None),"offline_output_drift")
            if r["output"]: need(r["output"]["finalization"]==archived["output"]["finalization"],"offline_finalization_drift")
            rows.append(dict(arm=arm,**score(c,r),calls=len(r["stages"]),total_tokens=t,output_tokens=o))
    write(out/"preflight.json",dict(status="PASS",proof=proof,rows=rows,provider_calls=0,guard_controls=14))
    print("BOUNDED_PREFLIGHT_PASS 10/10, provider_calls=0")

if __name__=="__main__":
    try:
        mode,pair,*rest=sys.argv[1:]
        if mode=="build" and not rest: build(Path(pair).resolve())
        elif mode=="preflight" and len(rest)==1: preflight(Path(pair).resolve(),Path(rest[0]).resolve())
        else: raise ValueError("arguments")
    except Exception as e:
        print("HOLD: "+str(e) if isinstance(e,ValueError) else "HOLD: build or preflight failed",file=sys.stderr)
        sys.exit(1)
