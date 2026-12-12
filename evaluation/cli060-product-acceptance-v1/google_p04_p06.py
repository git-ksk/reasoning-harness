"""Measure P04–P06; preserve both P03 failures."""
import datetime as dt
import hashlib
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import time
from prepare_pair import CANDIDATE, BASELINE, MANIFEST_SHA, verify_inputs, need, sha

HERE = Path(__file__).resolve().parent
REPO = "git-ksk/reasoning-harness"
BRANCH = "test/cli060-ordinary-source-path"
MODEL = "gemini-3.5-flash-lite"
TARGET = "cli060-product-pair-google-p04-p06-v1"
P03_CANDIDATE_SHA = "b1a3c2d9815d5cbcb130c33cb3b7e4b6aa91a47a30fb4d1afe599e9e85a5e424"
NEXT_SHA = "1d7f27ac78ddb00e2638b4bf2cf3687340b2c33621fd11e558f48c4f22898a0d"
REMAINDER_SHA = "a0a5342e97e347656844757929bd5bebee61c13517bba0d907656a9b1c957e91"
ARCHIVE_SHA = "747d0ff002d01c3c52485016fb4a9017d2d7bfa925430585787a9fca56081554"
PAIR_RUN = 48926231095
PAIR_HEAD = "da3ec2a3a8b77dbdcbaf35c97e14ad5e382d47b9"
BINARIES = {"baseline": "f01ee78948ee2d8d810bf939e3c43489e1d21571e0002bdb87f0dc5c2abc7b66",
            "candidate": "4638901be2a40cc3a364650c2fc4d34af29b046be3b1ac7db59d15775bfd8959"}
PRIOR = {48811506802: ("03a7b6528d3ae35759833a99f347bea2003866a6", "failure"),
         48815416468: ("8167dd2f5bc545defe49f78d8550d762ec83a518", "failure"),
         48906885330: ("d5844062523112aa4e22356a058b3df0247ccabc", "failure"),
         48909517077: ("6d720f862c3681af935c4b3d905440c071d2bc81", "success"),
         48917617479: ("2c2f917718280b1db7be1f0307b7682cc7d11cf2", "failure"),
         48920523558: ("33cb7b7caa42191682de1ae036f44df8fc03db72", "failure"),
         48922356547: ("c1b96a03bffb6bd9c62eea7080bf6c72d46f003e", "success"),
         PAIR_RUN: (PAIR_HEAD, "success"),
         48942404511: ("6e1d7bc73b4f09b90f0f25d089d9609b3ae25d7b", "failure"),
         48943628306: ("14990c8e0a97ddf04a4914ec5e0eb0efd58d4f2e", "failure"),
         48944811857: ("b00947dbc806245f116921c930167d355838cc34", "failure"),
         48975746250: ("bd5497d80ea7c0aff614de41102beb3740cd54ad", "failure")}

def read(*args):
    return subprocess.check_output(args, stderr=subprocess.DEVNULL, timeout=30).decode().strip()

def quota(q):
    age = (dt.datetime.now(dt.timezone.utc)-dt.datetime.fromisoformat(q["monitoring_end_utc"])).total_seconds()
    need(0 <= age <= 900 and q["status"] == "OBSERVED" and q["project"] == "gen-lang-client-0780907244"
         and q["model"] == MODEL and q["billing_enabled"] is False and q["billing_account_linked"] is False
         and q["monitoring_window_hours"] == 168 and q["pages"] >= 1 and q["provider_calls"] == 0
         and q["live_authorized"] is False and q["planned_requests"] == 24 and q["reserved_headroom"] == 100
         and q["effective_limits"] == {"requests_per_day":500, "requests_per_minute":15, "input_tokens_per_minute":250000}
         and type(q["observed_all_api_requests"]) is int and 0 <= q["observed_all_api_requests"] <= 376,
         "free quota observation unavailable or expired")

