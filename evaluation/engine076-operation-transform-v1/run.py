"""One new assessment; reconstruct the original response prefix without rerolling it."""
import argparse
import datetime as dt
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import urllib.request

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ORIGINAL = HERE.parent / "engine076-operation-l3-v1"
ARCHIVE = HERE.parent / "engine076-operation-l3-v1-first-observation"
RUNTIME = "52bfa59763d99aec9839ff68894528a6b53d87ca"
SOURCE = ROOT / "crates/reasoning-harness-cli/examples/engine074_reference_transform.rs"
SOURCE_SHA = "22a9b2f9086b193e19ec6b2ae5878da4e7e5a9b0f96129b67445277ae6b3fa77"
MANIFEST_SHA = "bc3ede4e3096e91c36e1e18e2d58f0a90f97d114ee852b2bb8cb82ed8c5b5010"
TARGET = "operation-076-assessment"
APPROVAL = "engine076-operation-assessment-1-plus-1"
PRIOR_RUN = 47338634551
PRIOR_HEAD = "30a9d4a9ba113ad92efafb320cd2f5ee9dc0d5da"
spec = importlib.util.spec_from_file_location("operation", ORIGINAL / "run.py")
op = importlib.util.module_from_spec(spec)
spec.loader.exec_module(op)
old, need, digest = op.old, op.need, op.digest

def read(path):
    return json.loads(path.read_text())

def load():
    need(digest(HERE / "manifest.json") == MANIFEST_SHA, "continuation_manifest")
    for name, sha in read(HERE / "manifest.json").items():
        need(digest(HERE / name) == sha, "continuation_file")
    p = read(HERE / "proposed-continuation.json")
    need(p["previous_generation_attempts"] == 22 and p["previous_metadata_attempts"] == 1
         and p["proposed_new_generation_attempts"] == p["proposed_new_metadata_attempts"] == 1
         and p["previous_total_tokens"] == 17299 and p["previous_output_tokens"] == 833
         and p["previous_target_total_tokens"] == 2254 and p["max_total_tokens_target"] == 32192
         and p["max_output_tokens_new_request"] == 1024 and p["retries"] == 0
         and p["paid_fallback"] is False and p["live_authorized"] is False
         and p["model"] == op.MODEL and p["prior_run_id"] == PRIOR_RUN, "continuation_budget")
    need(digest(ARCHIVE / "manifest.json") == p["prior_manifest_sha256"], "archive_manifest")
    m = read(ARCHIVE / "manifest.json")
    need(m["run_id"] == PRIOR_RUN and m["artifact_id"] == p["prior_artifact_id"]
         and m["head"] == PRIOR_HEAD and len(m["files"]) == 45, "archive_identity")
    for name, sha in m["files"].items():
        need(digest(ARCHIVE / name) == sha, "archive_file")
    s = read(ARCHIVE / "engine076-live/summary.json")
    need(s["status"] == "HOLD" and s["completed"] == 8 and s["failure"] is None
         and s["completed_attempts"] == 22 and s["completed_total_tokens"] == 17299
         and s["completed_output_tokens"] == 833 and s["metadata_attempts"] == 1, "archive_summary")
    _, cases = op.plan()
    records = {}
    for case in cases:
        path = ARCHIVE / "engine076-live" / (case["id"] + "-candidate.json")
        d = read(path)
        old.verify_http(path.with_suffix(".http.jsonl"), d["stages"])
        need(d["id"] == case["id"] and d["mode"] == "live" and d["failure"] is None, "prior_result")
        need(old.score(case, d)["structural_pass"] == (case["id"] != "L3-02"), "prior_score")
        records[case["id"]] = d
    prior = ARCHIVE / "engine076-live/L3-02-candidate.json"
    pin = read(HERE / "assessment-request.json")
    need(digest(prior) == p["prior_target_sha256"] and records["L3-02"]["observation"]["transform_rejected"]
         and [s["stage"] for s in records["L3-02"]["stages"]] == ["binding","qualification","translation"]
         and pin["request_sha256"] == p["assessment_request_sha256"]
         and pin["request"]["max_tokens"] == 1024 and pin["stage"] == "assessment", "prior_target")
    return p, cases, records, pin

