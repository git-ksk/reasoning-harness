"""One-shot owner development smoke of the actual normal CLI, not an independent score."""
import datetime as dt
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]
PIN = "fc4e50c545a7f8f05bf0cd3e0739572ddbf6bb04"
BRANCH = "test/cli060-ordinary-source-path"
REPO = "git-ksk/reasoning-harness"
WORKFLOW = ".github/workflows/google-quota-single-probe.yml"
MODEL = "gemini-3.5-flash-lite"
CASES = (
    ("known", "What is the deployment region recorded in fixture.region? Answer using the supplied structured fact.", ["--fact", "fixture.region=eu-west-1"]),
    ("missing", "What is the exact retention period in days recorded in fixture.retention_days? If no evidence gives this value, state that it cannot be determined.", []),
)

def need(ok, reason):
    if not ok:
        raise RuntimeError(reason)

def read(*args):
    return subprocess.check_output(args, cwd=ROOT, timeout=30, stderr=subprocess.DEVNULL).decode().strip()

def quota_check(q, now):
    age = (now - dt.datetime.fromisoformat(q["monitoring_end_utc"])).total_seconds()
    need(0 <= age <= 900, "quota observation expired")
    need(q["status"] == "OBSERVED" and q["project"] == "gen-lang-client-0780907244" and q["model"] == MODEL
         and q["billing_enabled"] is False and q["billing_account_linked"] is False
         and q["monitoring_window_hours"] == 168 and q["pages"] >= 1
         and q["planned_requests"] == 16 and q["reserved_headroom"] == 100
         and type(q["observed_all_api_requests"]) is int and 0 <= q["observed_all_api_requests"] <= 384
         and q["effective_limits"] == {"requests_per_day":500,"requests_per_minute":15,"input_tokens_per_minute":250000}
         and q["live_authorized"] is False and q["provider_calls"] == 0, "free quota guard")

def admit():
    retry = os.environ.get("CLI060_TARGET") == "cli060-ordinary-live-smoke-v1-retry"
    head = read("git","rev-parse","HEAD")
    ref = "refs/heads/" + BRANCH
    need(all(os.environ.get(k)==v for k,v in {
        "GITHUB_ACTIONS":"true","GITHUB_REPOSITORY":REPO,"GITHUB_EVENT_NAME":"workflow_dispatch",
        "GITHUB_REF":ref,"GITHUB_RUN_ATTEMPT":"1","GITHUB_SHA":head,"GITHUB_WORKFLOW_SHA":head,
        "GITHUB_WORKFLOW_REF":f"{REPO}/{WORKFLOW}@{ref}","CLI060_TARGET":"cli060-ordinary-live-smoke-v1-retry" if retry else "cli060-ordinary-live-smoke-v1"}.items()),"CI identity")
    need(not read("git","diff",PIN,head,"--","crates","Cargo.toml","Cargo.lock"),"runtime drift")
    history=json.loads(read("gh","api",f"repos/{REPO}/actions/workflows/google-quota-single-probe.yml/runs?branch={BRANCH}&event=workflow_dispatch&per_page=100"))
    runs=history["workflow_runs"]
    need(history["total_count"]==len(runs)==(2 if retry else 1),"unexpected dispatch history")
    current=[r for r in runs if r["id"]==int(os.environ["GITHUB_RUN_ID"])]
    need(len(current)==1,"current run missing")
    r=current[0]
    need(r["head_sha"]==head and r["run_attempt"]==1 and r["status"]=="in_progress","run identity")
    if retry:
        previous=[r for r in runs if r["id"]==48811506802]
        need(len(previous)==1 and previous[0]["head_sha"]=="03a7b6528d3ae35759833a99f347bea2003866a6" and previous[0]["run_attempt"]==1 and previous[0]["conclusion"]=="failure","prior run identity")
        archive=Path(__file__).with_name("first-observation-48811506802")
        manifest=json.loads((archive/"manifest.json").read_bytes())
        need(manifest["run_id"]==48811506802 and manifest["head"]==previous[0]["head_sha"],"prior manifest identity")
        need(all(hashlib.sha256((archive/name).read_bytes()).hexdigest()==digest for name,digest in manifest["files"].items()),"prior archive changed")
        prior=json.loads((archive/"summary.json").read_bytes())
        events=[json.loads(line) for line in (archive/"known-attempts.jsonl").read_text().splitlines()]
        need(len(prior["cases"])==1 and prior["cases"][0]["complete"] is False and prior["cases"][0]["attempts"]==1 and [e.get("status_code") for e in events if e["event"]=="http_response"]==[503],"prior observation not retry-eligible")
    q=json.loads(Path(__file__).with_name("quota-retry.json" if retry else "quota.json").read_bytes())
    quota_check(q,dt.datetime.now(dt.timezone.utc))
    key=os.environ.get("GEMINI_API_KEY","")
    fingerprint=os.environ.get("ENGINE620_GEMINI_KEY_SHA256","").strip().lower()
    need(bool(key) and hashlib.sha256(key.encode()).hexdigest()==fingerprint,"configured CI credential mismatch")
    return q

