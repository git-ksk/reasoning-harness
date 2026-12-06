"""Read-only diagnostic readiness report, never a live admission or dispatch.

No cloud credentials, secret operations, API generation, or repository writes.
CI still independently checks its existing admission, quota and history gates.
"""
import json
import subprocess
from pathlib import Path

import schema_diagnostic as diagnostic

ROOT = Path(__file__).resolve().parents[2]
BRANCH = diagnostic.prior.op.BRANCH
REPO = diagnostic.prior.op.REPO
WORKFLOW = "google-quota-single-probe.yml"


def read(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True, timeout=30).strip()


def summarize(head, branch, clean, remote, pr, runs):
    checks = pr.get("statusCheckRollup") or []
    passed = sum(c.get("status") == "COMPLETED" and c.get("conclusion") == "SUCCESS" for c in checks)
    failed = [c.get("name", c.get("context", "unknown")) for c in checks
              if c.get("status") == "COMPLETED" and c.get("conclusion") != "SUCCESS"]
    pending = [c.get("name", c.get("context", "unknown")) for c in checks if c.get("status") != "COMPLETED"]
    expected = diagnostic.history_ids()
    history_ok = (len(runs) == len(expected)
                  and all(r.get("status") == "completed" and r.get("attempt") == 1 for r in runs)
                  and {r["databaseId"]: (r["headSha"], r["conclusion"]) for r in runs} == expected)
    head_ok = (branch == BRANCH and clean and head == remote == pr.get("headRefOid"))
    ci_ok = bool(checks) and passed == len(checks)
    return {
        "status": "PREFLIGHT_READY" if head_ok and ci_ok and history_ok else "HOLD",
        "head": head,
        "repository_aligned": head_ok,
        "ci": {"passed": passed, "total": len(checks), "pending": pending, "failed": failed},
        "history": {"matched": history_ok, "observations": len(runs), "expected": len(expected)},
        "plan_sha256": diagnostic.PLAN_SHA,
        "variants": diagnostic.ORDER,
        "max_new_generation": 2,
        "max_new_metadata": 1,
        "max_output_per_request": 1024,
        "prior_known_tokens": 24901,
        "prior_unknown_failed_generations": 5,
        "live_authorized": False,
        "quota_verified_by_this_report": False,
        "provider_calls": 0,
    }


def inspect():
    diagnostic.plan()
    head = read("git", "rev-parse", "HEAD")
    branch = read("git", "branch", "--show-current")
    clean = not read("git", "status", "--porcelain")
    refs = read("git", "ls-remote", "--exit-code", "origin", "refs/heads/" + BRANCH)
    remote, ref = refs.split("\t")
    if ref != "refs/heads/" + BRANCH:
        raise ValueError("unexpected remote ref")
    pr = json.loads(read("gh", "pr", "view", "659", "--repo", REPO,
                         "--json", "headRefOid,statusCheckRollup"))
    runs = json.loads(read("gh", "run", "list", "--repo", REPO,
                           "--workflow", WORKFLOW, "--branch", BRANCH, "--limit", "100",
                           "--json", "databaseId,status,conclusion,headSha,attempt"))
    return summarize(head, branch, clean, remote, pr, runs)


if __name__ == "__main__":
    try:
        result = inspect()
        print(json.dumps(result, indent=2))
        raise SystemExit(0 if result["status"] == "PREFLIGHT_READY" else 1)
    except Exception:
        print(json.dumps({"status": "HOLD", "reason": "read-only verification failed",
                          "live_authorized": False, "provider_calls": 0}))
        raise SystemExit(1)
