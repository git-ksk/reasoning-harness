#!/usr/bin/env python3
"""Read-only Engine 0.7.5 release evidence; never authorizes publication."""
import argparse
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]
REPO = "git-ksk/reasoning-harness"
BASE = "40491cf7c0d24bd64cabf2748d3efee09c7a1c6c"
CORRECTION = "638be804c8780cd7a93f1bcbac18432152495c8f"
RUNTIME = "crates/reasoning-harness-core/src/source_attribution.rs"
MANIFEST = "crates/reasoning-harness-core/Cargo.toml"
PLATFORMS = ("linux-x86_64", "macos-aarch64", "macos-x86_64", "windows-x86_64")
REQUIRED = {
    ".github/workflows/ci.yml": {"rust"},
    ".github/workflows/cli-platform-smoke.yml": {f"reason ({p})" for p in PLATFORMS},
    ".github/workflows/engine074-reference-transform-v1.yml": {"reference-transform"},
    ".github/workflows/lifecycle-smoke.yml": {f"lifecycle ({p})" for p in PLATFORMS},
    ".github/workflows/fresh-install-acceptance.yml": (
        {"installer/provenance fail-closed contract"}
        | {f"package candidate ({p})" for p in PLATFORMS}
        | {f"no-Rust consumer ({p})" for p in PLATFORMS}),
}
# Both normal main lanes are required. Source-affecting release PRs
# additionally retain their path-specific PR checks above.
MAIN_REQUIRED = {p: REQUIRED[p] for p in (
    ".github/workflows/ci.yml", ".github/workflows/cli-platform-smoke.yml")}
SCOPE_ISSUES = (632, 633, 636, 641, 642, 644, 465, 645)
SHA = re.compile(r"[0-9a-f]{40}\Z")


def need(condition, reason):
    if not condition:
        raise ValueError(reason)


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def gh(endpoint):
    return json.loads(subprocess.check_output(["gh", "api", "--method", "GET", endpoint], cwd=ROOT))


def finding(status, reason, **data):
    return {"status": status, "reason": reason, **data}


def overall(findings):
    states = {f["status"] for f in findings}
    return "FAIL" if "FAIL" in states else "HOLD" if "HOLD" in states else "PASS"


def check_runs(runs, jobs_for, sha, branch, event, required=REQUIRED):
    need(SHA.fullmatch(sha), "invalid expected SHA")
    result = {}
    for path, expected_jobs in required.items():
        # Never let a successful older attempt or another branch replace the
        # most recent recorded exact-candidate run for this definition.
        matches = [r for r in runs if r.get("path", "").split("@", 1)[0] == path
                   and r.get("head_sha") == sha and r.get("event") == event
                   and r.get("head_branch") == branch]
        if not matches:
            result[path] = finding("HOLD", "missing_exact_run")
            continue
        run = max(matches, key=lambda r: (r["run_number"], r["id"]))
        identity = {"run_id": run["id"], "attempt": run["run_attempt"]}
        if run["status"] != "completed":
            result[path] = finding("HOLD", "run_incomplete", **identity)
            continue
        if run["conclusion"] != "success":
            state = "FAIL" if run["conclusion"] in {"failure", "timed_out", "action_required"} else "HOLD"
            result[path] = finding(state, "run_" + str(run["conclusion"]), **identity)
            continue
        jobs = jobs_for(run["id"])
        by_name = {j["name"]: j for j in jobs}
        if len(by_name) != len(jobs) or set(by_name) != expected_jobs:
            result[path] = finding("HOLD", "missing_duplicate_or_unreviewed_jobs", **identity)
            continue
        # A rerun can retain earlier successful jobs. Require that every job
        # belongs to the exact run/SHA and is a completed success.
        bad = [j for j in jobs if j.get("run_id") != run["id"]
               or j.get("head_sha") != sha
               or type(j.get("run_attempt")) is not int
               or not 1 <= j["run_attempt"] <= run["run_attempt"]
               or j["status"] != "completed" or j["conclusion"] != "success"]
        if bad:
            result[path] = finding("HOLD", "job_identity_or_completion_mismatch",
                                   jobs=[j["name"] for j in bad], **identity)
        else:
            result[path] = finding("PASS", "exact_required_jobs_pass",
                                   jobs=len(jobs), **identity)
    return result