def adapted_source():
    need(digest(SOURCE) == SOURCE_SHA, "historical_client_pin")
    source = SOURCE.read_text()
    # Keep the historical transport, request reconstruction and safety checks.
    # Only this successor's identity and exact captured prefix cardinalities differ.
    import re
    source, n = re.subn(r'const TAG: &str = "[^"]+";', 'const TAG: &str = "' + op.BRANCH + '";', source)
    need(n == 1, "client_identity")
    changes = [
        ('let targeted = matches!(input.case.id.as_str(), "L3-06" | "L3-07");', 'let targeted = input.case.id == "L3-02";'),
        ('let expected_len = if targeted { 3 } else { 2 };', 'let expected_len = if targeted { 3 } else if input.case.id == "L3-01" { 4 } else { 2 };'),
        ('let required = if targeted { 4 } else { 2 };', 'let required = if targeted { 4 } else { expected_len };'),
        ('"ENGINE074_REFERENCE_ADMITTED"', '"ENGINE076_OPERATION_ASSESSMENT_ADMITTED"'),
    ]
    for a,b in changes:
        need(source.count(a) == 1, "client_delta")
        source = source.replace(a,b)
    return source.encode()

def runtime_check():
    subprocess.run(["git","diff","--quiet",RUNTIME,"HEAD","--","crates","Cargo.toml","Cargo.lock"],cwd=ROOT,check=True)
    subprocess.run(["git","diff","--quiet","HEAD","--","crates","Cargo.toml","Cargo.lock"],cwd=ROOT,check=True)

def build(out):
    load()
    runtime_check()
    out.mkdir(parents=True, exist_ok=False)
    example = SOURCE.with_name("engine076_assessment_tmp.rs")
    need(not example.exists(), "existing_example")
    src = adapted_source()
    env = {k: os.environ[k] for k in ("PATH","HOME","CARGO_HOME","RUSTUP_HOME","TMPDIR","SystemRoot") if k in os.environ}
    with tempfile.TemporaryDirectory(prefix="rh076-assessment-target-") as target:
        env.update(CARGO_TARGET_DIR=target,CARGO_NET_OFFLINE="true",CARGO_INCREMENTAL="0",CARGO_PROFILE_DEV_DEBUG="0",CARGO_BUILD_JOBS="4")
        # Only remove an example created by this invocation.
        owned = False
        try:
            with example.open("xb") as f:
                owned = True
                f.write(src)
            subprocess.run(["cargo","build","--locked","--offline","-p","reasoning-harness-cli","--example",example.stem],cwd=ROOT,env=env,check=True,timeout=600)
            binary = out/"client"
            binary.write_bytes((Path(target)/"debug/examples"/example.stem).read_bytes())
            binary.chmod(0o700)
        finally:
            if owned:
                example.unlink()
    old.write_new(out/"build.json", {"head":op.git("rev-parse","HEAD"),"runtime":RUNTIME,"source_sha256":hashlib.sha256(src).hexdigest(),"binary_sha256":digest(binary)})

def build_proof(out):
    runtime_check()
    proof = read(out/"build.json")
    need(proof == {"head":op.git("rev-parse","HEAD"),"runtime":RUNTIME,
                  "source_sha256":hashlib.sha256(adapted_source()).hexdigest(),"binary_sha256":digest(out/"client")}, "build_proof")
    return proof

def invoke(binary,out,c,prior,pin,mode,key=None,timeout=600):
    stem=c["id"]
    payload={"case":{k:v for k,v in c.items() if k in old.INPUT_FIELDS},
             "prefix":prior["stages"],"expected_assessment":pin if mode=="live" else None,
             "prior_elapsed_ms":prior["elapsed_ms"]}
    env={k:os.environ[k] for k in ("PATH","HOME","TMPDIR","SystemRoot") if k in os.environ}
    if mode=="live":
        need(stem=="L3-02" and key and pin, "only_new_assessment")
        env.update({k:os.environ[k] for k in ("GITHUB_ACTIONS","GITHUB_REF_NAME","GITHUB_RUN_ATTEMPT")})
        env.update(GEMINI_API_KEY=key,ENGINE076_OPERATION_ASSESSMENT_ADMITTED="1",
                   REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS="30000",
                   REASON_GOOGLE_SHARED_PACER_PATH=str(out/"pacer"),
                   REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH=str(out/(stem+".http.jsonl")),
                   ENGINE074_REFERENCE_STAGE_JOURNAL=str(out/(stem+".stages.jsonl")))
    result=subprocess.run([str(binary),mode],input=json.dumps(payload),text=True,stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL,env=env,timeout=timeout)
    d=json.loads(result.stdout)
    old.write_new(out/(stem+".json"),d)
    need(result.returncode==0 and d["mode"]==mode and d["id"]==stem and d["failure"] is None,"client_failure")
    stages=d["stages"]
    need(stages[:len(prior["stages"])]==[dict(s,replayed=True) for s in prior["stages"]],"prefix_drift")
    if stem=="L3-02":
        need(len(stages)==4,"new_stage_count")
        last=stages[-1]
        if mode=="offline":
            need({k:v for k,v in last.items() if k!="scripted"}==pin and "scripted" in last and "response" not in last,"offline_pin")
        else:
            need({k:v for k,v in last.items() if k not in {"response","elapsed_ms"}}==pin,"live_pin")
            old.verify_http(out/(stem+".http.jsonl"),[last])
            journal=[json.loads(l) for l in (out/(stem+".stages.jsonl")).read_text().splitlines()]
            need([x["event"] for x in journal]==["replay"]*3+["dispatch","response"]
                 and [x["record"] for x in journal[:3]]==stages[:3]
                 and journal[3]["record"]==pin and journal[4]["record"]==last,"dispatch_journal")
            usage=last["response"]["usage"]
            need(usage["output_tokens"]<=1024 and d["total_tokens"]==prior["total_tokens"]+usage["total_tokens"]<=32192
                 and d["output_tokens"]==prior["output_tokens"]+usage["output_tokens"]<=4096
                 and 17299+usage["total_tokens"]<=257536 and 833+usage["output_tokens"]<=32768,"combined_usage")
    else:
        need(len(stages)==len(prior["stages"]) and d["observation"]==prior["observation"],"unaffected_drift")
    return old.score(c,d)

