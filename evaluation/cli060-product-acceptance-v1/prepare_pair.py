"""Provider-free product-pair preparation; never consumes a live observation."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
MANIFEST_SHA = "458ecbf46471c1d5bcc0102d1f2943fb4d26656caeb8451d830d271f0151a19a"
CANDIDATE = "4b11547edefea4f52d0aecb85bd3729a42c9fce8"
BASELINE = "ec6e55ff95b8364f9a5d09b8bbfe0ecc0c9d19d7"

def sha(data):
    return hashlib.sha256(data).hexdigest()

def need(ok, message):
    if not ok:
        raise RuntimeError(message)

def load(name):
    return json.loads((HERE / name).read_bytes())

def verify_inputs():
    need(sha((HERE / "manifest.json").read_bytes()) == MANIFEST_SHA, "corpus manifest drift")
    for name, digest in load("manifest.json")["files"].items():
        need(sha((HERE / name).read_bytes()) == digest, "frozen input drift: " + name)
    cases = load("cases.json")
    order = load("order.json")
    need(len(cases) == len(order) == 24 and len({c["id"] for c in cases}) == 24, "cohort mismatch")
    for case, slot in zip(cases, order):
        need(case["id"] == slot["case_id"] and sorted(slot["arms"]) == ["baseline", "candidate"], "order mismatch")
        if "file" in case:
            need(sha(case["file"]["text"].encode()) == case["file"]["sha256"], "excerpt drift")
    return cases, order

def main():
    baseline, candidate, output = (Path(arg).resolve() for arg in sys.argv[1:])
    cases, order = verify_inputs()
    need(os.environ.get("CLI060_PAIR_OFFLINE") == "1", "offline boundary missing")
    need(not any(k.endswith(("_API_KEY", "_TOKEN", "_SECRET")) for k in os.environ), "unexpected credentials")
    output.mkdir()
    scratch = output / "isolated"
    scratch.mkdir()
    env = {"PATH": "/usr/bin:/bin", "HOME": str(scratch), "REASON_HOME": str(scratch),
           "LANG": "C.UTF-8", "DBUS_SESSION_BUS_ADDRESS": "unix:path=/nonexistent"}
    summary = {"scope":"offline executable/input compatibility; no model calls, no live admission",
               "corpus_manifest_sha256": MANIFEST_SHA,
               "arms": {}, "slots": [], "live_observations": 0, "product_quality_go": False}
    for arm, binary, commit in [("baseline", baseline, BASELINE), ("candidate", candidate, CANDIDATE)]:
        version = subprocess.check_output([str(binary), "--version"], env=env, cwd=scratch, stdin=subprocess.DEVNULL, timeout=10).decode().strip()
        need(("0.5.5" if arm == "baseline" else "0.5.4") in version, "unexpected product version")
        summary["arms"][arm] = {"source_commit":commit, "binary_sha256":sha(binary.read_bytes()), "version":version}
    def save():
        (output / "pair-preparation.json").write_text(json.dumps(summary, indent=2, ensure_ascii=False)+"\n")
    save()
    for case, slot in zip(cases, order):
        args = [case["task"], "--no-config", "--provider", "groq", "--model", "openai/gpt-oss-120b",
                "--format", "json", "--max-model-calls", "2", "--max-tokens", "1024",
                "--max-output-tokens", "2048", "--max-total-tokens", "10000", "--seed", "42"]
        for fact in case["facts"]:
            args.extend(["--fact", fact])
        if "file" in case:
            f = scratch / (case["id"]+".txt")
            f.write_bytes(case["file"]["text"].encode())
            args.extend(["--file", str(f)])
        for arm in slot["arms"]:
            binary = baseline if arm == "baseline" else candidate
            r = subprocess.run([str(binary), *args], cwd=scratch, env=env, stdin=subprocess.DEVNULL,
                               capture_output=True, timeout=10)
            # The real product reaches its pre-generation credential gate.
            # Never treat this intentionally failed invocation as a quality observation.
            result = json.loads(r.stdout)
            failure = result["result"]["failure"]["failure_class"]
            need(r.returncode != 0 and result["command"] == "ask" and
                 failure in ("credentials", "credential_store_unavailable", "credential_store_error", "missing_credentials"),
                 f"{case['id']}/{arm} did not reach credential gate: {failure}")
            need(result["result"].get("remediation", {}).get("task_execution") == "not_started",
                 "unexpected task execution")
            summary["slots"].append({"case_id":case["id"],"arm":arm,"input_sha256":sha(json.dumps(case,sort_keys=True,ensure_ascii=False).encode()),"failure_class":failure,"task_execution":"not_started"})
            save()
    need(len(summary["slots"]) == 48, "incomplete preparation")
    summary["preparation_complete"] = True
    save()
    print("48/48 input compatibility; zero model observations")

if __name__ == "__main__":
    main()
