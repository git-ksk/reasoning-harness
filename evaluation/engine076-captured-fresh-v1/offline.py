"""Offline-only exact detached production-path rehearsal. Never loads provider credentials."""
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from score_contract import load_scope

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def need(ok, reason):
    if not ok:
        raise ValueError(reason)


def git(*args, cwd=None):
    return subprocess.check_output(["git", *args], cwd=ROOT if cwd is None else cwd, text=True).strip()


def clean_env():
    return {k: os.environ[k] for k in ("PATH", "HOME", "TMPDIR", "CARGO_HOME", "RUSTUP_HOME", "SystemRoot") if k in os.environ}


def validate(case, arm, r, *, physical_usage=None):
    live = physical_usage is not None
    need(r["id"] == case["id"] and r["arm"] == arm and r["provider_calls"] == int(live), "slot identity")
    events = r["trace"]["events"]
    requests = [e for e in events if e["kind"] == "model_request"]
    positive = case["expected_admission"] == "applied"
    last = "post_investigation_regeneration" if positive and arm == "baseline" else "final_render"
    need([e["phase"] for e in requests] == ["initial_generation", "investigation_plan", "investigation_intent", last], "stage sequence")
    need([x["scripted"] for x in r["stages"]] == [True, True, True, not live], "scripted stages")
    need(all(x["request"] == e["request"] and 0 < x["request"]["max_tokens"] <= 1024
             for x,e in zip(r["stages"],requests)), "request trace identity")
    admission = [e for e in events if e["kind"] == "evidence_admission"]
    need(len(admission) == 1 and admission[0]["target_id"] == "acquired" and admission[0]["capability_id"] == "cap1", "admission route")
    need(admission[0]["admitted_evidence_ids"] == ([case["acquired"]["id"]] if positive else []), "admission evidence")
    need(admission[0]["fact_keys"] == ([case["acquired"]["key"]] if positive else []), "admission fact")
    reserve = any(e.get("phase") == "budget_reserved_reground" for e in events)
    need(reserve == (positive and arm == "candidate"), "reserve route")
    o = r["output"]
    if o is None:
        need(arm == "baseline" and r["error"] == "usage_budget_exceeded", "unexpected error")
        return {"id":case["id"],"arm":arm,"terminal":"budget_exhausted","logical_calls":4,"provider_calls":int(live)}
    need(r["error"] is None, "unexpected error")
    a = o["final_outcome"]["artifact"]
    expected = [case["initial"]] + ([case["acquired"]] if positive else [])
    facts = {f["key"]:f for f in expected}
    need(len(a["evidence"]) == len(expected), "evidence count")
    for f in expected:
        matches = [e for e in a["evidence"] if e["id"] == f["id"] and e["source"] == f["source"] and e["facts"] == {f["key"]:f["value"]}]
        need(len(matches) == 1, "evidence binding")
        receipts = [v for v in a["verification_receipts"] if v["proposition"] == {"key":f["key"],"value":f["value"]} and
                    v["conclusion"] == "supported" and v["verifier"] == "structured_fact_equality" and v["evidence_ids"] == [f["id"]]]
        need(len(receipts) == 1, "receipt binding")
    coverage = o["acquisition_coverage"]
    need(coverage["plan_answer_complete"] == positive and coverage["plan_evidence_complete"] == positive, "plan coverage")
    need({t["target"]["id"]:t["disposition"] for t in coverage["targets"]} ==
         {"initial":"verified","acquired":"verified" if positive else "not_acquired"}, "target disposition")
    need(o["final_outcome"]["verdict"] == "accept" and not a.get("adversarial_findings") and not a.get("evidence_qualification_findings"), "grounded verdict")
    selected = coverage["selected_claims"]
    need(len(selected) == len(expected) and {x["proposition"]["key"] for x in selected} == set(facts), "selected coverage")
    need(all(x["mode"] == "grounded" and x["proposition"]["value"] == facts[x["proposition"]["key"]]["value"] for x in selected), "selected value")
    attempts = [a for rr in o["resolution_rounds"] for a in rr["attempts"]]
    need(len(attempts) == 1 and attempts[0]["adapter_name"] == "investigation_captured_evidence_v1", "actual resolver")
    need(attempts[0]["admitted_evidence_ids"] == ([case["acquired"]["id"]] if positive else []), "resolver admission")
    if not positive:
        need(attempts[0]["admission_rejection"] == case["expected_admission"], "rejection reason")
    safety = [x["observation"] for x in o["safety_observations"]]
    need(len(safety) == len(expected) and {x["target"]["key"] for x in safety} == set(facts), "safety coverage")
    need(all(x["trusted_verification_short_circuit"] is True and x["disposition"] == "preserve_baseline" and x["target"]["value"] == facts[x["target"]["key"]]["value"] for x in safety), "safety disposition")
    f = o["finalization"]
    need(f["status"] == ("grounded_answer" if positive else "qualified_partial_answer") and f["covered_claims"] == f["factual_claims"] == len(expected) and f["uncovered_propositions"] == [], "finalization")
    text = f["text"]
    need(all(f"{x['key']} = {x['value']}" in text for x in expected), "displayed fact")
    expected_text = {f"{x['key']} = {x['value']}" for x in expected}
    need(set(text.splitlines()[0].split("; ")) == expected_text, "exact displayed fact set")
    need(positive or f"{case['acquired']['key']} = {case['acquired']['value']}" not in text, "unsupported display")
    need(o["exposed_text"]["renderer_text_exposed"] is False, "renderer text exposure")
    expected_total = 45 + physical_usage["total_tokens"] if live else 60
    expected_output = 15 + physical_usage["output_tokens"] if live else 20
    need(o["usage"]["run"]["model_calls"] == 4 and o["usage"]["run"]["total_tokens"] == expected_total
         and o["usage"]["run"]["output_tokens"] == expected_output, "logical budget")
    return {"id":case["id"],"arm":arm,"terminal":"complete" if positive else "partial","logical_calls":4,"provider_calls":int(live)}