def preflight(build_dir,out):
    _,cases,records,pin=load()
    proof=build_proof(build_dir)
    out.mkdir(parents=True,exist_ok=False)
    rows=[]
    for c in cases:
        score=invoke(build_dir/"client",out,c,records[c["id"]],pin,"offline")
        need(score["structural_pass"],"offline_structural")
        rows.append(dict(id=c["id"],**score))
    old.write_new(out/"preflight.json",{"proof":proof,"status":"PASS","rows":rows,"provider_calls":0,"new_assessment":pin})

def admit(env,att,proof,now):
    need(env.get("GITHUB_ACTIONS")=="true" and env.get("GITHUB_EVENT_NAME")=="workflow_dispatch"
         and env.get("GITHUB_REF")=="refs/heads/"+op.BRANCH and env.get("GITHUB_REF_NAME")==op.BRANCH
         and env.get("GITHUB_REPOSITORY")==op.REPO and env.get("GITHUB_RUN_ATTEMPT")=="1"
         and env.get("ENGINE076_TARGET")==TARGET and env.get("GITHUB_SHA")==proof["head"]
         and env.get("GITHUB_WORKFLOW_REF")==op.REPO+"/"+op.WORKFLOW+"@refs/heads/"+op.BRANCH,"ci_identity")
    need(att.get("approval")==APPROVAL and att.get("head")==proof["head"]
         and att.get("plan_sha256")==digest(HERE/"proposed-continuation.json")
         and att.get("assessment_request_sha256")==read(HERE/"assessment-request.json")["request_sha256"]
         and att.get("model")==op.MODEL and att.get("prior_run_id")==PRIOR_RUN
         and att.get("credential_binding")=="unchanged_ci_fingerprint_47157903109"
         and att.get("credential_metadata_unchanged") is True,"approval_identity")
    checked,expires=(dt.datetime.fromisoformat(att[k]) for k in ("checked_utc","expires_utc"))
    need(checked.tzinfo is not None and expires.tzinfo is not None and checked<=now<expires
         and (expires-checked).total_seconds()<=3600,"expiry")
    need(att.get("billing_enabled") is False and att.get("billing_account_linked") is False
         and att.get("pages_complete") is True and att.get("monitoring_window_hours",0)>=25
         and att.get("free_requests_per_day")==500 and att.get("free_requests_per_minute")==15
         and att.get("free_input_tokens_per_minute")==250000,"free_quota")
    used=att.get("observed_all_api_requests")
    need(type(used) is int and 0<=used and used+2+100<=500,"quota_reserve")
    return expires

def history(env,data):
    rows=data["workflow_runs"]
    need(data["total_count"]==len(rows)==2,"dispatch_history")
    by_id={r["id"]:r for r in rows}
    need(set(by_id)=={PRIOR_RUN,int(env["GITHUB_RUN_ID"])},"dispatch_identity")
    prior=by_id[PRIOR_RUN]
    need(prior["head_sha"]==PRIOR_HEAD and prior["status"]=="completed" and prior["conclusion"]=="failure","prior_run")
    current=by_id[int(env["GITHUB_RUN_ID"])]
    need(current["head_sha"]==env["GITHUB_SHA"] and current["status"]=="in_progress","current_run")
    need(all(r["run_attempt"]==1 and r["head_branch"]==op.BRANCH and r["event"]=="workflow_dispatch"
             and r["path"].split("@",1)[0]==op.WORKFLOW for r in rows),"route_identity")

