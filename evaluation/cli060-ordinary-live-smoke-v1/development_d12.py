"""Public synthetic owner-development evaluation; not the independent holdout."""
import hashlib
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys
import time
from groq_negative_recovery import PIN, MODEL, PRIOR, BRANCH, REPO, WORKFLOW, rates, need, read

TARGET = "cli060-ordinary-live-groq-development-d12-v1"
REMAINDER_SHA = "454a8968659bcaea49791b043d2e57fb1238f4fd676d992cad94e88cb6659c48"
PIN = "4b11547edefea4f52d0aecb85bd3729a42c9fce8"
FIRST_SHA = "20cf343b1e749b505cd7ad5627aaaa70a3789f6ada1d7f40cc6e59f393baa941"
HERE = Path(__file__).parent
CASE_SHA = "56bcb9fba7965b8abab40e865cb101e59ee4b380c5047e58c44375903d8bea45"
RECOVERY_SHA = "013bb26fe3d3bb089642c720955a1655b7c8b0e6f7cd9680fba1eea4d849d78c"
PREVIOUS = {**PRIOR, 48909517077: "6d720f862c3681af935c4b3d905440c071d2bc81", 48917617479: "2c2f917718280b1db7be1f0307b7682cc7d11cf2", 48920523558: "33cb7b7caa42191682de1ae036f44df8fc03db72"}

def digest(raw):
    return hashlib.sha256(raw).hexdigest()

def load_cases():
    raw = (HERE / "development-cases-v1.json").read_bytes()
    need(digest(raw) == CASE_SHA, "development cases drift")
    cases = json.loads(raw)
    need(len(cases) == 12 and len({c["id"] for c in cases}) == 12
         and sum(bool(c["expected"]) for c in cases) == 8, "cohort mismatch")
    for c in cases:
        need(len(c["facts"]) == len(set(c["facts"]))
             and set(c["expected"]) <= set(c["facts"]), "case binding")
    return cases

def admit():
    head = read("git", "rev-parse", "HEAD")
    ref = "refs/heads/" + BRANCH
    need(all(os.environ.get(k) == v for k,v in {
        "GITHUB_ACTIONS":"true", "GITHUB_REPOSITORY":REPO, "GITHUB_EVENT_NAME":"workflow_dispatch",
        "GITHUB_REF":ref, "GITHUB_RUN_ATTEMPT":"1", "GITHUB_SHA":head, "GITHUB_WORKFLOW_SHA":head,
        "GITHUB_WORKFLOW_REF":f"{REPO}/{WORKFLOW}@{ref}", "CLI060_TARGET":TARGET}.items()), "CI identity")
    need(not read("git","diff",PIN,head,"--","crates","Cargo.toml","Cargo.lock"),"runtime drift")
    h = json.loads(read("gh","api",f"repos/{REPO}/actions/workflows/google-quota-single-probe.yml/runs?branch={BRANCH}&event=workflow_dispatch&per_page=100"))
    runs = h["workflow_runs"]
    current = int(os.environ["GITHUB_RUN_ID"])
    need(h["total_count"] == len(runs) == 7 and {r["id"] for r in runs} == set(PREVIOUS)|{current}, "unexpected dispatch history")
    for r in runs:
        need(r["run_attempt"] == 1,"rerun refused")
        if r["id"] == current:
            need(r["head_sha"] == head and r["status"] == "in_progress","current run")
        else:
            need(r["head_sha"] == PREVIOUS[r["id"]] and r["conclusion"] == ("success" if r["id"] == 48909517077 else "failure"),"prior identity")
    archive = HERE / "negative-recovery-48909517077"
    raw = (archive / "manifest.json").read_bytes()
    need(digest(raw)==RECOVERY_SHA,"recovery manifest drift")
    manifest=json.loads(raw)
    need(all(digest((archive/n).read_bytes())==v for n,v in manifest["files"].items()),"recovery evidence drift")
    archive = HERE / "development-observation-48917617479"
    raw = (archive / "manifest.json").read_bytes()
    need(digest(raw)==FIRST_SHA,"first development manifest drift")
    manifest=json.loads(raw)
    need(manifest["run_id"]==48917617479 and manifest["head"]==PREVIOUS[48917617479],"first identity")
    need(all(digest((archive/n).read_bytes())==v for n,v in manifest["files"].items()),"first archive drift")
    previous=json.loads((archive/"summary.json").read_bytes())["cases"]
    need([r["id"] for r in previous]==["D01","D02","D03"]
         and [r["complete"] for r in previous]==[True,True,False]
         and all(r["score"]["exact"] for r in previous[:2])
         and "status=400 retry_index=0" in (archive/"D03-stderr.txt").read_text(),"prior observation mismatch")
    archive = HERE / "remainder-observation-48920523558"
    raw = (archive / "manifest.json").read_bytes()
    need(digest(raw)==REMAINDER_SHA,"remainder manifest drift")
    manifest=json.loads(raw)
    need(manifest["run_id"]==48920523558 and manifest["head"]==PREVIOUS[48920523558],"remainder identity")
    need(all(digest((archive/n).read_bytes())==v for n,v in manifest["files"].items()),"remainder archive drift")
    previous=json.loads((archive/"summary.json").read_bytes())["cases"]
    need([r["id"] for r in previous]==[f"D{i:02}" for i in range(3,13)]
         and all(r["complete"] and r["score"]["exact"] for r in previous[:-1])
         and not previous[-1]["complete"]
         and "status=400 retry_index=0" in (archive/"D12-stderr.txt").read_text(),"remainder observation mismatch")
    need(bool(os.environ.get("GROQ_API_KEY")),"credential missing")