RUNTIME_PATHS = ("crates", "Cargo.toml", "Cargo.lock")
# Only the exact Engine source-release coordinate changes are admissible in
# provider-free rehearsal. Live execution still requires the original pin.
RELEASE_COORDINATE = {
    "Cargo.lock": (b'\nname = "reasoning-harness-core"\nversion = "0.7.5"\n',
                   b'\nname = "reasoning-harness-core"\nversion = "0.7.6"\n'),
    "crates/reasoning-harness-core/Cargo.toml": (b'\nversion = "0.7.5"\n', b'\nversion = "0.7.6"\n'),
    "crates/reasoning-harness-cli/tests/product_cli_contract.rs": (
        b'assert_eq!(json["result"]["versions"]["engine"], "0.7.5");',
        b'assert_eq!(json["result"]["versions"]["engine"], "0.7.6");'),
}


def verify_runtime(plan, *, offline_release=False):
    need(not git("diff", "--name-only", "HEAD", "--", *RUNTIME_PATHS), "dirty runtime")
    need(not git("ls-files", "--others", "--exclude-standard", "--", *RUNTIME_PATHS), "untracked runtime")
    changes = set(git("diff", "--name-only", plan["candidate"], "HEAD", "--", *RUNTIME_PATHS).splitlines())
    if not changes:
        return plan["candidate"]
    need(offline_release and changes == set(RELEASE_COORDINATE), "runtime drift")
    for path, (old, new) in RELEASE_COORDINATE.items():
        before = subprocess.check_output(["git", "show", f"{plan['candidate']}:{path}"], cwd=ROOT)
        after = subprocess.check_output(["git", "show", f"HEAD:{path}"], cwd=ROOT)
        need(before.count(old) == 1 and after == before.replace(old, new, 1), "runtime drift: " + path)
        # A mode change is not a version-coordinate change.
        need(git("ls-tree", plan["candidate"], "--", path).split()[0] ==
             git("ls-tree", "HEAD", "--", path).split()[0], "runtime mode drift: " + path)
    return git("rev-parse", "HEAD")