def source_checks(sha):
    need(SHA.fullmatch(sha), "invalid source SHA")
    paths = ["crates", "Cargo.toml", "Cargo.lock"]
    changed = set(git("diff", "--name-only", BASE, sha, "--", *paths).decode().splitlines())
    allowed = {RUNTIME, MANIFEST, "Cargo.lock"}
    same_fix = git("show", f"{sha}:{RUNTIME}") == git("show", f"{CORRECTION}:{RUNTIME}")
    scope = finding("PASS", "only_reviewed_numeric_guard_and_version_paths") if (
        changed <= allowed and same_fix) else finding("FAIL", "unreviewed_runtime_delta", changed=sorted(changed))
    # Version changes must be exact string replacements, not incidental
    # dependency or metadata changes.
    versioned = all(git("show", f"{sha}:{path}") == git("show", f"{BASE}:{path}").replace(old, new, 1)
                    for path, old, new in (
                        (MANIFEST, b'version = "0.7.4"', b'version = "0.7.5"'),
                        ("Cargo.lock", b'name = "reasoning-harness-core"\nversion = "0.7.4"',
                         b'name = "reasoning-harness-core"\nversion = "0.7.5"')))
    unchanged = all(git("show", f"{sha}:{path}") == git("show", f"{BASE}:{path}")
                    for path in (MANIFEST, "Cargo.lock"))
    version = finding("PASS", "exact_075_version_delta") if versioned else (
        finding("HOLD", "version_bump_pending") if unchanged else finding("FAIL", "unexpected_version_delta"))
    historical = git("diff", "--name-only", "--diff-filter=DMRTUXB", BASE, sha, "--",
                     "evaluation", "fixtures").decode().splitlines()
    frozen = finding("PASS", "no_existing_evaluation_or_fixture_change") if not historical else (
        finding("FAIL", "frozen_evidence_changed", paths=historical))
    return {"runtime_scope": scope, "version": version, "historical_evidence": frozen}


def get_runs(sha, event):
    data = gh(f"repos/{REPO}/actions/runs?head_sha={sha}&event={event}&per_page=100")
    need(data["total_count"] == len(data["workflow_runs"]), "run inventory incomplete")
    return data["workflow_runs"]


def get_jobs(run):
    data = gh(f"repos/{REPO}/actions/runs/{run}/jobs?per_page=100&filter=latest")
    need(data["total_count"] == len(data["jobs"]), "job inventory incomplete")
    return data["jobs"]


def report(pr, sha):
    need(type(pr) is int and pr > 0 and SHA.fullmatch(sha), "invalid PR/SHA")
    pull = gh(f"repos/{REPO}/pulls/{pr}")
    need(pull["head"]["sha"] == sha and pull["head"]["repo"]["full_name"] == REPO
         and pull["base"]["ref"] == "main", "PR source identity mismatch")
    branch = pull["head"]["ref"]
    source = source_checks(sha)
    ci = check_runs(get_runs(sha, "pull_request"), get_jobs, sha, branch, "pull_request")
    issues = {}
    for number in SCOPE_ISSUES:
        item = gh(f"repos/{REPO}/issues/{number}")
        issues[str(number)] = {"state": item["state"], "milestone": (item["milestone"] or {}).get("number")}
    scope = finding("PASS", "milestone_issue_states_consistent") if all(
        v["state"] == "closed" and v["milestone"] == 14 for v in issues.values()
    ) else finding("HOLD", "milestone_work_open_or_mismatch")
    # Issue closure alone is never proof of semantic acceptance. This tool
    # cannot independently authenticate prospective L3 results or human review.
    post_merge = {}
    merged_sha = pull.get("merge_commit_sha")
    if pull.get("merged") is True and isinstance(merged_sha, str) and SHA.fullmatch(merged_sha):
        # A later main commit or a merge SHA with a different tree is not
        # the evaluated release source. Require local objects for comparison.
        same_tree = git("rev-parse", sha + "^{tree}") == git("rev-parse", merged_sha + "^{tree}")
        ancestor = subprocess.run(["git", "merge-base", "--is-ancestor", merged_sha, "origin/main"],
                                  cwd=ROOT, check=False).returncode == 0
        if same_tree and ancestor:
            post_merge = check_runs(get_runs(merged_sha, "push"), get_jobs,
                                    merged_sha, "main", "push", MAIN_REQUIRED)
            merged = finding(overall(post_merge.values()), "exact_merged_source_and_main_CI", sha=merged_sha)
        else:
            merged = finding("HOLD", "merge_tree_or_main_ancestry_not_verified", sha=merged_sha)
    else:
        merged = finding("HOLD", "post_merge_exact_source_and_CI_review_required")
    external = {
        "focused_quality_acceptance": finding("HOLD", "reviewed_L3_evidence_not_authenticated_by_tool"),
        "publication_authority": finding("HOLD", "explicit_release_decision_required"),
        "merged_source": merged,
    }
    independent = {str(n): gh(f"repos/{REPO}/issues/{n}")["state"] for n in (531, 620)}
    return {"schema": "reason-engine075-readiness-v1", "scope": "Engine source release only; not CLI adoption",
            "candidate_sha": sha, "pr": pr, "source": source, "pr_ci": ci, "main_ci": post_merge,
            "milestone_issues": issues, "milestone": scope, "required_external_review": external,
            "separate_independent_issue_states": independent,
            "status": overall([*source.values(), *ci.values(), scope, *external.values()]),
            "publication_authorized": False, "provider_calls": 0}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pr", type=int, required=True)
    parser.add_argument("--sha", required=True)
    args = parser.parse_args()
    try:
        result = report(args.pr, args.sha)
    except (ValueError, KeyError, OSError, subprocess.CalledProcessError) as exc:
        result = {"status": "HOLD", "reason": "evidence_unavailable_or_identity_mismatch",
                  "detail": str(exc), "publication_authorized": False}
    print(json.dumps(result, indent=2, sort_keys=True))
    return 0 if result["status"] == "PASS" else 1


if __name__ == "__main__":
    raise SystemExit(main())