def admit(pair):
    head = read("git", "rev-parse", "HEAD")
    ref = "refs/heads/" + BRANCH
    need(all(os.environ.get(k)==v for k,v in {"GITHUB_ACTIONS":"true", "GITHUB_REPOSITORY":REPO,
        "GITHUB_EVENT_NAME":"workflow_dispatch", "GITHUB_REF":ref, "GITHUB_RUN_ATTEMPT":"1",
        "GITHUB_SHA":head, "GITHUB_WORKFLOW_SHA":head, "GITHUB_WORKFLOW_REF":f"{REPO}/.github/workflows/google-quota-single-probe.yml@{ref}",
        "CLI060_TARGET":TARGET}.items()), "CI identity")
    need(not read("git", "diff", CANDIDATE, head, "--", "crates", "Cargo.toml", "Cargo.lock"), "runtime drift")
    h=json.loads(read("gh","api",f"repos/{REPO}/actions/workflows/google-quota-single-probe.yml/runs?branch={BRANCH}&event=workflow_dispatch&per_page=100"))
    current=int(os.environ["GITHUB_RUN_ID"])
    need(h["total_count"]==len(h["workflow_runs"])==13 and {r["id"] for r in h["workflow_runs"]}==set(PRIOR)|{current},"dispatch history")
    for r in h["workflow_runs"]:
        need(r["run_attempt"]==1,"rerun refused")
        if r["id"]==current:
            need(r["head_sha"]==head and r["status"]=="in_progress","current run")
        else:
            need((r["head_sha"],r["conclusion"])==PRIOR[r["id"]],"prior run drift")
    proof=json.loads((pair/"preparation/pair-preparation.json").read_bytes())
    need(proof["preparation_complete"] is True and proof["live_observations"]==0 and len(proof["slots"])==48
         and proof["corpus_manifest_sha256"]==MANIFEST_SHA,"pair proof")
    for arm, commit in (("baseline",BASELINE),("candidate",CANDIDATE)):
        need(proof["arms"][arm]["source_commit"]==commit and proof["arms"][arm]["binary_sha256"]==BINARIES[arm]
             and sha((pair/("reason-"+arm)).read_bytes())==BINARIES[arm],"binary drift")
    archive=HERE/"google-first-observation-48942404511"
    raw=(archive/"manifest.json").read_bytes()
    need(sha(raw)==ARCHIVE_SHA,"original archive drift")
    manifest=json.loads(raw)
    need(manifest["run_id"]==48942404511 and manifest["head"]==PRIOR[48942404511][0],"original identity")
    need(all(sha((archive/n).read_bytes())==v for n,v in manifest["files"].items()),"original evidence drift")
    first=json.loads((archive/"summary.json").read_bytes())["slots"]
    need(len(first)==1 and first[0]["case"]=="P01" and first[0]["arm"]=="baseline"
         and not first[0]["complete"] and first[0]["exit"]==1 and first[0]["stop"] is None
         and first[0]["attempts"]==2 and first[0]["http_statuses"]==[200,200],"original slot mismatch")
    need(budget_failure(json.loads((archive/"P01-baseline-stdout.json").read_bytes())["result"]),"original budget outcome mismatch")
    need(clean_transport(events(archive/"P01-baseline-attempts.jsonl")),"original transport mismatch")
    archive=HERE/"google-first-remainder-observation-48943628306"
    raw=(archive/"manifest.json").read_bytes()
    need(sha(raw)==REMAINDER_SHA,"remainder archive drift")
    manifest=json.loads(raw)
    need(manifest["run_id"]==48943628306 and manifest["head"]==PRIOR[48943628306][0],"remainder identity")
    need(all(sha((archive/n).read_bytes())==v for n,v in manifest["files"].items()),"remainder evidence drift")
    rows=json.loads((archive/"summary.json").read_bytes())["slots"]
    need([(r["case"],r["arm"]) for r in rows]==[("P01","candidate"),("P02","candidate"),("P02","baseline")],"remainder slot identity")
    for r in rows:
        name=r["case"]+"-"+r["arm"]
        x=json.loads((archive/(name+"-stdout.json")).read_bytes())["result"]
        ev=events(archive/(name+"-attempts.jsonl"))
        need(r["exit"]==0 and r["stop"] is None and clean_transport(ev),"remainder transport")
        validate_complete(x,json.loads((archive/(name+"-trace.json")).read_bytes()),r["arm"],r["attempts"])
    archive=HERE/"google-next-observation-48944811857"
    raw=(archive/"manifest.json").read_bytes()
    need(sha(raw)==NEXT_SHA,"third archive drift")
    manifest=json.loads(raw)
    need(manifest["run_id"]==48944811857 and manifest["head"]==PRIOR[48944811857][0],"third identity")
    need(all(sha((archive/n).read_bytes())==v for n,v in manifest["files"].items()),"third evidence drift")
    rows=json.loads((archive/"summary.json").read_bytes())["slots"]
    need(len(rows)==1 and rows[0]["case"]=="P03" and rows[0]["arm"]=="baseline"
         and rows[0]["complete"] is False and rows[0]["attempts"]==3,"third slot identity")
    need(physical_cap_failure(rows[0],events(archive/"P03-baseline-attempts.jsonl"),
                              (archive/"P03-baseline-stdout.json").read_bytes()),"third cap outcome mismatch")
    archive=HERE/"google-next-remainder-observation-48975746250"
    raw=(archive/"manifest.json").read_bytes()
    need(sha(raw)==P03_CANDIDATE_SHA,"P03 candidate archive drift")
    manifest=json.loads(raw)
    need(manifest["run_id"]==48975746250 and manifest["head"]==PRIOR[48975746250][0],"P03 candidate identity")
    need(all(sha((archive/n).read_bytes())==v for n,v in manifest["files"].items()),"P03 candidate evidence drift")
    rows=json.loads((archive/"summary.json").read_bytes())["slots"]
    need(len(rows)==1 and rows[0]["case"]=="P03" and rows[0]["arm"]=="candidate"
         and rows[0]["complete"] is False and rows[0]["exit"]==1 and rows[0]["stop"] is None
         and rows[0]["attempts"]==2 and clean_transport(events(archive/"P03-candidate-attempts.jsonl")),"P03 candidate slot mismatch")
    need(decode_failure(json.loads((archive/"P03-candidate-stdout.json").read_bytes())["result"],
         json.loads((archive/"P03-candidate-trace.json").read_bytes())) is not None,"P03 candidate decode evidence")
    q=json.loads((HERE/"google-p04-p06-quota.json").read_bytes())
    quota(q)
    key=os.environ.get("GEMINI_API_KEY","")
    need(key and sha(key.encode())==os.environ.get("ENGINE620_GEMINI_KEY_SHA256","").strip().lower(),"credential binding")
    return q,key

