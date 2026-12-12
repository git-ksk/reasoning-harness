"""Bounded normal-CLI Groq smoke. Requires explicit owner Free-plan confirmation."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time
from run import PIN, BRANCH, REPO, WORKFLOW, CASES, need, read

TARGET = "cli060-ordinary-live-groq-negative-recovery"
PIN = "e5dbf62e8ca5799393412ae757b136083e057c5b"
MODEL = "openai/gpt-oss-120b"
PRIOR = {48811506802: "03a7b6528d3ae35759833a99f347bea2003866a6",
         48815416468: "8167dd2f5bc545defe49f78d8550d762ec83a518",
         48906885330: "d5844062523112aa4e22356a058b3df0247ccabc"}

def admit():
    head = read("git", "rev-parse", "HEAD")
    ref = "refs/heads/" + BRANCH
    need(all(os.environ.get(k) == v for k, v in {
        "GITHUB_ACTIONS": "true", "GITHUB_REPOSITORY": REPO,
        "GITHUB_EVENT_NAME": "workflow_dispatch", "GITHUB_REF": ref,
        "GITHUB_RUN_ATTEMPT": "1", "GITHUB_SHA": head, "GITHUB_WORKFLOW_SHA": head,
        "GITHUB_WORKFLOW_REF": f"{REPO}/{WORKFLOW}@{ref}",
        "CLI060_TARGET": TARGET}.items()), "CI identity or owner confirmation missing")
    need(not read("git", "diff", PIN, head, "--", "crates", "Cargo.toml", "Cargo.lock"), "runtime drift")
    history = json.loads(read("gh", "api", f"repos/{REPO}/actions/workflows/google-quota-single-probe.yml/runs?branch={BRANCH}&event=workflow_dispatch&per_page=100"))
    runs = history["workflow_runs"]
    need(history["total_count"] == len(runs) == 4, "unexpected dispatch history")
    current = int(os.environ["GITHUB_RUN_ID"])
    need(len({r["id"] for r in runs}) == 4, "duplicate run")
    for r in runs:
        need(r["run_attempt"] == 1, "rerun refused")
        if r["id"] == current:
            need(r["head_sha"] == head and r["status"] == "in_progress", "current identity")
        else:
            need(PRIOR.get(r["id"]) == r["head_sha"] and r["conclusion"] == "failure", "prior identity")
    need(any(r["id"] == current for r in runs), "missing current")
    archive = Path(__file__).with_name("groq-observation-48906885330")
    manifest_raw = (archive / "manifest.json").read_bytes()
    need(hashlib.sha256(manifest_raw).hexdigest() == "82f1151b9ff5b78573c0f9d3f6538cc729cf9f362cf4f35588df1af1c70b7a13", "prior manifest drift")
    manifest = json.loads(manifest_raw)
    need(manifest["run_id"] == 48906885330 and manifest["head"] == PRIOR[48906885330], "prior archive identity")
    need(all(hashlib.sha256((archive / name).read_bytes()).hexdigest() == digest for name, digest in manifest["files"].items()), "prior archive drift")
    previous = json.loads((archive / "summary.json").read_bytes())["cases"]
    need(len(previous) == 2 and previous[0]["complete"] is True and previous[1]["complete"] is False, "prior outcomes")
    need("status=400 retry_index=0" in (archive / "missing-stderr.txt").read_text(), "prior failure")
    need(bool(os.environ.get("GROQ_API_KEY")), "configured credential missing")

def rates(stderr):
    rows = []
    for line in stderr.splitlines():
        if not line.startswith("[groq-rate-limit] "):
            continue
        status, retry, headers = line.split(" ", 3)[1:]
        h = dict(v.split("=", 1) for v in headers.split(","))
        need(status == "status=200" and retry == "retry_index=0", "transport error or retry")
        need(h.get("x-ratelimit-limit-requests") == "1000" and h.get("x-ratelimit-limit-tokens") == "8000", "free limit mismatch")
        for k in ("x-ratelimit-remaining-requests", "x-ratelimit-remaining-tokens"):
            need(h.get(k, "").isascii() and h[k].isdigit(), "unknown remaining limits")
        rows.append(h)
    return rows

def main():
    binary = Path(sys.argv[1]).resolve(strict=True)
    out = Path(sys.argv[2]).resolve()
    out.mkdir(mode=0o700)
    admit()
    summary = {"scope": "negative-only successor diagnostic; original observation immutable; not independent or paired",
               "model": MODEL, "candidate": PIN, "quality_go": False, "cases": [],
               "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest()}
    key = os.environ["GROQ_API_KEY"]
    try:
        for i, (name, question, args) in enumerate(CASES[1:]):
            if i:
                # Separate processes do not share the adapter's pacing state.
                time.sleep(65)
            env = {k: v for k, v in os.environ.items() if k in ("PATH", "HOME", "TMPDIR", "LANG", "LC_ALL", "GROQ_API_KEY")}
            env.update(REASON_GROQ_MIN_REQUEST_INTERVAL_MS="65000",
                       REASON_GROQ_TOKENS_PER_MINUTE="8000",
                       REASON_GROQ_STRUCTURED_OUTPUT_RETRIES="0", REASON_GROQ_RATE_LIMIT_TELEMETRY="1")
            cmd = [str(binary), question, "--no-config", "--provider", "groq", "--model", MODEL,
                   "--format", "json", "--max-model-calls", "2", "--max-tokens", "1024",
                   "--max-output-tokens", "2048", "--max-total-tokens", "10000", "--seed", "42",
                   "--diagnostic-trace", str(out / (name + "-trace.json"))] + args
            row = {"id": name, "dispatched": True, "complete": False}
            summary["cases"].append(row)
            (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
            started = time.monotonic()
            r = subprocess.run(cmd, env=env, stdin=subprocess.DEVNULL, capture_output=True, timeout=240)
            row.update(exit=r.returncode, wall_seconds=round(time.monotonic() - started, 3))
            need(key.encode() not in r.stdout + r.stderr, "credential in output")
            (out / (name + "-stdout.json")).write_bytes(r.stdout)
            (out / (name + "-stderr.txt")).write_bytes(r.stderr)
            x = json.loads(r.stdout)["result"]
            row.update(finalization=x.get("finalization"), usage=x.get("usage"),
                       failure=x.get("failure"), verdict=x.get("final_outcome", {}).get("verdict"))
            observations = rates(r.stderr.decode())
            row["rate_observations"] = observations
            need(r.returncode == 0 and x.get("output_contract") == "reason-natural-output-v4" and not x.get("rendering_failure"), "CLI execution incomplete")
            u = x["usage"]["run"]
            need(0 < len(observations) <= 2 and u["model_calls"] == u["provider_attempts"] == len(observations)
                 and type(u["total_tokens"]) is int and u["total_tokens"] <= 10000, "usage mismatch")
            need(int(observations[-1]["x-ratelimit-remaining-requests"]) >= 2, "remaining request guard")
            trace = json.loads((out / (name + "-trace.json")).read_bytes())
            requests = [event for event in trace["events"] if event["kind"] == "model_request"]
            need(len(requests) == 1 and requests[0]["request_sha256"] == "f7c82e7cddaf62a1a833721d77da65f337535a9e1cf11a11e4592f9a5e180990", "initial request or call count changed")
            need(trace["completion_status"] == "completed" and row["verdict"] == "unknown"
                 and row["finalization"]["status"] == "unresolved"
                 and row["finalization"].get("text") is None
                 and row["finalization"]["factual_claims"] == 0
                 and u["model_calls"] == 1 and not x.get("rendering"), "negative completion mismatch")
            row["complete"] = True
    finally:
        (out / "summary.json").write_text(json.dumps(summary, indent=2, ensure_ascii=False) + "\n")
    print(json.dumps(summary, ensure_ascii=False))

if __name__ == "__main__":
    main()