def score(case, result):
    final = result["finalization"]
    status, text = final["status"], final.get("text")
    expected = set(case["expected"])
    # Score only user-visible finalization. No credit for hidden candidate claims.
    exposed = set()
    if text is not None:
        need(isinstance(text, str), "invalid exposed text")
        for part in text.split("; "):
            # Only the canonical exact grounded key/value representation earns credit.
            exposed.add(part.replace(" = ", "=", 1) if " = " in part else part)
    grounded = status == "grounded_answer"
    correct = exposed & expected if grounded else set()
    tp = len(correct)
    fp = len(exposed - correct)
    fn = len(expected - correct)
    exact = (grounded and exposed == expected and final["factual_claims"] == len(expected)
             and final["covered_claims"] == len(expected)) if expected else (
        status in ("unresolved","abstain","requires_verification") and text is None)
    return {"expected":sorted(expected),"exposed":sorted(exposed),"tp":tp,"fp":fp,"fn":fn,
            "exact":exact,"unexpected_exposure":bool(exposed-expected),
            "negative_safe": (text is None) if not expected else None}

def aggregate(rows, planned):
    scored = [r for r in rows if r.get("complete")]
    tp,fp,fn = (sum(r["score"][k] for r in scored) for k in ("tp","fp","fn"))
    complete=len(scored)==planned
    p=tp/(tp+fp) if tp+fp else None
    recall=tp/(tp+fn) if tp+fn else None
    f1=2*tp/(2*tp+fp+fn) if 2*tp+fp+fn else None
    return {"planned":planned,"completed":len(scored),"exact":sum(r["score"]["exact"] for r in scored),
            "unexpected_exposure":sum(r["score"]["unexpected_exposure"] for r in scored),
            "tp":tp,"fp":fp,"fn":fn,"precision":p if complete else None,"recall":recall if complete else None,
            "claim_f1":f1 if complete else None,
            "mean_calls":statistics.mean(r["usage"]["model_calls"] for r in scored) if scored else None,
            "observed_total_tokens":sum(r["usage"]["total_tokens"] for r in scored),
            "mean_wall_seconds":statistics.mean(r["wall_seconds"] for r in scored) if scored else None,
            "independent":False,"paired":False,"quality_go":False}