def events(path):
    if not path.exists():
        return []
    # While running, ignore only the final unfinished JSONL write.
    raw=path.read_bytes()
    return [json.loads(line) for line in raw.splitlines(keepends=True) if line.endswith(b"\n")]

def capture(cmd, env, out, name, key):
    trace=out/(name+"-trace.json")
    telemetry=out/(name+"-attempts.jsonl")
    env["REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH"]=str(telemetry)
    start=time.monotonic()
    reason=None
    # Pipe output stays private in memory; bounded communicate polling observes
    # non-200/retry events before the old adapter's next paced request.
    p=subprocess.Popen(cmd+["--diagnostic-trace",str(trace)],env=env,cwd=out,stdin=subprocess.DEVNULL,
                       stdout=subprocess.PIPE,stderr=subprocess.PIPE,start_new_session=True)
    try:
        while True:
            try:
                stdout,stderr=p.communicate(timeout=.25)
                break
            except subprocess.TimeoutExpired:
                ev=events(telemetry)
                if any(e["event"] in ("transport_error","retry_scheduled") or
                       (e["event"] in ("http_headers","http_response") and e.get("status_code")!=200) for e in ev):
                    reason="transport or retry stop"
                elif len([e for e in ev if e["event"]=="attempt_start"])>2:
                    reason="unexpected attempt count"
                elif time.monotonic()-start>=180:
                    reason="180s process deadline"
                if reason:
                    os.killpg(p.pid,signal.SIGKILL)
                    stdout,stderr=p.communicate(timeout=5)
                    break
    finally:
        if p.poll() is None:
            os.killpg(p.pid,signal.SIGKILL)
            p.communicate(timeout=5)
    # Never retain any artifact containing the actual configured credential.
    for f in (trace,telemetry):
        if f.exists() and key.encode() in f.read_bytes():
            f.unlink()
            raise RuntimeError("credential in diagnostic")
    need(key.encode() not in stdout+stderr,"credential in process output")
    (out/(name+"-stdout.json")).write_bytes(stdout)
    (out/(name+"-stderr.txt")).write_bytes(stderr)
    return {"exit":p.returncode,"wall_seconds":round(time.monotonic()-start,3),"stop":reason},events(telemetry)

def clean_transport(ev):
    starts=[e for e in ev if e["event"]=="attempt_start"]
    replies=[e for e in ev if e["event"]=="http_response"]
    headers=[e for e in ev if e["event"]=="http_headers"]
    ids=[e["call_id"] for e in starts]
    return (0<len(starts)<=2 and len(set(ids))==len(ids)
            and len(replies)==len(headers)==len(starts)
            and [e["call_id"] for e in replies]==[e["call_id"] for e in headers]==ids
            and all(e["attempt"]==1 and e["model"]==MODEL for e in starts+replies+headers)
            and all(e["status_code"]==200 for e in replies+headers)
            and not any(e["event"] in ("retry_scheduled","transport_error") for e in ev))

