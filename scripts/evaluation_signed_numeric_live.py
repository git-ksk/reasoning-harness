"""One-shot #642 assessment on the fixed Google endpoint, CI admission only.

No external network is used by the unit tests. The separate approval secret
is intentionally absent until the exact candidate and fresh quota are reviewed.
"""
import argparse
import datetime as dt
import hashlib
import hmac
import http.client
import json
import os
from pathlib import Path
import re
import signal
import ssl
import subprocess
import time
from uuid import uuid4

from evaluation_checkpoint import need, strict_json, inspect_checkpoint
from evaluation_transport_gate import pinned_plan, fresh_quota, WIRE_SHA, MODEL, MIN_INTERVAL
from evaluation_http_exchange import decode, MAX_RESPONSE_BYTES

ROOT = Path(__file__).resolve().parents[1]
REPO = "git-ksk/reasoning-harness"
BRANCH = "fix/engine075-signed-numeric-guard"
WORKFLOW = ".github/workflows/google-quota-single-probe.yml"
CORRECTION = "638be804c8780cd7a93f1bcbac18432152495c8f"
HOST = "generativelanguage.googleapis.com"
APPROVAL = "engine075-signed-numeric-10-plus-1"
MAX_SECONDS = 900
SHA = re.compile(r"[0-9a-f]{40}")
HEX = re.compile(r"[0-9a-f]{64}")


def utc():
    return dt.datetime.now(dt.timezone.utc)


def write(path, value, *, append=False):
    new_file = not path.exists()
    with path.open("a" if append and not new_file else "x", encoding="utf-8") as f:
        f.write(json.dumps(value, ensure_ascii=False, separators=(",", ":"), allow_nan=False) + "\n")
        f.flush()
        os.fsync(f.fileno())
    if new_file:
        fd = os.open(path.parent, os.O_RDONLY)
        try:
            os.fsync(fd)
        finally:
            os.close(fd)


def identity(env, att, plan, now):
    head = env.get("GITHUB_SHA", "")
    need(env.get("GITHUB_ACTIONS") == "true" and env.get("GITHUB_EVENT_NAME") == "workflow_dispatch"
         and env.get("GITHUB_REF") == "refs/heads/" + BRANCH and env.get("GITHUB_REPOSITORY") == REPO
         and env.get("GITHUB_RUN_ATTEMPT") == "1" and SHA.fullmatch(head)
         and env.get("GITHUB_WORKFLOW_REF") == REPO + "/" + WORKFLOW + "@refs/heads/" + BRANCH,
         "not_exact_first_ci_dispatch")
    need(att.get("approval") == APPROVAL and att.get("head") == head
         and att.get("wire_sha256") == WIRE_SHA and att.get("plan_identity") == plan.identity
         and att.get("model") == MODEL, "approval_identity")
    return fresh_quota(att, now)


def history(env, data):
    runs = data["workflow_runs"]
    need(data["total_count"] == len(runs) == 1, "prior_or_incomplete_dispatch_history")
    run = runs[0]
    need(run["id"] == int(env["GITHUB_RUN_ID"]) and run["run_attempt"] == 1
         and run["head_sha"] == env["GITHUB_SHA"] and run["head_branch"] == BRANCH
         and run["event"] == "workflow_dispatch"
         and run["path"].split("@", 1)[0] == WORKFLOW, "run_identity")


def key_matches(key, fingerprint):
    return bool(key and HEX.fullmatch(fingerprint)
                and hmac.compare_digest(hashlib.sha256(key.encode()).hexdigest(), fingerprint))


def runtime_identity(env):
    head = subprocess.check_output(["git","rev-parse","HEAD"],cwd=ROOT,text=True).strip()
    need(head == env["GITHUB_SHA"], "checkout_identity")
    result = subprocess.run(["git","diff","--quiet",CORRECTION,head,"--",
        "crates/reasoning-harness-core/src","crates/reasoning-harness-providers/src",
        "crates/reasoning-harness-cli/src","Cargo.toml","Cargo.lock"],cwd=ROOT)
    need(result.returncode == 0, "reviewed_runtime_drift")
    need(not subprocess.check_output(["git","status","--porcelain","--untracked-files=no"],cwd=ROOT).strip(),
         "dirty_checkout")