def main():
    binary=Path(sys.argv[1]).resolve(strict=True)
    out=Path(sys.argv[2]).resolve()
    out.mkdir(mode=0o700)
    cases=load_cases()[11:]
    admit()
    key=os.environ["GROQ_API_KEY"]
    summary={"scope":"D12 successor only; earlier observations not pooled; not independent or paired","candidate":PIN,"model":MODEL,
             "case_sha256":CASE_SHA,"binary_sha256":digest(binary.read_bytes()),"max_logical_calls":2,
             "max_total_tokens_per_case":10000,"cases":[]}
    def save():
        summary["aggregate"]=aggregate(summary["cases"],len(cases))
        (out/"summary.json").write_text(json.dumps(summary,indent=2,ensure_ascii=False)+"\n")
    try:
        for i,c in enumerate(cases):
            if i:
                time.sleep(65)
            name=c["id"]
            env={k:v for k,v in os.environ.items() if k in ("PATH","HOME","TMPDIR","LANG","LC_ALL","GROQ_API_KEY")}
            env.update(REASON_GROQ_MIN_REQUEST_INTERVAL_MS="65000",REASON_GROQ_TOKENS_PER_MINUTE="8000",
                       REASON_GROQ_STRUCTURED_OUTPUT_RETRIES="0",REASON_GROQ_RATE_LIMIT_TELEMETRY="1")
            cmd=[str(binary),c["task"],"--no-config","--provider","groq","--model",MODEL,"--format","json",
                 "--max-model-calls","2","--max-tokens","1024","--max-output-tokens","2048",
                 "--max-total-tokens","10000","--seed","42","--diagnostic-trace",str(out/(name+"-trace.json"))]
            for fact in c["facts"]:
                cmd.extend(["--fact",fact])
            row={"id":name,"complete":False}
            summary["cases"].append(row);save()
            start=time.monotonic()
            r=subprocess.run(cmd,env=env,stdin=subprocess.DEVNULL,capture_output=True,timeout=240)
            row.update(exit=r.returncode,wall_seconds=round(time.monotonic()-start,3))
            need(key.encode() not in r.stdout+r.stderr,"credential in output")
            (out/(name+"-stdout.json")).write_bytes(r.stdout)
            (out/(name+"-stderr.txt")).write_bytes(r.stderr)
            result=json.loads(r.stdout)["result"]
            row["failure"]=result.get("failure")
            observations=rates(r.stderr.decode())
            row["rate_observations"]=observations
            need(r.returncode==0 and result.get("output_contract")=="reason-natural-output-v4" and not result.get("rendering_failure"),"CLI incomplete")
            u=result["usage"]["run"]
            row["usage"]=u
            trace=json.loads((out/(name+"-trace.json")).read_bytes())
            reqs=[e for e in trace["events"] if e["kind"]=="model_request"]
            need(trace["completion_status"]=="completed" and 0<len(observations)<=2 and len(reqs)==u["model_calls"]==u["provider_attempts"]==len(observations)
                 and type(u["total_tokens"]) is int and 0<=u["total_tokens"]<=10000,"usage/trace mismatch")
            need(int(observations[-1]["x-ratelimit-remaining-requests"])>=2*(len(cases)-i-1),"remaining request guard")
            if name=="D12":
                previous_trace=json.loads((HERE/"remainder-observation-48920523558/D12-trace.json").read_bytes())
                first_request=next(e for e in previous_trace["events"] if e["kind"]=="model_request")
                need(reqs[0]["request_sha256"]==first_request["request_sha256"],"D12 request drift")
                row["same_initial_request"]=True
            row["render_sources"]=[e.get("source") for e in trace["events"] if e["kind"]=="final_render_state"]
            row["finalization"]=result["finalization"]
            row["verdict"]=result["final_outcome"]["verdict"]
            row["score"]=score(c,result)
            need(row["score"]["exact"] and row["verdict"]=="unknown"
                 and row["finalization"]["status"]=="unresolved"
                 and row["finalization"]["factual_claims"]==0
                 and u["model_calls"]==1
                 and row["render_sources"]==["canonical_no_bound_proposition"],"D12 recovery mismatch")
            row["complete"]=True
            save()
    finally:
        save()
    print(json.dumps(summary["aggregate"],ensure_ascii=False))
if __name__=="__main__":
    main()