def budget_failure(x):
    # Only exact, explicit logical-call exhaustion qualifies; do not
    # classify generic quota, missing usage, timeouts or protocol errors.
    return (x.get("status")=="failed"
            and x.get("failure")=={"failure_class":"usage_budget_exceeded","message":"model call budget exhausted (2/2)"}
            and x.get("remediation",{}).get("task_execution")=="stopped_before_next_model_call"
            and x.get("remediation",{}).get("result_trust")=="no_new_final_result"
            and not x.get("finalization") and not x.get("exposed_text"))

def validate_complete(x,trace,arm,attempts):
    # Published 0.5.5 uses the same trace contract without a completion_status.
    # Only that exact old binary may use the old terminal-state proof.
    need(trace["contract"]=="reason-natural-diagnostic-trace-v1" and trace["provider"]=="google"
         and trace["model"]==MODEL and trace["seed"]==42,"trace identity")
    if arm=="baseline":
        need(trace.get("completion_status","completed")=="completed","old trace not completed")
    else:
        need(trace.get("completion_status")=="completed","candidate trace not completed")
    ev=trace["events"]
    need(bool(ev) and [e["sequence"] for e in ev]==list(range(len(ev)))
         and ev[-1]["kind"]=="finalization_state" and ev[-1]["stage"]=="answer_safety"
         and ev[-1]["result"]==x["finalization"],"terminal output mismatch")
    req=[e for e in ev if e["kind"]=="model_request"]
    resp=[e for e in ev if e["kind"]=="model_response"]
    need(len(req)==len(resp)==attempts and [e["correlation_id"] for e in req]==[e["correlation_id"] for e in resp]
         and not any(e["kind"]=="model_failure" for e in ev)
         and all(e["provider"]=="google" and e["model"]==MODEL for e in resp),"model trace mismatch")
    u=x["usage"]["run"]
    need(x["output_contract"]=="reason-natural-output-v4" and not x.get("rendering_failure")
         and not x.get("failure") and u["model_calls"]==u["provider_attempts"]==attempts
         and type(u["total_tokens"]) is int and 0<=u["total_tokens"]<=10000,"incomplete output or usage")
    for k in ("input_tokens","output_tokens","total_tokens"):
        values=[e["response"]["usage"][k] for e in resp]
        need(all(type(v) is int and v>=0 for v in values) and sum(values)==u[k],"token accounting mismatch")
    return u

def physical_cap_failure(row,ev,stdout):
    # Only the observed pattern: two finished successful calls, then an
    # unmatched third start, killed by the unchanged external cap.
    # Never infer the third request's result or token usage. The full
    # worst-case request reservation is retained and efficiency GO is denied.
    if (row.get("stop")!="unexpected attempt count" or row.get("exit")!=-9
        or stdout.strip() or len(ev)!=7 or not clean_transport(ev[:6])):
        return False
    if [e["event"] for e in ev[:6]]!=["attempt_start","http_headers","http_response"]*2:
        return False
    last=ev[-1]
    return (last["event"]=="attempt_start" and last["attempt"]==1 and last["model"]==MODEL
            and last["call_id"] not in {e["call_id"] for e in ev[:6]})

def decode_failure(x,trace):
    # Only an explicitly identified local initial-candidate decode failure
    # with fully accounted successful responses may continue. Do not accept
    # generic protocol errors, missing usage, or arbitrary partial traces.
    f=x.get("failure",{})
    if (x.get("status")!="failed" or f.get("failure_class")!="protocol"
        or f.get("model_output_diagnostic")!={"origin":"local_model_output_decode","phase":"initial_candidate"}
        or x.get("finalization") or x.get("exposed_text")
        or "provider returned invalid candidate JSON after structured-output fallback:" not in f.get("message","")
        or trace.get("completion_status")!="partial"
        or trace.get("contract")!="reason-natural-diagnostic-trace-v1"
        or trace.get("provider")!="google" or trace.get("model")!=MODEL or trace.get("seed")!=42):
        return None
    ev=trace.get("events",[])
    if ([e["kind"] for e in ev]!=["model_request","model_response"]*2
        or [e["sequence"] for e in ev]!=list(range(4))
        or any(e.get("phase")!="initial_generation" for e in ev)
        or [e.get("attempt") for e in ev]!=[1,1,2,2]
        or len({e.get("correlation_id") for e in ev})!=1):
        return None
    d=x.get("partial_diagnostics",{})
    if (d.get("complete") is not False or d.get("usage_is_lower_bound") is not False
        or d.get("trace_written") is not True or d.get("pending_adapter_generations")!=0):
        return None
    u=d.get("usage",{}).get("run",{})
    if u.get("model_calls")!=1 or u.get("provider_attempts")!=2:
        return None
    for k in ("input_tokens","output_tokens","total_tokens"):
        values=[e["response"]["usage"][k] for e in ev[1::2]]
        if not all(type(v) is int and v>=0 for v in values) or sum(values)!=u.get(k):
            return None
    if not 0<=u["total_tokens"]<=10000:
        return None
    return u

