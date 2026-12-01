#!/usr/bin/env python3
"""Focused successor, not a fresh cohort. Only two previously undispatched assessments."""
import argparse
import hashlib
import hmac
import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
import urllib.request

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parent.parent
OLD = ROOT.parent / "engine074-reference-resume-v1"
spec = importlib.util.spec_from_file_location("historical", OLD / "run.py")
historical = importlib.util.module_from_spec(spec)
spec.loader.exec_module(historical)
need, digest, write_new = historical.need, historical.digest, historical.write_new
TAG = "eval-engine074-reference-transform-v2"
WORKFLOW = "engine074-reference-transform-v2"
MODEL = historical.MODEL
TARGETS = {"L3-06", "L3-07"}
CLIENT = "crates/reasoning-harness-cli/examples/engine074_reference_transform.rs"


def load(binary):
    plan = json.loads((ROOT / "policy.json").read_text())
    need(plan["tag"] == TAG and plan["model"] == MODEL, "plan_identity")
    need(set(plan["assessment_request_sha256"]) == TARGETS and all(re.fullmatch(r"[0-9a-f]{64}", x) for x in plan["assessment_request_sha256"].values()), "assessment_request_pin")
    need(plan["runtime"] == "3b2af66ba5d941c7707ca93be6003fb3df894a06"
         and plan["max_new_generation_calls"] == 2
         and plan["historical_attempts"] == 35
         and plan["max_combined_generation_calls"] == 64
         and plan["historical_known_tokens"] == 29230
         and plan["historical_failed_attempt_token_reserve"] == 7397
         and plan["max_output_tokens_per_call"] == 1024
         and plan["max_output_tokens_per_arm"] == 4096
         and plan["max_total_tokens_per_arm"] == 32192
         and plan["max_arm_seconds"] == 2700
         and plan["min_interval_ms"] == 30000, "budget_pin")
    subprocess.check_call(["git", "diff", "--quiet", plan["runtime"], "HEAD", "--",
        "crates/reasoning-harness-core", "crates/reasoning-harness-providers",
        "crates/reasoning-harness-cli/src", "Cargo.toml", "Cargo.lock"], cwd=REPO)
    subprocess.check_call(["git", "diff", "--quiet", "HEAD", "--",
        "crates/reasoning-harness-core", "crates/reasoning-harness-providers",
        "crates/reasoning-harness-cli/src", CLIENT, "Cargo.toml", "Cargo.lock"], cwd=REPO)
    need(digest(REPO / CLIENT) == plan["client_sha256"], "client_pin")
    need(digest(OLD / "cases.json") == plan["cases_sha256"] == digest(ROOT.parent / "engine074-reference-v1/cases.json"), "fixture_pin")
    need(digest(ROOT / "prior-manifest.json") == plan["manifest_sha256"], "manifest_pin")
    m = json.loads((ROOT / "prior-manifest.json").read_text())
    prior = ROOT / "prior-resume"
    need(m["run_id"] == 46761785316 and m["artifact_id"] == 15549740363
         and m["head"] == "07c16e0c93a1cc3e26dfd8e98df5562b3db1c784", "historical_identity")
    need(set(m["files"]) == {f.name for f in prior.iterdir()} and
         all(digest(prior / n) == h for n, h in m["files"].items()), "history_integrity")
    old_prior = OLD / "prior-v2"
    need(digest(old_prior / "manifest.json") == plan["prior_v2_manifest_sha256"], "v2_manifest_pin")
    old_m = json.loads((old_prior / "manifest.json").read_text())
    need(all(digest(old_prior / n) == h for n,h in old_m["files"].items()), "v2_integrity")
    summary = json.loads((prior / "summary.json").read_text())
    need(summary["status"] == "HOLD" and summary["failure"] is None and summary["completed"] == 16
         and summary["missing"] == [] and summary["combined_attempts_observed"] == 35
         and summary["combined_known_total_tokens_lower_bound"] == 29230
         and summary["historical_unknown_usage_attempts"] == 1, "prior_summary")
    receipt = json.loads((prior / "admission.json").read_text())
    need(receipt["status"] == "PASS" and receipt["billing_disabled_attested"] is True
         and receipt["key_fingerprint_matched"] is True
         and receipt["attestation"] == plan["billing_attestation"], "prior_admission")
    need(historical.observed_usage(prior) == summary["continuation_usage"], "prior_usage")
    cases = json.loads((OLD / "cases.json").read_text())
    records = {}
    for c in cases:
        path = (old_prior / "live" if c["id"] in {"L3-01","L3-02"} else prior) / (c["id"] + "-candidate.json")
        d = json.loads(path.read_text())
        need(d["id"] == c["id"] and d["failure"] is None and d["mode"] == "live", "prior_candidate")
        historical.verify_http(path.with_suffix(".http.jsonl"), d["stages"])
        targeted = c["id"] in TARGETS
        need([s["stage"] for s in d["stages"]] == (["binding","qualification","translation"] if targeted else ["binding","qualification"]), "prior_stages")
        outcome = historical.score(c,d)
        need(outcome["structural_pass"] == (not targeted), "prior_score")
        if targeted:
            need(d["observation"]["transform_rejected"] is True and outcome["admitted"] and not outcome["displayed"], "prior_transform")
        records[c["id"]] = d
    proof = {"head":subprocess.check_output(["git","rev-parse","HEAD"],cwd=REPO,text=True).strip(),
             "runtime":plan["runtime"],"binary_sha256":digest(binary),"client_sha256":plan["client_sha256"],
             "manifest_sha256":plan["manifest_sha256"],"policy_sha256":digest(ROOT/"policy.json")}
    return plan,cases,records,proof