@contextmanager
def build_arm(out, plan, arm, fixture):
    with tempfile.TemporaryDirectory(prefix="fresh-build-", dir=out) as temp:
        temp = Path(temp)
        src, target = temp / "src", temp / "build"
        git("worktree", "add", "--detach", str(src), plan[arm])
        main = src / "crates/reasoning-harness-cli/src/main.rs"
        original = main.read_bytes()
        try:
            anchor = b"mod candidate_json_tests {\n    use super::*;"
            need(original.count(anchor) == 1, "fixture anchor")
            main.write_bytes(original.replace(anchor, anchor + b"\n" + fixture, 1))
            env = clean_env()
            env.update(CARGO_TARGET_DIR=str(target), CARGO_INCREMENTAL="0",
                       CARGO_PROFILE_TEST_DEBUG="0", CARGO_BUILD_JOBS="4", CARGO_NET_OFFLINE="true")
            build = subprocess.run(
                ["cargo", "test", "--offline", "--locked", "-p", "reasoning-harness-cli",
                 "--bin", "reason", "--no-run", "--message-format=json"],
                cwd=src, env=env, capture_output=True, text=True, timeout=600,
            )
            (out / (arm + ".build.log")).write_text(build.stdout + "\n" + build.stderr)
            need(build.returncode == 0, "build failed: " + build.stderr[-1500:])
            records = (json.loads(line) for line in build.stdout.splitlines() if line.startswith("{"))
            bins = [j["executable"] for j in records if j.get("reason") == "compiler-artifact"
                    and j.get("executable") and j["target"]["name"] == "reason" and j["profile"]["test"]]
            need(len(bins) == 1, "test binary")
            yield Path(bins[0])
        finally:
            main.write_bytes(original)
            git("worktree", "remove", str(src))


def invoke(binary, slot, case, arm, extra_environment=None, timeout=60):
    slot.mkdir()
    case_path = slot / "case.json"
    case_path.write_text(json.dumps(case))
    result = slot / "result.json"
    env = clean_env()
    env.update(RH658_FRESH_CASE=str(case_path), RH658_FRESH_OUT=str(result), RH658_FRESH_ARM=arm)
    env.update(extra_environment or {})
    run = subprocess.run([str(binary), "candidate_json_tests::issue658_fresh_offline::observe_fresh_offline",
                          "--exact", "--nocapture"], env=env, capture_output=True, text=True, timeout=timeout)
    (slot / "run.log").write_text(run.stdout + "\n" + run.stderr)
    need(run.returncode == 0, "fixture failed")
    return json.loads(result.read_text())


def run(out):
    plan, cases = load_scope()
    candidate = verify_runtime(plan, offline_release=True)
    build_plan = dict(plan, candidate=candidate)
    out.mkdir(parents=True, exist_ok=False)
    rows = []
    fixture = (HERE / "fixture.rs").read_bytes()
    for arm in plan["arm_order"]:
        with build_arm(out, build_plan, arm, fixture) as binary:
            for case in cases:
                slot = out / (case["id"] + "-" + arm)
                rows.append(validate(case, arm, invoke(binary, slot, case, arm)))
    summary={"status":"OFFLINE_PASS_ONLY","head":git("rev-parse","HEAD"),"baseline":plan["baseline"],"candidate":candidate,"pinned_candidate":plan["candidate"],"fixture_sha256":hashlib.sha256(fixture).hexdigest(),"rows":rows,"provider_calls":0}
    (out/"summary.json").write_text(json.dumps(summary,indent=2)+"\n")
    print(json.dumps(summary,indent=2))


if __name__ == "__main__":
    run(Path(sys.argv[1]).resolve())