def expiry(att):
    need(utc() < dt.datetime.fromisoformat(att["expires_utc"]), "admission_expired")


def exchange(key, method, path, body, record, *, model=MODEL, response_observer=None):
    """Exactly one TLS connection; no proxy, redirect, retry or fallback."""
    need(model in (MODEL, "gemini-4-hydrogen", "gemini-3.8-flash", "gemini-3.6-flash"), "model_allowlist")
    need((method,path) in {("GET","/v1beta/models/"+model),("POST","/v1beta/interactions")},
         "endpoint")
    need((method == "GET" and body is None) or
         (method == "POST" and isinstance(body,bytes) and 1 <= len(body) <= 16000),"body")
    connection = http.client.HTTPSConnection(HOST,443,timeout=300,context=ssl.create_default_context())
    start = time.monotonic()
    call = uuid4().hex
    events = []
    def event(kind, **fields):
        item = {"event":kind,"call_id":call,"model":model,"attempt":1,
                "elapsed_ms":int((time.monotonic()-start)*1000),**fields}
        record(item)
        events.append(item)
    def timeout(*_):
        raise TimeoutError("request_deadline")
    previous = signal.signal(signal.SIGALRM, timeout)
    signal.alarm(305)
    try:
        event("attempt_start")
        headers = {"x-goog-api-key":key,"Accept":"application/json"}
        if body is not None:
            headers["Content-Type"] = "application/json"
        connection.request(method,path,body=body,headers=headers)
        reply = connection.getresponse()
        event("http_headers",status_code=reply.status)
        raw = reply.read(MAX_RESPONSE_BYTES+1)
        event("http_response",status_code=reply.status)
        if response_observer is not None: response_observer(reply.status, raw)
        need(reply.status == 200 and len(raw) <= MAX_RESPONSE_BYTES,"http_status_or_size")
        return raw,events
    finally:
        signal.alarm(0)
        signal.signal(signal.SIGALRM,previous)
        connection.close()


