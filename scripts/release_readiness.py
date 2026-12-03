#!/usr/bin/env python3
"""Read-only Engine 0.7.5 release evidence; never authorizes publication."""
import argparse
import hashlib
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
MCP_TEST = "crates/reasoning-harness-providers/tests/mcp_readonly_fixture_stress.rs"
MCP_TEST_SHA256 = "d9c78d7e4dbb52351932979a4e436c494f922b26754b5dbabbcae048ac2f29be"
CLI_TEST = "crates/reasoning-harness-cli/tests/product_cli_contract.rs"
CLI_OLD = b'assert_eq!(json["result"]["versions"]["engine"], "0.7.4");'
CLI_NEW = b'assert_eq!(json["result"]["versions"]["engine"], "0.7.5");'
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
        # A failed job on the exact run is FAIL even if the workflow
        # envelope unexpectedly says success. Mismatched evidence is HOLD.
        def exact_job(j):
            return (j.get("run_id") == run["id"] and j.get("head_sha") == sha
                    and type(j.get("run_attempt")) is int
                    and 1 <= j["run_attempt"] <= run["run_attempt"])
        failed = [j["name"] for j in jobs if exact_job(j)
                  and j["status"] == "completed"
                  and j["conclusion"] in {"failure", "timed_out", "action_required"}]
        if failed:
            result[path] = finding("FAIL", "exact_required_job_failed", jobs=failed, **identity)
            continue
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
    allowed = {RUNTIME, MANIFEST, "Cargo.lock", MCP_TEST, CLI_TEST}
    same_fix = git("show", f"{sha}:{RUNTIME}") == git("show", f"{CORRECTION}:{RUNTIME}")
    # Permit only the exact reviewed test-only append for #465. The
    # immutable MCP runtime/inline tests remain outside the allowed set.
    test_only = MCP_TEST not in changed or (
        hashlib.sha256(git("show", f"{sha}:{MCP_TEST}")).hexdigest() == MCP_TEST_SHA256
        and git("show", f"{sha}:{MCP_TEST}").startswith(git("show", f"{BASE}:{MCP_TEST}")))
    cli_test = True
    if CLI_TEST in changed:
        original = git("show", f"{BASE}:{CLI_TEST}")
        cli_test = (original.count(CLI_OLD) == 1 and
                    git("show", f"{sha}:{CLI_TEST}") == original.replace(CLI_OLD, CLI_NEW, 1))
    scope = finding("PASS", "only_reviewed_numeric_guard_version_and_test_paths") if (
        changed <= allowed and same_fix and test_only and cli_test) else finding("FAIL", "unreviewed_runtime_delta", changed=sorted(changed))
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


def remote_ref_map(raw):
    refs = {}
    for line in raw.decode().splitlines():
        oid, ref = line.split("\t")
        need(SHA.fullmatch(oid) and ref not in refs, "invalid or duplicate remote ref")
        refs[ref] = oid
    return refs


def check_remote_pins(refs, pins):
    missing, changed = [], []
    for tag, expected in sorted(pins.items()):
        ref = "refs/tags/" + tag
        actual = refs.get(ref + "^{}", refs.get(ref))
        if actual is None:
            missing.append(tag)
        elif actual != expected:
            changed.append(tag)
    if changed:
        return finding("FAIL", "reviewed_frozen_tag_changed", tags=changed, missing=missing)
    if missing:
        return finding("HOLD", "reviewed_frozen_tag_missing", tags=missing)
    return finding("PASS", "reviewed_frozen_tags_match", count=len(pins))


def historical_tag_checks(sha):
    # This is a bounded set, not an assertion about every historical tag.
    pins = {"engine-v0.7.4": BASE,
            "engine-0.7-baseline-v1-spec-freeze": "d874bd3a98618a1d61ed3de50e9376d79d07dfa8",
            "engine-0.7-reconciliation-dev-v1-spec-freeze": "426b70195623d1b4d7196c5d6a1ab4a2272741c6",
            "engine-0.7-independent-v1-runner-freeze": "1124e5a7c34e42c088d81908c3cdc75aae2db309",
            "engine-0.7-independent-v1-corpus-freeze": "78f99559bf044013e66025bde1a612895f2d41e6",
            "engine-0.7-target-presentation-dev-v1-spec-freeze": "f5c098b2f5df2c93f5385a96bde1719c5e313a37",
            "engine-0.7-reviewer-host-dev-v1-spec-freeze": "fa87aac3c6fc602c2874b604f6e027a4d093784a"}
    path = "docs/ci-workflow-retirements.json"
    has_ledger = bool(git("ls-tree", sha, "--", path).strip())
    if has_ledger:
        ledger = json.loads(git("show", f"{sha}:{path}"))
        need(ledger["baseline_commit"] == BASE, "retirement baseline mismatch")
        for row in ledger["retired"]:
            tag, commit = row["trigger_tag"], row["trigger_commit"]
            need(isinstance(tag, str) and re.fullmatch(r"[A-Za-z0-9._/-]+", tag)
                 and SHA.fullmatch(commit) and pins.get(tag, commit) == commit,
                 "invalid retirement tag pin")
            pins[tag] = commit
    explicit_path = "docs/ci-historical-explicit-route-retirements.json"
    if git("ls-tree", sha, "--", explicit_path).strip():
        explicit = json.loads(git("show", f"{sha}:{explicit_path}"))
        need(explicit["baseline_commit"] == BASE, "explicit retirement baseline mismatch")
        for row in explicit["retired"]:
            if row.get("disposition") not in {"historical-fixed-checkout-replay", "historical-realworld-frozen-replay", "historical-cli-frozen-chain"}:
                continue
            tag, commit = row["trigger_tag"], row["trigger_commit"]
            need(isinstance(tag, str) and re.fullmatch(r"(?:eval-engine074-reference-(?:v1|v2|resume-v1)|engine07-realworld-development-v[23]-freeze|cli-normal-real24-development-v[12]|cli-repair-paired-real24-development-v2)", tag)
                 and SHA.fullmatch(commit) and pins.get(tag, commit) == commit,
                 "invalid explicit replay tag pin")
            pins[tag] = commit
    refs = remote_ref_map(git("ls-remote", "--tags", "origin"))
    check = check_remote_pins(refs, pins)
    if not has_ledger and check["status"] == "PASS":
        return finding("HOLD", "retirement_manifest_not_in_candidate", verified_base_tags=len(pins))
    return check


def main_source_check(refs, merged_sha):
    if "refs/heads/main" not in refs:
        return finding("HOLD", "remote_main_unavailable")
    if refs["refs/heads/main"] != merged_sha:
        return finding("HOLD", "remote_main_not_exact_release_merge",
                       remote_main=refs["refs/heads/main"], sha=merged_sha)
    return finding("PASS", "remote_main_exact_release_merge", sha=merged_sha)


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
    source["reviewed_remote_tags"] = historical_tag_checks(sha)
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
        current_main = main_source_check(remote_ref_map(git("ls-remote", "origin", "refs/heads/main")), merged_sha)
        if same_tree and ancestor and current_main["status"] == "PASS":
            post_merge = check_runs(get_runs(merged_sha, "push"), get_jobs,
                                    merged_sha, "main", "push", MAIN_REQUIRED)
            merged = finding(overall(post_merge.values()), "exact_merged_source_and_main_CI", sha=merged_sha)
        else:
            merged = finding("HOLD", "merge_tree_or_current_main_not_verified",
                             sha=merged_sha, remote_main_check=current_main)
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
