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


SCORED = "evaluation/cli-repair-paired-real24-development-v2/"
SCORED_PINS = {
    "receipt.json": "2e964414858613223af8c26c3ddd28901b197d004b594b26dd73a04eb421cd1c",
    "runtime-proof.json": "28b9327a0736b2844801945a350f69b9912f5eb94b49657c395b919a20b16a78",
    "execution-observation-summary.json": "4c99fdb534f1ceb7372f6e0f8a5282d04ffae07587d15727aeb65afec6746fe6",
    "first-score/report.json": "be4f58e4436fcd282eb7cfd81c8b6c030cd769a9203fe7d4123c63604c8d797e",
    "first-score/score-origin.json": "feb065a2c5b429e64ac3e41a91468d4e18f4728bed873385fe732af9a5067134",
    "first-score/analysis-freeze.json": "45ad679943fcc056052503d8a9583f17c6c8c524abb27ce8b7ec3712f97ddccc",
    "first-score/semantic-review-method.json": "c8006605248fb34e77b0e25cbc28b0fd31c84d4ff41aacd549c90b27c41c9367",
    "first-score/encoding-verification.json": "8353f756631315eb36ebeade6b4afb599c87936f3cbea4deae58d3ae820d9d9a",
    "postrun-review/semantic-interpretation.json": "a52e50c0583039d29bddf2a4ff17edb8a134a72eaef10626222908e6f6247f11",
}