def main():
    binary=Path(sys.argv[1]).resolve(strict=True)
    out=Path(sys.argv[2]).resolve()
    out.mkdir(mode=0o700)
    q=admit()
    summary={"scope":"ordinary CLI owner development smoke; not paired, not independent", "candidate":PIN,"model":MODEL,"quality_go":False,"cases":[]}
    (out/"quota.json").write_text(json.dumps(q,indent=2)+"\n")
    try:
        for name,question,args in CASES:
            quota_check(q,dt.datetime.now(dt.timezone.utc))
            env={k:v for k,v in os.environ.items() if k in ("PATH","HOME","TMPDIR","LANG","LC_ALL","GEMINI_API_KEY")}
            env.update({"REASON_HOME":str(out),"REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS":"6000","REASON_GOOGLE_SHARED_PACER_PATH":str(out/"pacer"),"REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH":str(out/(name+"-attempts.jsonl"))})
            cmd=[str(binary),question,"--no-config","--provider","google","--model",MODEL,"--format","json","--max-model-calls","2","--max-tokens","1024","--max-output-tokens","2048","--max-total-tokens","10000","--seed","42","--diagnostic-trace",str(out/(name+"-trace.json"))]+args
            start=time.monotonic()
            row={"id":name,"dispatched":True,"complete":False}
            summary["cases"].append(row)
            (out/"summary.json").write_text(json.dumps(summary,indent=2)+"\n")
            r=subprocess.run(cmd,env=env,stdin=subprocess.DEVNULL,capture_output=True,timeout=180)
            row.update(exit=r.returncode,wall_seconds=round(time.monotonic()-start,3))
            # Synthetic inputs only. Do not retain credential-containing output.
            for data in (r.stdout,r.stderr):
                need(env["GEMINI_API_KEY"].encode() not in data,"credential in output")
            (out/(name+"-stdout.json")).write_bytes(r.stdout)
            (out/(name+"-stderr.txt")).write_bytes(r.stderr)
            x=json.loads(r.stdout)["result"]
            row.update(finalization=x.get("finalization"),usage=x.get("usage"),failure=x.get("failure"),verdict=x.get("final_outcome",{}).get("verdict"))
            events=[json.loads(l) for l in (out/(name+"-attempts.jsonl")).read_text().splitlines()]
            starts=[e for e in events if e["event"]=="attempt_start"]
            replies=[e for e in events if e["event"]=="http_response"]
            row["attempts"]=len(starts)
            need(0<len(starts)<=2 and len(replies)==len(starts) and all(e["attempt"]==1 for e in starts) and all(e["status_code"]==200 for e in replies) and not any(e["event"]=="retry_scheduled" for e in events),"transport/accounting stop")
            need(r.returncode==0 and x.get("output_contract")=="reason-natural-output-v4" and not x.get("rendering_failure"),"CLI execution incomplete")
            u=x["usage"]["run"]
            need(u["model_calls"]==u["provider_attempts"]==len(starts) and type(u["total_tokens"]) is int and u["total_tokens"]<=10000,"usage mismatch")
            row["complete"]=True
    finally:
        (out/"summary.json").write_text(json.dumps(summary,indent=2,ensure_ascii=False)+"\n")
    print(json.dumps(summary,ensure_ascii=False))

if __name__=="__main__":
    main()