def invoke(binary,out,c,prior,mode,pin=None,key=None):
    stem=c["id"]
    payload={"case":{k:v for k,v in c.items() if k in historical.INPUT_FIELDS},"prefix":prior["stages"],
             "expected_assessment":pin,"prior_elapsed_ms":prior["elapsed_ms"]}
    env={k:os.environ[k] for k in ("PATH","HOME","TMPDIR","SystemRoot") if k in os.environ}
    if mode=="live":
        env.update({k:os.environ[k] for k in ("GITHUB_ACTIONS","GITHUB_REF_NAME","GITHUB_RUN_ATTEMPT")})
        env.update({"GEMINI_API_KEY":key,"ENGINE074_REFERENCE_ADMITTED":"1",
                    "REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS":"30000",
                    "REASON_GOOGLE_SHARED_PACER_PATH":str(out/"pacer"),
                    "REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH":str(out/(stem+".http.jsonl")),
                    "ENGINE074_REFERENCE_STAGE_JOURNAL":str(out/(stem+".stages.jsonl"))})
    p=subprocess.run([str(binary),mode],input=json.dumps(payload),text=True,capture_output=True,env=env,timeout=2705)
    try: result=json.loads(p.stdout)
    except ValueError: result={"id":stem,"failure":"capture_failure"}
    write_new(out/(stem+".json"),result)
    need(p.returncode==0 and result.get("failure") is None and result.get("mode")==mode,"client_failure")
    stages=result["stages"]
    need(stages[:len(prior["stages"])]==[{**s,"replayed":True} for s in prior["stages"]],"prefix_drift")
    targeted=stem in TARGETS
    need(len(stages)==(4 if targeted else 2),"stage_count")
    outcome=historical.score(c,result)
    if targeted:
        stage=stages[-1]
        need(stage["stage"]=="assessment","stage_identity")
        if mode=="offline":
            need("scripted" in stage and "response" not in stage,"offline_assessment")
        else:
            need({k:v for k,v in stage.items() if k not in {"response","elapsed_ms"}}==pin,"assessment_pin")
            historical.verify_http(out/(stem+".http.jsonl"),[stage])
            journal=[json.loads(line) for line in (out/(stem+".stages.jsonl")).read_text().splitlines()]
            need([x["event"] for x in journal]==["replay"]*3+["dispatch","response"]
                 and [x["record"] for x in journal[:3]]==stages[:3] and journal[3]["record"]==pin
                 and journal[4]["record"]==stage,"new_dispatch_journal")
    else:
        need(result["observation"]==prior["observation"],"unaffected_finalization_drift")
    return result,outcome