def run_slots(out, plan, wire, send, att, *, now=time.monotonic, sleep=time.sleep, check_expiry=expiry, mode="fixture_only"):
    """Live driver; test callers inject inert exchanges and a simulated clock."""
    journal = out/"journal.jsonl"
    write(journal,{"event":"session","mode":mode,"plan_identity":plan.identity,
                   "wire_sha256":WIRE_SHA})
    completed = attempts = total = output = 0
    last = None
    seen = set()
    start = now()
    # Reserve actual observed wire bytes plus output and a further margin.
    token_cap = sum(max(req["request_bytes"],wire[(c,a)]["wire_bytes"])+2048
                    for c,a,req in plan.slots if req is not None)
    status = "HOLD"
    reason = "incomplete"
    try:
        for case,arm,req in plan.slots:
            slot = [case,arm]
            if req is None:
                write(journal,{"event":"blocked","slot":slot,"reason":"NumericPrecisionExpansion"},append=True)
                completed += 1
                continue
            row = wire[(case,arm)]
            body = row["wire_body"].encode()
            need(hashlib.sha256(body).hexdigest()==row["wire_sha256"] and
                 row["model_request_sha256"]==req["request_sha256"],"wire_drift")
            if last is not None:
                delay = MIN_INTERVAL - (now()-last)
                if delay > 0:
                    sleep(delay)
                need(now()-last >= MIN_INTERVAL,"pacing")
            check_expiry(att)
            need(attempts < 10 and now()-start < MAX_SECONDS and
                 total+max(req["request_bytes"],len(body))+2048 <= token_cap
                 and output+1024 <= plan.max_output_tokens,"budget")
            stem = case+"-"+arm
            write(journal,{"event":"dispatch","slot":slot,"record":req,
                           "wire_sha256":row["wire_sha256"]},append=True)
            last = now()
            attempts += 1
            http_path = out/(stem+".http.jsonl")
            try:
                raw,events = send(body,lambda e:write(http_path,e,append=True))
                response = decode(raw)
                record = dict(req,response=response,elapsed_ms=int((now()-last)*1000))
                write(out/(stem+".response.json"),record)
                write(journal,{"event":"response","slot":slot,"record":record},append=True)
                # Compare independently persisted observations, not just a
                # successful return value. Keep incomplete prefixes on disk.
                observed = [strict_json(l) for l in http_path.read_bytes().splitlines()]
                need(observed==events,"http_journal_mismatch")
                cp=inspect_checkpoint([req],[{"event":"dispatch","record":req},
                    {"event":"response","record":record}],observed,model=MODEL)
                need(len(cp.completed)==1 and cp.interrupted is None,"incomplete_response")
                call=observed[0]["call_id"]
                need(call not in seen,"duplicate_call")
                seen.add(call)
                total+=cp.known_tokens
                output+=cp.output_tokens
                need(total<=token_cap and output<=plan.max_output_tokens,"observed_budget")
                completed+=1
            except Exception:
                write(journal,{"event":"hold","slot":slot,"reason":"dispatch_or_response_invalid"},append=True)
                raise
        need((completed,attempts)==(12,10),"coverage")
        status,reason="COMPLETE_PENDING_CORE_REVIEW","semantic_application_required"
    except Exception:
        reason="admission_or_dispatch_hold"
    result={"status":status,"reason":reason,"completed_slots":completed,
            "generation_dispatches":attempts,"known_total_tokens_lower_bound":total,
            "known_output_tokens_lower_bound":output,
            "usage_complete":status=="COMPLETE_PENDING_CORE_REVIEW",
            "publication_authorized":False,"l3_accepted":False}
    write(out/"summary.json",result)
    return result


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("--output",type=Path,required=True)
    args=p.parse_args()
    # No credentials are read until exact CI identity, approval and quota
    # shape pass. Never print an exception or secret/attestation payload.
    try:
        plan,wire=pinned_plan()
        att=strict_json(os.environ.pop("ENGINE075_SIGNED_NUMERIC_ADMISSION_JSON",""))
        identity(os.environ,att,plan,utc())
        runtime_identity(os.environ)
        data=strict_json(subprocess.check_output(["gh","api","--method","GET",
            f"repos/{REPO}/actions/workflows/google-quota-single-probe.yml/runs",
            "-f","branch="+BRANCH,"-f","event=workflow_dispatch","-f","per_page=100"],
            stderr=subprocess.DEVNULL))
        history(os.environ,data)
        key=os.environ.pop("GEMINI_API_KEY","")
        fingerprint=os.environ.pop("ENGINE620_GEMINI_KEY_SHA256","")
        need(key_matches(key,fingerprint),"key_binding")
        expiry(att)
        args.output.mkdir(mode=0o700,parents=False,exist_ok=False)
        write(args.output/"admission.json",{"status":"ADMITTED_FOR_METADATA_ONLY","head":att["head"],
            "run_id":int(os.environ["GITHUB_RUN_ID"]),"model":MODEL,"wire_sha256":WIRE_SHA,
            "billing_disabled_attested":True,"key_fingerprint_matched":True,
            "checked_utc":att["checked_utc"],"expires_utc":att["expires_utc"],
            "observed_all_api_requests":att["observed_all_api_requests"]})
        raw,_=exchange(key,"GET","/v1beta/models/"+MODEL,None,
                       lambda e:write(args.output/"metadata.http.jsonl",e,append=True))
        metadata=strict_json(raw)
        version=metadata.get("version")
        need(metadata.get("name")=="models/"+MODEL and isinstance(version,str)
             and bool(re.fullmatch(r"[A-Za-z0-9._-]{1,128}",version)),"metadata_model_revision")
        write(args.output/"metadata.json",{"model":MODEL,"version":version,
              "response_sha256":hashlib.sha256(raw).hexdigest()})
        result=run_slots(args.output,plan,wire,
             lambda body,record:exchange(key,"POST","/v1beta/interactions",body,record),att,mode="ci_live")
        print(json.dumps(result))
        return 0 if result["status"]=="COMPLETE_PENDING_CORE_REVIEW" else 1
    except Exception:
        print("HOLD: signed-numeric admission or execution failed; no automatic retry")
        return 1


if __name__=="__main__":
    raise SystemExit(main())
