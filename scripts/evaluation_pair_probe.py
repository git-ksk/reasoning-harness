"""Generate paired offline evidence using exact Git source objects; no provider access."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

from evaluation_checkpoint import need, strict_json
from evaluation_preflight import preflight

ROOT = Path(__file__).resolve().parents[1]
PROFILE = ROOT / "evaluation/engine075-signed-numeric-v1/profile.json"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def git(*args, cwd=ROOT):
    return subprocess.check_output(["git", *args], cwd=cwd, text=True).strip()


def run_pair(profile, output):
    profile, output = Path(profile).resolve(), Path(output).resolve()
    preflight(profile)
    p = strict_json(profile.read_bytes())
    need(p["profile"] == "engine075-signed-numeric-v1", "unsupported_probe")
    cases = strict_json((profile.parent / p["cases"]).read_bytes())
    inputs = json.dumps([{k: c[k] for k in ("id", "source", "statement", "kind")}
                         for c in cases], ensure_ascii=False)
    source = (profile.parent / "probe.rs").read_bytes()
    need(not output.exists(), "existing_output")
    env = {k: os.environ[k] for k in ("PATH", "HOME", "CARGO_HOME", "RUSTUP_HOME",
                                      "TMPDIR", "SYSTEMROOT") if k in os.environ}
    env.update(CARGO_NET_OFFLINE="true", CARGO_INCREMENTAL="0", CARGO_PROFILE_DEV_DEBUG="0")
    result = {"profile_sha256": digest(profile.read_bytes()), "probe_sha256": digest(source),
              "baseline": p["baseline"], "candidate": p["candidate"],
              "provider_calls": 0, "observations": []}
    with tempfile.TemporaryDirectory(prefix="reason-offline-pair-") as tmp:
        root = Path(tmp)
        env["CARGO_TARGET_DIR"] = str(root / "target")
        for arm in ("baseline", "candidate"):
            commit = p[arm]
            need(git("rev-parse", commit + "^{commit}") == commit, "source_object")
            checkout = root / arm
            git("worktree", "add", "--detach", str(checkout), commit)
            probe = checkout / "crates/reasoning-harness-core/examples/engine075_sign_probe.rs"
            try:
                need(git("rev-parse", "HEAD", cwd=checkout) == commit, "checkout_identity")
                need(not probe.exists(), "probe_path_collision")
                probe.parent.mkdir(exist_ok=True)
                probe.write_bytes(source)
                raw = subprocess.check_output(
                    ["cargo", "run", "--offline", "--locked", "-q", "-p",
                     "reasoning-harness-core", "--example", "engine075_sign_probe"],
                    cwd=checkout, env=env, input=inputs, text=True, timeout=180)
                for row in strict_json(raw):
                    row["arm"] = arm
                    request = row["raw_request"]
                    if request is not None:
                        data = request.encode("utf-8")
                        row["record"] = {"stage": "assessment", "request": strict_json(data),
                                         "request_sha256": digest(data), "request_bytes": len(data)}
                    result["observations"].append(row)
            finally:
                # Only this temporary worktree is affected. The original
                # checked-out repo, target cache and evaluation history stay intact.
                if probe.exists() and probe.read_bytes() == source:
                    probe.unlink()
                git("worktree", "remove", str(checkout))
    result["paired_request_identity"] = compare(result["observations"], cases)
    # Exclusive write. Failed/incomplete evidence never becomes an accepted manifest.
    with output.open("x", encoding="utf-8") as stream:
        json.dump(result, stream, ensure_ascii=False, indent=2)
        stream.write("\n")
    # Preserve the actual observation if validation subsequently fails.
    preflight(profile, output)
    return result


def compare(rows, cases):
    slots = {(r["case_id"], r["arm"]): r for r in rows}
    need(len(slots) == len(rows) == 2 * len(cases), "pair_coverage")
    identical = 0
    for c in cases:
        a, b = (slots[(c["id"], arm)] for arm in ("baseline", "candidate"))
        for r in (a, b):
            if r["outcome"] == "request":
                raw = r["raw_request"].encode("utf-8")
                need(digest(raw) == r["record"]["request_sha256"]
                     and len(raw) == r["record"]["request_bytes"]
                     and strict_json(raw) == r["record"]["request"], "serialized_request_mismatch")
            else:
                need(r["raw_request"] is None and "record" not in r, "blocked_request_present")
            need(r["negative_rejected"] is True and r["missing_rejected"] is True,
                 "assessment_boundary")
            need(r["favorable_materialized"] == c[r["arm"] + "_request_expected"],
                 "materialization_boundary")
        if c["candidate_request_expected"]:
            need(a["record"] == b["record"], "faithful_request_drift")
            need(a["finalization"] == b["finalization"], "faithful_finalization_drift")
            identical += 1
        else:
            need(b["outcome"] == "blocked" and b["reason"] == "NumericPrecisionExpansion"
                 and not b["finalization"]["citations"] and b["finalization"].get("text") is None,
                 "adverse_candidate_leak")
    return identical


def verify_saved(profile, observation, expected_sha256):
    profile, observation = Path(profile).resolve(), Path(observation).resolve()
    raw = observation.read_bytes()
    need(digest(raw) == expected_sha256, "observation_digest")
    result = strict_json(raw)
    preflight(profile, observation)
    p = strict_json(profile.read_bytes())
    need(result["probe_sha256"] == digest((profile.parent / "probe.rs").read_bytes()),
         "probe_digest")
    need(type(result["provider_calls"]) is int and result["provider_calls"] == 0,
         "provider_call_count")
    cases = strict_json((profile.parent / p["cases"]).read_bytes())
    pairs = compare(result["observations"], cases)
    need(type(result["paired_request_identity"]) is int
         and result["paired_request_identity"] == pairs, "pair_identity_count")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--profile", default=PROFILE)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--output")
    mode.add_argument("--verify-observation")
    parser.add_argument("--expected-sha256")
    args = parser.parse_args()
    if args.verify_observation:
        if not args.expected_sha256:
            parser.error("--expected-sha256 is required to verify archived observations")
        r = verify_saved(args.profile, args.verify_observation, args.expected_sha256)
    else:
        if args.expected_sha256:
            parser.error("--expected-sha256 applies only to archived observations")
        r = run_pair(args.profile, args.output)
    print(json.dumps({"slots": len(r["observations"]),
                      "identical_faithful_pairs": r["paired_request_identity"],
                      "provider_calls": 0, "live_authorized": False}))


if __name__ == "__main__":
    main()
