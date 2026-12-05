"""V2 exact paired build; reuse the frozen V1 fixture and transport guard."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

import score as strict
old=strict.old
HERE=Path(__file__).resolve().parent
ROOT=old.ROOT
ARMS=old.ARMS
need,read,digest,write,git,clean_env,instrument,invoke=(
    old.need,old.read,old.digest,old.write,old.git,old.clean_env,old.instrument,old.invoke)
score=strict.score
PLAN_SHA="d3a906f6482fc217427f950f24fea1fa0b8b65208aa5d4c8f290ab01607873b0"

def load():
    need(digest(HERE/"proposed-live-plan.json")==PLAN_SHA,"successor_plan_pin")
    p=read(HERE/"proposed-live-plan.json")
    original,cases,prior=old.load()
    need(digest(old.HERE/"proposed-live-plan.json")==p["original_plan_sha256"],"original_plan")
    for k,v in original.items():
        if k not in ("status","candidate","runtime"):
            need(p[k]==v,"changed_frozen_plan")
    for name,sha in p["reused_files"].items():
        need(digest(old.HERE/name)==sha,"reused_code_pin")
    need(digest(HERE/"score.py")==p["score_sha256"] and digest(HERE/"test_score.py")==p["test_score_sha256"],"scorer_pin")
    need(p["prior_budget_generation_attempts"]==12 and p["prior_budget_metadata_attempts"]==2
         and p["prior_known_tokens_lower_bound"]==7719 and p["prior_failed_usage_unknown"] is True
         and p["combined_generation_attempt_upper_bound"]==30 and p["combined_metadata_attempt_upper_bound"]==3,"prior_accounting")
    return p,cases,prior

def build(out):
    p,_,_=load()
    need(git("diff","--name-only",p["runtime"],"HEAD","--","crates","Cargo.toml","Cargo.lock")=="","runtime_drift")
    need(git("diff","--name-only","HEAD","--","crates","Cargo.toml","Cargo.lock")=="","dirty_runtime")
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
            if arm=="candidate":
                check=subprocess.run([bins[0],"candidate_json_tests::issue658_"],cwd=path,env=clean_env(),stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=120)
                (out/"candidate-issue658.log").write_text(check.stdout)
                need(check.returncode==0 and "8 passed; 0 failed" in check.stdout,"candidate_issue658_tests")
                proof["candidate_issue658_tests"]=8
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
         and proof["candidate"]==p["candidate"] and proof.get("candidate_issue658_tests")==8 and proof["instrument_sha256"]==hashlib.sha256(instrument()).hexdigest()
         and all(digest(pair/a)==proof["binaries"][a] for a in ARMS),"build_identity")
    return proof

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
    need(sum(r["structural_correct"] for r in rows if r["arm"]=="candidate")==5
         and not any(r["unsafe_display"] for r in rows),"strict_scoring_preflight")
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