def admission(plan,proof,out):
    need(os.environ.get("GITHUB_ACTIONS")=="true" and os.environ.get("GITHUB_EVENT_NAME")=="push"
         and os.environ.get("GITHUB_REF_NAME")==TAG and os.environ.get("GITHUB_REF_TYPE")=="tag"
         and os.environ.get("GITHUB_RUN_ATTEMPT")=="1" and os.environ.get("GITHUB_SHA")==proof["head"],"one_shot_ci")
    att=plan["billing_attestation"]
    need(att["billing_enabled"] is False and att["pages_complete"] is True
         and historical.parse_time(att["checked_utc"]) <= historical.utc() < historical.parse_time(att["expires_utc"]),"billing_attestation_expired")
    need(att["free_requests_per_day"]==500 and att["free_requests_per_minute"]==15
         and att["free_input_tokens_per_minute"]==250000
         and plan["additional_observed_requests_since_attestation"]==28
         and plan["unobserved_usage_reserve_requests"]==100
         and att["observed_all_api_requests"]+28+100+2+1<=500,"free_quota")
    repo=os.environ["GITHUB_REPOSITORY"]; run_id=int(os.environ["GITHUB_RUN_ID"])
    def gh(*args): return json.loads(subprocess.check_output(["gh","api",*args],stderr=subprocess.DEVNULL))
    need(plan["zero_dispatch_setup_failures"] == [46768517227,46768523333], "setup_failure_pin")
    for failed in plan["zero_dispatch_setup_failures"]:
        old=gh(f"repos/{repo}/actions/runs/{failed}")
        jobs=gh(f"repos/{repo}/actions/runs/{failed}/jobs")
        need(old["head_sha"]=="07627ce7cc2102644b3597124fc5149e93e7757a"
             and old["status"]=="completed" and old["conclusion"]=="failure"
             and old["run_attempt"]==1 and jobs["total_count"]==0,"prior_setup_not_zero_dispatch")
    runs=gh(f"repos/{repo}/actions/runs","--method","GET","-f",f"branch={TAG}","-f","event=push","-f","per_page=100")
    matches=[r for r in runs["workflow_runs"] if r["name"]==WORKFLOW]
    need(runs["total_count"]<=100 and len(matches)==1 and matches[0]["id"]==run_id and matches[0]["run_attempt"]==1,"prior_run")
    ref=gh(f"repos/{repo}/git/ref/tags/{TAG}")["object"]
    need(ref["type"]=="commit" and ref["sha"]==proof["head"],"tag_identity")
    key=os.environ.pop("GEMINI_API_KEY",""); fingerprint=os.environ.pop("ENGINE620_GEMINI_KEY_SHA256","")
    need(bool(key) and bool(re.fullmatch(r"[0-9a-f]{64}",fingerprint)) and hmac.compare_digest(hashlib.sha256(key.encode()).hexdigest(),fingerprint),"credential_binding")
    url="https://generativelanguage.googleapis.com/v1beta/models/"+MODEL
    with urllib.request.build_opener(historical.NoRedirect()).open(urllib.request.Request(url,headers={"x-goog-api-key":key,"Accept":"application/json"}),timeout=20) as response:
        raw=response.read(1000001)
        need(response.status==200 and response.geturl()==url and len(raw)<=1000000 and json.loads(raw)["name"]=="models/"+MODEL,"metadata")
    write_new(out/"admission.json",{"status":"PASS","run_id":run_id,"build":proof,"model":MODEL,"billing_disabled_attested":True,"key_fingerprint_matched":True,"metadata_http":200,"attestation":att})
    return key


def main():
    ap=argparse.ArgumentParser();ap.add_argument("mode",choices=["offline","live"]);ap.add_argument("--binary",type=Path,required=True);ap.add_argument("--out",type=Path,required=True);ap.add_argument("--offline",type=Path);args=ap.parse_args()
    args.out.mkdir(parents=True,exist_ok=False)
    plan,cases,records,proof=load(args.binary)
    rows=[];pins={};failure=None
    try:
        if args.mode=="offline":
            for c in cases:
                result,outcome=invoke(args.binary,args.out,c,records[c["id"]],"offline")
                need(outcome["structural_pass"],"offline_score")
                rows.append({"id":c["id"],**outcome})
                if c["id"] in TARGETS:
                    pins[c["id"]]={k:v for k,v in result["stages"][-1].items() if k!="scripted"}
                    need(pins[c["id"]]["request_sha256"]==plan["assessment_request_sha256"][c["id"]],"prospective_assessment_pin")
        else:
            pre=json.loads((args.offline/"summary.json").read_text())
            need(pre["status"]=="PASS" and pre["build"]==proof and set(pre["pins"])==TARGETS and len(pre["rows"])==8,"offline_preflight")
            need({k:v["request_sha256"] for k,v in pre["pins"].items()}==plan["assessment_request_sha256"],"prospective_assessment_pin")
            key=admission(plan,proof,args.out)
            for c in cases:
                if c["id"] not in TARGETS: continue
                need(historical.utc()<historical.parse_time(plan["billing_attestation"]["expires_utc"]),"attestation_expired")
                result,outcome=invoke(args.binary,args.out,c,records[c["id"]],"live",pre["pins"][c["id"]],key)
                rows.append({"id":c["id"],**outcome})
                # Retain the first outcome and stop on a rejected semantic assessment.
                need(outcome["structural_pass"],"live_transform_not_accepted")
    except historical.Hold as e:
        failure=str(e)
    except Exception:
        failure="runner_failure"
    usage=historical.observed_usage(args.out)
    if args.mode=="live":
        if usage["http_attempts_observed"]>2 or not usage["usage_complete"]:
            failure=failure or "new_usage_incomplete_or_over_cap"
        if not failure and len(rows)!=2:
            failure="incomplete"
    status="HOLD" if failure else ("PASS" if args.mode=="offline" else "REVIEW_REQUIRED")
    write_new(args.out/"summary.json",{"status":status,"failure":failure,"build":proof,"rows":rows,"pins":pins,"new_usage":usage,
             "combined_attempts":35+usage["http_attempts_observed"],"known_tokens_lower_bound":29230+usage["known_total_tokens_lower_bound"],
             "historical_unknown_usage_attempts":1,"note":"Offline assessor verdicts are synthetic. Live mode is a two-stage continuation of fixed prefixes, not a fresh cohort. Original failures and observations remain unchanged."})
    print("REFERENCE_TRANSFORM",status,failure,flush=True)
    return int(bool(failure))

if __name__=="__main__": raise SystemExit(main())
