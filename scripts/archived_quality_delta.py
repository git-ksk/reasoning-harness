#!/usr/bin/env python3
"""Compare the pinned public reference cohort without rescoring or dispatch."""
import argparse
import json
from collections import Counter

import abstention_diagnostics as archive
import engine074_checkpoint_replay as checkpoint

RESUME_POLICY = archive.RESUME + "/policy.json"
RESUME_POLICY_PIN = "3f9b4b67bd21a7ad27768ec9df7ee8b077157f4868a0e15ebc7c551a3e11ef63"
BOOL_FIELDS = ("admitted", "displayed", "structural_pass", "citation_integrity",
               "semantic_review_required")


def need(condition, reason):
    if not condition:
        raise ValueError(reason)


def indexed(entries, slots, expected):
    result = {}
    for entry in entries:
        key = (entry["slot"], entry["arm"])
        need(key in slots and key not in result, "unexpected or duplicate slot")
        row = entry["historical_evaluation"]
        if row is not None:
            need(row["id"] == key[0] and row.get("arm", "candidate") == key[1]
                 and row["expected"] == expected[key[0]], "case identity mismatch")
            need(all(type(row.get(f)) is bool for f in BOOL_FIELDS), "missing structural metrics")
        result[key] = entry
    need(set(result) == slots, "cohort slot mismatch")
    return result


def compare_entries(entries, cases):
    """Project already recorded binary structural verdicts; no gold or scoring change."""
    expected = {c["id"]: c["expected"] for c in cases}
    need(len(expected) == len(cases) and len(cases) > 0
         and set(expected.values()) <= {"supported", "withheld"}, "case contract")
    slots = {(cid, arm) for cid in expected for arm in ("baseline", "candidate")}
    index = indexed(entries, slots, expected)
    summaries = {}
    pairs = []
    for arm in ("baseline", "candidate"):
        arm_entries = [index[cid, arm] for cid in expected]
        complete = [e for e in arm_entries if e["outcome"] in {"displayed", "withheld"}
                    and e["historical_evaluation"] is not None]
        rows = [e["historical_evaluation"] for e in complete]
        need(all(r["displayed"] == (e["outcome"] == "displayed")
                 for r, e in zip(rows, complete)), "display status mismatch")
        whole = len(complete) == len(expected)
        summaries[arm] = {
            "planned": len(expected), "complete": len(complete),
            "outcomes": dict(Counter(e["outcome"] for e in arm_entries)),
            "structural_passes": sum(r["structural_pass"] for r in rows) if whole else None,
            "supported_displayed": sum(r["expected"] == "supported" and r["displayed"] for r in rows) if whole else None,
            "negative_displayed": sum(r["expected"] == "withheld" and r["displayed"] for r in rows) if whole else None,
            "citation_failures": sum(not r["citation_integrity"] for r in rows),
            "semantic_review_required_rows": sum(r["semantic_review_required"] for r in rows),
            "formal_precision": None, "formal_recall": None, "formal_f1": None,
        }
    for cid in expected:
        a, b = (index[cid, arm] for arm in ("baseline", "candidate"))
        ar, br = a["historical_evaluation"], b["historical_evaluation"]
        comparable = all(e["outcome"] in {"displayed", "withheld"}
                         and e["historical_evaluation"] is not None for e in (a, b))
        change = "incomplete"
        if comparable:
            change = ("improved" if not ar["structural_pass"] and br["structural_pass"]
                      else "regressed" if ar["structural_pass"] and not br["structural_pass"]
                      else "unchanged")
        pairs.append({"id": cid, "expected": expected[cid], "change": change,
                      "baseline_outcome": a["outcome"], "candidate_outcome": b["outcome"],
                      "baseline_artifact_sha256": a["artifact_sha256"],
                      "candidate_artifact_sha256": b["artifact_sha256"],
                      "candidate_factors": b["factors"],
                      "baseline_logical_tokens": a["recorded_logical_total_tokens"],
                      "candidate_logical_tokens": b["recorded_logical_total_tokens"],
                      "baseline_stages": [s["stage"] for s in a["stages"]],
                      "candidate_stages": [s["stage"] for s in b["stages"]],
                      "candidate_replayed_stages": [s["stage"] for s in b["stages"] if s["replayed"] is True],
                      "baseline_citation_integrity": ar["citation_integrity"] if ar else None,
                      "candidate_citation_integrity": br["citation_integrity"] if br else None})
    full = all(r["complete"] == len(expected) for r in summaries.values())
    return {"complete_paired_cohort": full, "arms": summaries, "pairs": pairs,
            "paired_changes": dict(Counter(p["change"] for p in pairs)),
            "structural_pass_delta": (summaries["candidate"]["structural_passes"]
                                      - summaries["baseline"]["structural_passes"]) if full else None}