def live(build_dir,out,pre):
    p,cases,records,pin=load()
    proof=build_proof(build_dir)
    need(pre["proof"]==proof and pre["status"]=="PASS" and pre["provider_calls"]==0
         and pre["new_assessment"]==pin and len(pre["rows"])==4 and all(r["structural_pass"] for r in pre["rows"]),"preflight")
    att=json.loads(os.environ.pop("ENGINE076_OPERATION_L3_ADMISSION_JSON","{}"))
    expires=admit(os.environ,att,proof,op.utc())
    runs=json.loads(subprocess.check_output(["gh","api",f"repos/{op.REPO}/actions/workflows/google-quota-single-probe.yml/runs",
        "--method","GET","-f","branch="+op.BRANCH,"-f","event=workflow_dispatch","-f","per_page=100"],stderr=subprocess.DEVNULL))
    history(os.environ,runs)
    key=os.environ.pop("GEMINI_API_KEY","")
    need(op.key_bound(key,os.environ.pop("ENGINE620_GEMINI_KEY_SHA256","")),"credential_binding")
    out.mkdir(parents=True,exist_ok=False)
    failure="incomplete"
    score=None
    metadata=0
    started=time.monotonic()
    try:
        need((expires-op.utc()).total_seconds()>60,"expiry")
        url="https://generativelanguage.googleapis.com/v1beta/models/"+op.MODEL
        old.write_new(out/"metadata-dispatch.json",{"attempt":1,"model":op.MODEL})
        metadata=1
        with urllib.request.build_opener(old.NoRedirect()).open(urllib.request.Request(url,headers={"x-goog-api-key":key,"Accept":"application/json"}),timeout=20) as response:
            raw=response.read(1000001)
            need(response.status==200 and response.geturl()==url and len(raw)<=1000000,"metadata")
        meta=json.loads(raw)
        need(meta.get("name")=="models/"+op.MODEL and meta.get("version")==p["required_model_revision"],"model_revision")
        old.write_new(out/"admission.json",{"head":proof["head"],"run_id":int(os.environ["GITHUB_RUN_ID"]),"revision":meta["version"],"existing_ci_fingerprint_matched":True,"billing_disabled_attested":True,"prior_run_id":PRIOR_RUN})
        time.sleep(30)
        remaining=min(600-(time.monotonic()-started),(expires-op.utc()).total_seconds())
        need(remaining>0,"deadline")
        c=next(x for x in cases if x["id"]=="L3-02")
        score=invoke(build_dir/"client",out,c,records[c["id"]],pin,"live",key,remaining)
        need(time.monotonic()-started<=600 and op.utc()<expires,"deadline")
        failure=None if score["structural_pass"] else "assessment_not_accepted"
    except Exception:
        failure="incomplete_or_invalid_observation"
    usage=old.observed_usage(out)
    if not failure and not (usage["http_attempts_observed"]==1 and usage["usage_complete"]):
        failure="new_usage_incomplete_or_over_cap"
    old.write_new(out/"summary.json",{"status":"REVIEW_REQUIRED" if not failure else "HOLD",
        "failure":failure,"row":score,"metadata_attempts":metadata,"new_usage":usage,
        "combined_generation_attempts":22+usage["http_attempts_observed"],
        "combined_known_total_tokens":17299+usage["known_total_tokens_lower_bound"],
        "note":"Fixed prefix continuation, not a fresh paired cohort or release authority."})
    return int(bool(failure))

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("mode",choices=["build","preflight","live"])
    parser.add_argument("--build-dir",type=Path,required=True)
    parser.add_argument("--out",type=Path)
    parser.add_argument("--preflight",type=Path)
    a=parser.parse_args()
    try:
        if a.mode=="build": build(a.build_dir.resolve())
        elif a.mode=="preflight": preflight(a.build_dir.resolve(),a.out.resolve())
        else: return live(a.build_dir.resolve(),a.out.resolve(),read(a.preflight))
        return 0
    except Exception:
        print("HOLD: continuation admission or contract failed; do not retry automatically",file=sys.stderr)
        return 1
if __name__=="__main__":
    raise SystemExit(main())
