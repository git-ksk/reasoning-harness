#!/usr/bin/env python3
"""Historical offline exercise of #633. Never a live run or execution receipt."""
import datetime as dt
import json

import abstention_diagnostics as archive
from evaluation_checkpoint import (
    attestation_current, bounded_candidates, inspect_checkpoint, need,
    read_journal, request_identity,
)

POLICY = archive.TRANSFORM + "/policy.json"
POLICY_PIN = "e8f332fadfe677c9b707b911df2f02550bc26c85156ae5353184293cf0ac3a9e"
CASES = archive.RESUME + "/cases.json"
CASES_PIN = "e781e3b3c2e8237e8816e21216fcf083547a167b16e24395f4a189aea1e1809e"


def replay(root=archive.ROOT):
    # Bind immutable historical artifact identity before consuming any record.
    for name, sha in {**archive.ARCHIVE_PINS, POLICY: POLICY_PIN, CASES: CASES_PIN}.items():
        need(archive.digest(root / name) == sha, "metadata_pin")
    pins = {}
    for rid, manifest, directory in [
        (46701549933, archive.RESUME + "/prior-v2/manifest.json", archive.RESUME + "/prior-v2"),
        (46761785316, archive.TRANSFORM + "/prior-manifest.json", archive.TRANSFORM + "/prior-resume"),
        (46768998395, archive.SUCCESSOR + "/archive-manifest.json", archive.SUCCESSOR),
    ]:
        pins.update(archive.verified_archive(root, manifest, directory, rid))

    def load(path):
        need(path in pins, "artifact_not_manifested")
        return archive.load(root / path)

    def inspect(stem, expected, model):
        raw = load(stem + ".json")
        result = inspect_checkpoint(
            expected,
            read_journal(root / (stem + ".stages.jsonl"), pins[stem + ".stages.jsonl"]),
            read_journal(root / (stem + ".http.jsonl"), pins[stem + ".http.jsonl"]),
            model=model,
        )
        need(list(result.completed) == raw["stages"][:len(result.completed)], "saved_response_drift")
        need(result.known_tokens == raw["total_tokens"], "saved_usage_drift")
        need(result.output_tokens == raw["output_tokens"], "saved_output_drift")
        need(result.elapsed_ms <= raw["elapsed_ms"], "saved_elapsed_drift")
        return raw, result

    policy = archive.load(root / POLICY)
    model = policy["model"]
    prior = archive.TRANSFORM + "/prior-resume/"
    original = archive.RESUME + "/prior-v2/live/"
    successor = archive.SUCCESSOR + "/"
    summary = load(prior + "summary.json")
    need(summary["combined_attempts_observed"] == policy["historical_attempts"]
         and summary["combined_known_total_tokens_lower_bound"] == policy["historical_known_tokens"]
         and summary["historical_unknown_usage_attempts"] == policy["historical_unknown_attempts"],
         "historical_budget_drift")
    controls = []
    total_new = 0
    for case in ("L3-06", "L3-07"):
        offline = load(successor + "offline/" + case + ".json")
        final = load(successor + "live/" + case + ".json")
        need([s["stage"] for s in offline["stages"]] ==
             ["binding", "qualification", "translation", "assessment"], "stage_order")
        expected = [request_identity(s) for s in offline["stages"]]
        need(expected[-1]["request_sha256"] == policy["assessment_request_sha256"][case],
             "assessment_request_pin")
        raw, checkpoint = inspect(prior + case + "-candidate", expected, model)
        need(raw["observation"]["transform_rejected"] is True
             and raw["failure"] is None and len(checkpoint.completed) == 3, "prior_scope")
        candidates = bounded_candidates(
            checkpoint, allowed={"assessment"}, max_attempts=4,
            max_tokens=policy["max_total_tokens_per_arm"],
            max_elapsed_ms=policy["max_arm_seconds"] * 1000,
            new_token_reserve=expected[-1]["request_bytes"] + expected[-1]["request"]["max_tokens"] + 1024,
            new_elapsed_reserve_ms=360000, unknown_token_reserve=0, unknown_elapsed_reserve_ms=0,
            historical_elapsed_ms=raw["elapsed_ms"] - checkpoint.elapsed_ms,
        )
        need(checkpoint.output_tokens + expected[-1]["request"]["max_tokens"]
             <= policy["max_output_tokens_per_arm"], "output_budget")
        need(candidates == ("assessment",), "resume_selection")
        need(final["stages"][:3] == [{**s, "replayed": True} for s in checkpoint.completed]
             and request_identity(final["stages"][3]) == expected[-1], "successor_drift")
        journal_path = successor + "live/" + case + ".stages.jsonl"
        journal = read_journal(root / journal_path, pins[journal_path])
        need(journal[:3] == [{"event": "replay", "record": s} for s in final["stages"][:3]],
             "successor_replay_drift")
        http_path = successor + "live/" + case + ".http.jsonl"
        completed_successor = inspect_checkpoint(
            expected[-1:], journal[3:], read_journal(root / http_path, pins[http_path]), model=model)
        need(completed_successor.completed == (final["stages"][3],)
             and not completed_successor.undispatched, "successor_completion")
        controls.append({"case": case, "historically_undispatched": list(candidates),
                         "completed_prefix": [s["stage"] for s in checkpoint.completed],
                         "request_sha256": expected[-1]["request_sha256"],
                         "current_remaining_in_archived_successor": list(completed_successor.undispatched)})
        total_new += len(candidates)

    failed = load(original + "L3-02-baseline.json")
    raw, checkpoint = inspect(original + "L3-02-baseline", failed["stages"], model)
    need(checkpoint.interrupted == "qualification" and checkpoint.unknown_attempts == 1,
         "historical_failure_drift")
    need(total_new == policy["max_new_generation_calls"]
         and policy["historical_attempts"] + total_new <= policy["max_combined_generation_calls"],
         "cohort_budget")
    return {
        "scope": "historical planning exercise, not a new execution request",
        "historical_candidate_count": total_new,
        "controls": controls,
        "historical_503": {"interrupted": checkpoint.interrupted,
                           "unknown_attempts": checkpoint.unknown_attempts,
                           "known_tokens": checkpoint.known_tokens,
                           "unknown_token_reserve": policy["historical_failed_attempt_token_reserve"],
                           "resend_allowed": False},
        "historical_cohort_attempts": policy["historical_attempts"],
        "historical_cohort_known_tokens": policy["historical_known_tokens"],
        "historical_attestation_current": attestation_current(
            policy["billing_attestation"], dt.datetime.now(dt.timezone.utc)),
        "live_authorized": False,
        "live_dispatches": 0,
    }


if __name__ == "__main__":
    print(json.dumps(replay(), indent=2))