def main():
    pair,out=(Path(x).resolve() for x in sys.argv[1:])
    cases,order=verify_inputs()
    q,key=admit(pair)
    out.mkdir(mode=0o700)
    (out/"quota.json").write_text(json.dumps(q,indent=2)+"\n")
    summary={"scope":"P04–P06 pairs, six unstarted slots; six prior observations retained; not full F1 or independent evaluation",
             "model":MODEL,"provider":"google","binaries":BINARIES,"max_slots":6,
             "reserved_request_starts":24,"pacing_ms":60000,"process_deadline_seconds":180,
             "product_quality_go":False,"slots":[]}
    def save():
        (out/"summary.json").write_text(json.dumps(summary,indent=2,ensure_ascii=False)+"\n")
    save()
    for c,slot in zip(cases[3:6],order[3:6]):
        need(c["id"]==slot["case_id"] and "file" not in c,"first shard identity")
        for arm in slot["arms"]:
            quota(q)
            name=c["id"]+"-"+arm
            row={"case":c["id"],"arm":arm,"complete":False,"dispatched":True}
            summary["slots"].append(row)
            save()
            env={k:v for k,v in os.environ.items() if k in ("PATH","HOME","TMPDIR","LANG","LC_ALL","GEMINI_API_KEY")}
            env.update(REASON_HOME=str(out),REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS="60000",
                       REASON_GOOGLE_SHARED_PACER_PATH=str(out/"pacer"))
            cmd=[str(pair/("reason-"+arm)),c["task"],"--no-config","--provider","google","--model",MODEL,
                 "--format","json","--max-model-calls","2","--max-tokens","1024","--max-output-tokens","2048",
                 "--max-total-tokens","10000","--seed","42"]
            for fact in c["facts"]:
                cmd.extend(["--fact",fact])
            result,ev=capture(cmd,env,out,name,key)
            row.update(result)
            starts=[e for e in ev if e["event"]=="attempt_start"]
            replies=[e for e in ev if e["event"]=="http_response"]
            row["attempts"]=len(starts)
            row["http_statuses"]=[e.get("status_code") for e in ev if e["event"]=="http_headers"]
            save()
            if physical_cap_failure(row,ev,(out/(name+"-stdout.json")).read_bytes()):
                row.update(observed=True,complete=False,product_invalid=True,
                           invalid_reason="physical_attempt_cap_exceeded",
                           usage=None,token_accounting="unavailable_reserved_worst_case",
                           exposed_answer=None,third_request_outcome="unknown")
                save()
                # The slot's full four-start reserve covers this exact cap
                # stop. Do not continue on non-200, retries, timeout, or any
                # other unmatched attempt pattern.
                continue
            need(row["stop"] is None and clean_transport(ev),"transport stop")
            x=json.loads((out/(name+"-stdout.json")).read_bytes())["result"]
            if row["exit"]==1 and len(starts)==2 and budget_failure(x):
                # Observed product invalid, not a correct abstention. Two successful
                # HTTP attempts are known; tokens are absent in the error envelope.
                # Reserve the full slot, retain missing usage, and deny efficiency GO.
                row.update(observed=True,complete=False,product_invalid=True,
                           invalid_reason="logical_call_budget_exhausted",
                           usage=None,token_accounting="unavailable_reserved_worst_case",
                           exposed_answer=None)
                save()
                continue
            if row["exit"]==1 and len(starts)==2 and (out/(name+"-trace.json")).exists():
                measured=decode_failure(x,json.loads((out/(name+"-trace.json")).read_bytes()))
                if measured is not None:
                    row.update(observed=True,complete=False,product_invalid=True,
                               invalid_reason="initial_candidate_decode_failure",
                               usage=measured,exposed_answer=None)
                    save()
                    continue
            need(row["exit"]==0,"unclassified product or operational error")
            trace=json.loads((out/(name+"-trace.json")).read_bytes())
            u=validate_complete(x,trace,arm,len(starts))
            row.update(observed=True,complete=True,product_invalid=False,finalization=x["finalization"],usage=u,verdict=x["final_outcome"]["verdict"])
            save()
    print("Six new product slots observed; semantic scoring remains separate")

if __name__=="__main__":
    main()
