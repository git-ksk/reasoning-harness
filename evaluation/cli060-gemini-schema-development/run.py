"""Development-only paired replay on already-consumed cases; never release evidence."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "cli060-product-acceptance-v1"))
import google_p04_p06 as base
from prepare_pair import need, sha, verify_inputs

REPO = base.REPO
BRANCH = "fix/675-gemini-candidate-schema"
TARGET = "cli060-gemini-schema-development-v1"
SOURCE = "879d9c8eed26863cc4771d34065588703bc8c74d"
MERGE = "2b48906dbeae11173e006ac4d89fbd910db9d176"
BUILD_RUN = 49046475211
PACKAGE_SHA = "1b11f1f860eb6c9b948e44059b17963f25e4cb8c43ff3ac049c8e24aef86ac03"
BINARIES = {"before":base.BINARIES["candidate"], "after":"71c7e691fef4707b28049ba09f4a69d031a514194a01f3374e2965650f102656"}
# Consumed observations only, fixed alternating order. No holdout claims.
SLOTS = [("P03","before"),("P03","after"),("P04","after"),("P04","before"),("P06","before"),("P06","after")]
GOLD = {"P03":"fd.extension_flag = --extension",
        "P04":"fd.command_batch_flag = --exec-batch; fd.serial_execution_flag = --threads=1",
        "P06":"uv.revalidate_all_flag = --refresh"}

def verify_first_transport_stop():
    archive=HERE/"first-transport-stop-49048928178"
    raw=(archive/"manifest.json").read_bytes()
    need(sha(raw)=="fe36f1a98d4cba6cca9e9d30f6abc5727c9741c822e95adcf44115f36fdad193","first transport manifest drift")
    m=json.loads(raw)
    need(m["run_id"]==49048928178 and m["head"]=="9d123d612505b12d7b8617f967acfe698fac2997"
         and all(sha((archive/n).read_bytes())==v for n,v in m["files"].items()),"first transport archive drift")
    rows=json.loads((archive/"summary.json").read_bytes())["slots"]
    need(len(rows)==1 and rows[0]["case"]=="P03" and rows[0]["arm"]=="before"
         and rows[0]["observed"] is False and rows[0]["attempts"]==1
         and rows[0]["exit"]==1 and rows[0]["http_statuses"]==[503],"first stop slot identity")
    ev=base.events(archive/"P03-before-attempts.jsonl")
    need([e["event"] for e in ev]==["attempt_start","http_headers","http_response"]
         and len({e["call_id"] for e in ev})==1 and all(e["model"]==base.MODEL and e["attempt"]==1 for e in ev)
         and ev[1]["status_code"]==ev[2]["status_code"]==503
         and ev[2]["error_class"]=="provider_unavailable","not an isolated HTTP 503")
    x=json.loads((archive/"P03-before-stdout.json").read_bytes())["result"]
    need(x["failure"]["failure_class"]=="usage_budget_unmeasurable"
         and x["remediation"]["result_trust"]=="no_new_final_result"
         and not x.get("finalization") and not x.get("exposed_text"),"first stop result trust")

def admit(pair, package, out):
    head = base.read("git","rev-parse","HEAD")
    ref = "refs/heads/" + BRANCH
    need(all(os.environ.get(k)==v for k,v in {
        "GITHUB_ACTIONS":"true","GITHUB_REPOSITORY":REPO,"GITHUB_EVENT_NAME":"workflow_dispatch",
        "GITHUB_REF":ref,"GITHUB_RUN_ATTEMPT":"1","GITHUB_SHA":head,"GITHUB_WORKFLOW_SHA":head,
        "GITHUB_WORKFLOW_REF":f"{REPO}/.github/workflows/google-quota-single-probe.yml@{ref}",
        "CLI060_TARGET":TARGET}.items()),"CI identity")
    need(not base.read("git","diff",SOURCE,head,"--","crates","Cargo.toml","Cargo.lock"),"runtime drift")
    history=json.loads(base.read("gh","api",f"repos/{REPO}/actions/workflows/google-quota-single-probe.yml/runs?branch={BRANCH}&event=workflow_dispatch&per_page=100"))
    current=int(os.environ["GITHUB_RUN_ID"])
    need(history["total_count"]==len(history["workflow_runs"])==2
         and {r["id"] for r in history["workflow_runs"]}=={49048928178,current},"one fresh recovery only")
    for r in history["workflow_runs"]:
        need(r["run_attempt"]==1,"reruns refused")
        if r["id"]==current:
            need(r["head_sha"]==head and r["status"]=="in_progress","run identity")
        else:
            need(r["head_sha"]=="9d123d612505b12d7b8617f967acfe698fac2997"
                 and r["conclusion"]=="failure" and r["status"]=="completed","first run identity")
    verify_first_transport_stop()
    for run,source,event in [(base.PAIR_RUN,base.PAIR_HEAD,"workflow_dispatch"),(BUILD_RUN,SOURCE,"pull_request")]:
        r=json.loads(base.read("gh","api",f"repos/{REPO}/actions/runs/{run}"))
        need(r["head_sha"]==source and r["event"]==event and r["conclusion"]=="success" and r["run_attempt"]==1,"build identity")
    proof=json.loads((pair/"preparation/pair-preparation.json").read_bytes())
    need(proof["preparation_complete"] is True and proof["live_observations"]==0
         and proof["arms"]["candidate"]["source_commit"]==base.CANDIDATE
         and proof["arms"]["candidate"]["binary_sha256"]==BINARIES["before"],"before preparation")
    need(sha((pair/"reason-candidate").read_bytes())==BINARIES["before"],"before hash")
    need(sha(package.read_bytes())==PACKAGE_SHA,"after package hash")
    with tarfile.open(package) as t:
        data=t.extractfile("reason-v0.5.4-linux-x86_64/reason").read()
    need(sha(data)==BINARIES["after"],"after binary hash")
    after=package.parent/"reason-after"
    after.write_bytes(data);after.chmod(0o755)
    q=json.loads((HERE/"recovery-quota.json").read_bytes());base.quota(q)
    key=os.environ.get("GEMINI_API_KEY","")
    need(key and sha(key.encode())==os.environ.get("ENGINE620_GEMINI_KEY_SHA256","").strip().lower(),"credential binding")
    return q,key,{"before":pair/"reason-candidate","after":after}

def complete(x,t,n):
    # Both are modern candidates. A successful fallback is one logical call
    # but two physical attempts; count distinct correlations, not requests.
    need(t["completion_status"]=="completed" and t["contract"]=="reason-natural-diagnostic-trace-v1"
         and t["provider"]=="google" and t["model"]==base.MODEL and t["seed"]==42,"trace identity")
    ev=t["events"]
    need([e["sequence"] for e in ev]==list(range(len(ev))) and ev[-1]["kind"]=="finalization_state"
         and ev[-1]["stage"]=="answer_safety" and ev[-1]["result"]==x["finalization"],"terminal state")
    req=[e for e in ev if e["kind"]=="model_request"];resp=[e for e in ev if e["kind"]=="model_response"]
    sig=lambda e:(e["correlation_id"],e["attempt"],e["phase"])
    need(len(req)==len(resp)==n and [sig(e) for e in req]==[sig(e) for e in resp]
         and not any(e["kind"]=="model_failure" for e in ev)
         and all(e["provider"]=="google" and e["model"]==base.MODEL for e in req+resp),"trace calls")
    u=x["usage"]["run"]
    need(x["output_contract"]=="reason-natural-output-v4" and not x.get("failure") and not x.get("rendering_failure")
         and u["provider_attempts"]==n and u["model_calls"]==len({e["correlation_id"] for e in req}),"usage contract")
    for k,limit in [("input_tokens",10000),("output_tokens",2048),("total_tokens",10000)]:
        values=[e["response"]["usage"][k] for e in resp]
        need(all(type(v) is int and v>=0 for v in values) and sum(values)==u[k] and 0<=u[k]<=limit,"usage accounting")
    return u

def main():
    pair,package,out=(Path(x).resolve() for x in sys.argv[1:])
    cases,_=verify_inputs();cases={c["id"]:c for c in cases}
    q,key,bins=admit(pair,package,out)
    out.mkdir(mode=0o700)
    (out/"quota.json").write_text(json.dumps(q,indent=2)+"\n")
    summary={"scope":"consumed development replay; no product or independent acceptance",
             "model":base.MODEL,"before_source":base.CANDIDATE,"after_source":SOURCE,
             "after_build_merge":MERGE,"binaries":BINARIES,"reserved_request_starts":24,
             "product_quality_go":False,"prior_transport_stop":49048928178,"slots":[]}
    def save():
        (out/"summary.json").write_text(json.dumps(summary,indent=2)+"\n")
    save()
    for case,arm in SLOTS:
        base.quota(q)
        c=cases[case];need("file" not in c,"unexpected input")
        name=case+"-"+arm;row={"case":case,"arm":arm,"observed":False}
        summary["slots"].append(row);save()
        env={k:v for k,v in os.environ.items() if k in ("PATH","HOME","TMPDIR","LANG","LC_ALL","GEMINI_API_KEY")}
        env.update(REASON_HOME=str(out),REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS="60000",REASON_GOOGLE_SHARED_PACER_PATH=str(out/"pacer"))
        cmd=[str(bins[arm]),c["task"],"--no-config","--provider","google","--model",base.MODEL,"--format","json",
             "--max-model-calls","2","--max-tokens","1024","--max-output-tokens","2048","--max-total-tokens","10000","--seed","42"]
        for fact in c["facts"]:cmd.extend(["--fact",fact])
        result,ev=base.capture(cmd,env,out,name,key)
        row.update(result);n=sum(e["event"]=="attempt_start" for e in ev)
        row.update(attempts=n,http_statuses=[e.get("status_code") for e in ev if e["event"]=="http_headers"]);save()
        need(row["stop"] is None and base.clean_transport(ev),"transport/cap stop")
        x=json.loads((out/(name+"-stdout.json")).read_bytes())["result"]
        t=json.loads((out/(name+"-trace.json")).read_bytes())
        if row["exit"]==1:
            u=base.decode_failure(x,t)
            need(u is not None,"unexpected failure")
            row.update(observed=True,initial_candidate_valid=False,first_pass_valid=False,correct=False,usage=u,invalid_reason="initial_candidate_decode_failure")
        else:
            need(row["exit"]==0,"unexpected exit")
            u=complete(x,t,n)
            initial=[e for e in t["events"] if e["kind"]=="model_request" and e["phase"]=="initial_generation"]
            need(len(initial) in (1,2),"initial generation count")
            f=x["finalization"];exposed=x.get("exposed_text",{})
            # Exact canonical key/value comparison; order-insensitive only
            # for the two required factual groups. No internal-only credit.
            actual=f.get("text","")
            correct=(f["status"]=="grounded_answer" and f["factual_claim_coverage"]==1.0
                     and sorted(actual.split("; "))==sorted(GOLD[case].split("; "))
                     and exposed=={"policy_id":"harness-canonical-exposed-text-v1","renderer_text_exposed":False})
            row.update(observed=True,initial_candidate_valid=True,first_pass_valid=len(initial)==1,correct=correct,
                       usage=u,finalization=f,exposed_text=exposed)
        row["initial_responses"]=[{k:e["response"].get(k) for k in ("finish_reason","bytes","structured","usage")} for e in t["events"]
                                  if e["kind"]=="model_response" and e["phase"]=="initial_generation"]
        save()
    print("Six development observations complete; no release authority.")

if __name__=="__main__":
    main()