def scored_report(root=archive.ROOT):
    """Project one archived first-score report; never rescore private rows."""
    files = {}
    for name, digest in SCORED_PINS.items():
        path = root / SCORED / name
        need(archive.digest(path) == digest, "scored archive pin: " + name)
        files[name] = archive.load(path)
    receipt = files["receipt.json"]
    origin = files["first-score/score-origin.json"]
    freeze = files["first-score/analysis-freeze.json"]
    score = files["first-score/report.json"]
    obs = files["execution-observation-summary.json"]
    proof = files["runtime-proof.json"]
    review = files["postrun-review/semantic-interpretation.json"]
    receipt_hash = SCORED_PINS["receipt.json"]
    need(all(x == receipt_hash for x in (
        origin["original_execution_receipt_sha256"], freeze["execution_receipt_sha256"],
        score["execution_receipt_sha256"], obs["execution_receipt_sha256"],
        review["inputs"]["execution_receipt_sha256"])), "score receipt mismatch")
    need(origin["run_id"] == freeze["actual_run_id"] == obs["run_id"] == 40248051474,
         "scored run mismatch")
    need(origin["runtime_source_commit"] == obs["runtime_source_commit"]
         == proof["source_commit"] == receipt["source_commit"], "scored runtime mismatch")
    need(receipt["runtime_proof_sha256"] == SCORED_PINS["runtime-proof.json"]
         and receipt["protocol_sha256"] == proof["protocol_sha256"]
         and receipt["consumed_M1_sha256"] == freeze["consumed_M1_sha256"]
         and receipt["development_scoring_driver_sha256"] == origin["development_scoring_driver_sha256"]
         and origin["actual_local_scoring_image_id"] in proof["archive_verified_image_ids"],
         "scoring identity mismatch")
    need(origin["frozen_input_and_output_sha256"] == {
        name.removeprefix("first-score/"): SCORED_PINS[name] for name in (
            "first-score/report.json", "first-score/analysis-freeze.json",
            "first-score/semantic-review-method.json", "first-score/encoding-verification.json")},
         "score origin pin mismatch")
    need(obs["first_score_report_sha256"] == review["inputs"]["report_sha256"] == SCORED_PINS["first-score/report.json"]
         and obs["analysis_freeze_sha256"] == review["inputs"]["analysis_freeze_sha256"] == SCORED_PINS["first-score/analysis-freeze.json"]
         and review["inputs"]["rows_sha256"] == origin["private_scored_rows_sha256"]
         and origin["first_score_returncode"] == 0 and origin["automatic_retry"] is False
         and freeze["first_scoring_only"] is True and score["accuracy_acceptance"] is False
         and score["fresh_accuracy_cases"] == 0, "first-score authority mismatch")
    groups = score["descriptive_by_provider_track_arm_family"]
    results = {}
    for provider in ("google", "mistral", "groq"):
        for track in ("e2e_normal", "helper_opt_in"):
            key = provider + "/" + track
            a, b = (groups[key + "/" + arm] for arm in ("baseline", "candidate"))
            planned = score["source_denominators"]["cases"]
            for row in (a, b):
                need(type(row["complete_rows"]) is int
                     and row["planned_rows"] == planned
                     and 0 <= row["complete_rows"] <= planned
                     and row["incomplete_rows"] == planned - row["complete_rows"],
                     "score denominator mismatch")
                need(set(row["case_metrics"]) == {"precision", "recall", "f1"}
                     and all(v is None or (type(v) in (int, float) and 0 <= v <= 1)
                             for v in row["case_metrics"].values()), "invalid recorded metric")
            gate = score["provider_tracks"][key]
            complete = a["complete_rows"] == b["complete_rows"] == planned
            full_delta = None
            partial = None
            cases = None
            if complete:
                need(gate["measurement_status"] == "COMPLETE"
                     and gate["actual_answer_f1"] == b["case_metrics"]["f1"],
                     "full score identity mismatch")
                # These two complete groups are explicitly paired in the
                # pinned independent interpretation of the frozen report.
                h = review["helper"]["evidence"][provider]
                need(h["baseline_metrics_copied_from_first_report"] == a["case_metrics"]
                     and h["candidate_metrics_copied_from_first_report"] == b["case_metrics"],
                     "review metric mismatch")
                full_delta = {m: b["case_metrics"][m] - a["case_metrics"][m]
                              if a["case_metrics"][m] is not None and b["case_metrics"][m] is not None
                              else None for m in a["case_metrics"]}
                cases = []
                for cid, pair in sorted(h["case_evidence"].items()):
                    x, y = pair["baseline"], pair["candidate"]
                    need(x["case"] == y["case"] == cid and x["arm"] == "baseline"
                         and y["arm"] == "candidate" and x["complete"] is True
                         and y["complete"] is True, "review case binding")
                    cases.append({"id": cid, "baseline_decision": x["decision"],
                                  "candidate_decision": y["decision"],
                                  "baseline_useful": x["complete_useful_answer"],
                                  "candidate_useful": y["complete_useful_answer"]})
            else:
                need(gate["actual_answer_f1"] is None, "incomplete full score")
                if key == "google/e2e_normal":
                    r = review["google_normal"]
                    need(r["complete_rows_per_arm"] == a["complete_rows"] == b["complete_rows"]
                         and r["baseline_metrics_copied_from_first_report"] == a["case_metrics"]
                         and r["candidate_metrics_copied_from_first_report"] == b["case_metrics"],
                         "partial comparison identity")
                    partial = {"same_complete_subset": True, "excluded_case": r["excluded_case_both_arms"],
                               "baseline": a["case_metrics"], "candidate": b["case_metrics"],
                               "scope": "descriptive same 23 cases only; not full-cohort acceptance"}
            results[key] = {
                "model": receipt["provider_profiles"][provider]["model"],
                "planned": planned, "baseline_complete": a["complete_rows"],
                "candidate_complete": b["complete_rows"],
                "status": "complete_development" if complete else
                          "not_run" if a["complete_rows"] == b["complete_rows"] == 0 else "incomplete",
                "baseline_full_metrics": a["case_metrics"] if complete else None,
                "candidate_full_metrics": b["case_metrics"] if complete else None,
                "full_metric_delta": full_delta, "matched_partial_description": partial,
                "reviewed_case_subset": cases,
                "citation_counts_recorded": {"baseline": a["citation_counts"], "candidate": b["citation_counts"]},
                "safety_certified": False,
            }
    return {
        "schema": "reason-archived-scored-delta-v1",
        "scope": score["measurement_scope"], "run_id": obs["run_id"],
        "receipt_sha256": receipt_hash, "report_sha256": SCORED_PINS["first-score/report.json"],
        "scorer_sha256": origin["development_scoring_driver_sha256"],
        "consumed_corpus_sha256": receipt["consumed_M1_sha256"],
        "groups": results, "recorded_runtime_efficiency": score["runtime_efficiency"],
        "operational_usage": {provider: info["operational"] for provider, info in obs["providers"].items()},
        "limitations": ["public frozen score projection; private raw and scored rows not independently revalidated",
                        "helper per-case evidence is only the reviewed eight-case subset",
                        "ordinary incomplete or held groups have no full metric delta",
                        "no new independent accuracy cases or adoption approval"],
        "new_model_calls": 0, "release_authorized": False,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compact", action="store_true")
    parser.add_argument("--scored", action="store_true", help="project pinned first-score metrics")
    args = parser.parse_args()
    if args.scored:
        print(json.dumps(scored_report(), indent=2, ensure_ascii=False, sort_keys=True))
        return
    result = report()
    if args.compact:
        for key in ("original_incomplete", "completed_prior", "integrated_development"):
            del result[key]["pairs"]
    print(json.dumps(result, indent=2, ensure_ascii=False, sort_keys=True))


if __name__ == "__main__":
    main()