def report(root=archive.ROOT):
    need(archive.digest(root / RESUME_POLICY) == RESUME_POLICY_PIN, "resume policy pin")
    # Both helpers enforce the original archive digests and the two successor
    # request/response identities. Neither invokes the Engine or provider.
    cohorts = archive.report(root)["cohorts"]
    replay = checkpoint.replay(root)
    cases = archive.load(root / checkpoint.CASES)
    policy = archive.load(root / RESUME_POLICY)
    successor_policy = archive.load(root / checkpoint.POLICY)
    need(policy["cases_sha256"] == successor_policy["cases_sha256"] == checkpoint.CASES_PIN
         and policy["model"] == successor_policy["model"], "cohort/model identity")
    for k in ("max_output_tokens_per_call", "max_output_tokens_per_arm",
              "max_total_tokens_per_arm", "max_arm_seconds", "min_interval_ms"):
        need(policy[k] == successor_policy[k], "settings mismatch: " + k)
    original, prior, successor = cohorts
    need([c["run_id"] for c in cohorts] == [46701549933, 46761785316, 46768998395], "run identity")
    expected = {c["id"]: c["expected"] for c in cases}
    prior_index = indexed(prior["entries"], {(c, a) for c in expected for a in ("baseline", "candidate")}, expected)
    replacements = indexed(successor["entries"], {("L3-06", "candidate"), ("L3-07", "candidate")}, expected)
    need({c["case"] for c in replay["controls"]} == {c for c, _ in replacements}, "successor scope")
    integrated = dict(prior_index)
    for key, entry in replacements.items():
        need(prior_index[key]["outcome"] == "withheld" and entry["outcome"] == "displayed", "successor outcome scope")
        need([s["replayed"] for s in entry["stages"][:3]] == [True] * 3, "replay identity")
        integrated[key] = entry
    initial = compare_entries(original["entries"], cases)
    previous = compare_entries(prior["entries"], cases)
    combined = compare_entries(list(integrated.values()), cases)
    logical = {}
    for arm in ("baseline", "candidate"):
        entries = [e for (cid, a), e in integrated.items() if a == arm]
        need(all(type(e["recorded_logical_total_tokens"]) is int for e in entries), "missing logical usage")
        logical[arm] = {"logical_calls": sum(len(e["stages"]) for e in entries),
                        "known_logical_tokens": sum(e["recorded_logical_total_tokens"] for e in entries)}
    return {
        "schema": "reason-archived-quality-delta-v1",
        "scope": "pinned public reference structural development comparison; mixed replay and continuation, not fresh independent quality",
        "identity": {"cases_sha256": checkpoint.CASES_PIN, "model": policy["model"],
                     "baseline_runtime": policy["baseline"], "prior_candidate_runtime": policy["candidate"],
                     "successor_runtime": successor_policy["runtime"], "resume_policy_sha256": RESUME_POLICY_PIN,
                     "successor_policy_sha256": checkpoint.POLICY_PIN,
                     "scoring_basis": "original archived structural verdicts, no rescoring"},
        "original_incomplete": initial, "completed_prior": previous,
        "integrated_development": combined, "replaced_candidate_slots": sorted(c for c, _ in replacements),
        "physical_usage": successor["physical_usage"],
        "logical_usage": logical,
        "latency_comparison": None,
        "limitations": ["split and paced run; no comparable wall-clock latency",
                        "one historical unknown-usage attempt",
                        "mixed candidate runtimes; only two newly assessed stages",
                        "formal P/R/F1 and independent release/adoption acceptance not established"],
        "new_model_calls": 0, "release_authorized": False,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compact", action="store_true")
    args = parser.parse_args()
    result = report()
    if args.compact:
        for key in ("original_incomplete", "completed_prior", "integrated_development"):
            del result[key]["pairs"]
    print(json.dumps(result, indent=2, ensure_ascii=False, sort_keys=True))


if __name__ == "__main__":
    main()
