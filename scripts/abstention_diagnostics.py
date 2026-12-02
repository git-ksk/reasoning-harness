#!/usr/bin/env python3
"""Read-only diagnostic projection of the public Engine 0.7.4 reference archives.

No scoring, provider calls, runtime imports or dispatch. Categories describe
observed factors, not inferred root causes or permission to promote evidence.
"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RESUME = "evaluation/engine074-reference-resume-v1"
TRANSFORM = "evaluation/engine074-reference-transform-v1"
SUCCESSOR = "evaluation/engine074-reference-transform-v2-first-observation"
REVIEW = "docs/engine-0.7.4-development-validation.md"

# Exact serialized Core codes / reference runner failures, scoped to their
# emitting stage. Positive signals and ambiguous codes are not causal proof.
CODES = {
    "relevance": {
        "required_identity_anchor_missing": "identity",
        "model_relevant_blocked_by_identity": "identity",
        "negative_target_distinct_entity_confirmed": "identity",
        "negative_target_absence_confirmed": "identity",
        "negative_local_target_absence_confirmed": "identity",
        "local_qualification_rejects_target": "identity",
        "local_qualification_rejects_relation": "relation",
        "local_qualification_disagreement": "semantic_disagreement",
        "explicit_local_absence_confirmed": "evidence_insufficient",
        "negative_candidate_safety_abstained": "safety",
        "positive_candidate_safety_abstained": "safety",
    },
    "identity_scope": {"distinct_target": "identity", "target_absent": "identity"},
    "relation_scope": {"different_relation": "relation", "relation_absent": "evidence_insufficient"},
    "scope_risk": {"context_gap": "evidence_insufficient", "identity_mapping": "identity",
                   "ownership_scope": "identity"},
    "answer_safety": {"d3_precondition": "safety", "evidence_insufficient": "evidence_insufficient",
                      "evidence_mixed": "evidence_mixed"},
    "resolution": {"missing_support": "evidence_insufficient"},
    "investigation_stop": {"action_budget": "budget", "round_budget": "budget"},
    "operation": {"provider_failure": "provider", "provider_timeout": "provider",
                  "Transport": "provider", "Provider": "provider", "Timeout": "provider",
                  "RateLimit": "provider", "Quota": "provider", "Credentials": "provider",
                  "ProviderUnavailable": "provider", "prospective_budget": "budget",
                  "cancelled": "cancelled", "usage_unknown": "unknown",
                  "process_or_capture_failure": "unknown"},
    "acquisition": {"not_acquired": "acquisition_missing",
                    "unverified": "evidence_unverified",
                    "verified_not_selected": "selection_gap",
                    "conflicting_or_blocked": "conflict_or_blocked"},
    "semantic_decidability": {
        "missing_target_binding": "identity",
        "missing_proposition_binding": "relation",
        "no_evidence_for_explicit_requirement": "evidence_insufficient",
        "no_qualified_evidence_for_explicit_requirement": "evidence_insufficient",
        "conflicting_qualified_evidence": "contradiction",
    },
}
ARCHIVE_PINS = {
    RESUME + "/prior-v2/manifest.json": "36b679205114423c41604d9adac54bd440a57b706fe74153bb0c01272cc4e5b4",
    TRANSFORM + "/prior-manifest.json": "a23741a579912ece16ac4edcd3f6a37d760408a45367c05ab22dafa2f361d647",
    SUCCESSOR + "/archive-manifest.json": "39a984595a1b369e1c920863dd42d7509ffca414110ba965f95cdab0b6492fbd",
    REVIEW: "f49154be0eb86932d0fb6925240a4464f68168f166ad53b4f062e1d85db8c60e",
}
WITHHELD = {"unresolved", "abstain", "requires_verification"}
DISPLAYED = {"grounded_answer", "qualified_partial_answer"}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load(path):
    return json.loads(path.read_text(encoding="utf-8"))


def acquisition_signals(coverage, target_id):
    """Project the existing CLI View/Snapshot only for the matching target.
    A missing plan/target is not proof that retrieval was skipped.
    """
    if not isinstance(coverage, dict) or target_id is None:
        return []
    matches = [t for t in coverage.get("targets", [])
               if t.get("target", {}).get("id") == target_id]
    if len(matches) != 1:
        return []
    return [{"stage": "acquisition", "code": matches[0].get("disposition")}]


def project(record, evaluation=None, http=None, reviewed=(), extra_signals=()):
    """One target, one observation. extra_signals are typed adapter inputs,
    not free text. Missing target telemetry remains missing.
    """
    record = record or {}
    obs = record.get("observation") or {}
    ass = obs.get("assessment") or {}
    effective = obs.get("effective") or {}
    final = obs.get("finalization") or {}
    attribution = final.get("source_attribution") or {}
    status = final.get("status")
    failure = record.get("failure")
    factors = []
    signals = []

    def signal(stage, code, category=None):
        if not isinstance(code, str):
            return
        item = {"stage": stage, "code": code}
        signals.append(item)
        category = category or CODES.get(stage, {}).get(code)
        if category:
            factors.append({**item, "category": category, "origin": "observed"})

    for reason in ass.get("reasons", []):
        signal("relevance", reason)
    for stage in ("identity_scope", "relation_scope", "scope_risk"):
        signal(stage, effective.get(stage))
    if obs.get("transform_rejected") is True:
        signal("transform_guard", "transform_rejected", "transform")
    if attribution.get("conflict_target_ids") and ass.get("target_id", record.get("id")) in attribution["conflict_target_ids"]:
        signal("finalization", "conflict_target_ids", "contradiction")
    if failure:
        signal("operation", failure)
    stages = []
    for s in record.get("stages", []):
        response = s.get("response") or {}
        usage = response.get("usage")
        stages.append({"stage": s.get("stage"), "request_sha256": s.get("request_sha256"),
                       "replayed": s.get("replayed"), "failure": s.get("failure"),
                       "usage": usage, "provider_attempts": response.get("provider_attempts")})
        if s.get("failure"):
            signal("operation", s["failure"])
            # Keep the operation category and the actual failing stage.
            signals.append({"stage": s.get("stage"), "code": s["failure"]})
    for s in [*extra_signals, *acquisition_signals(
            obs.get("acquisition_coverage"), ass.get("target_id", record.get("id")))]:
        signal(s["stage"], s["code"])
    for event in http or []:
        if event.get("event") == "http_response" and event.get("error_class"):
            signal("transport", event["error_class"],
                   "provider" if event["error_class"] == "provider_unavailable" else None)
    # Reviewed fixture context is separate from runtime causality; never
    # manufacture a Core reason or convert an operational failure to abstention.
    factors.extend(dict(f) for f in reviewed)
    expected = (evaluation or {}).get("expected")
    if failure or any(s["failure"] for s in stages):
        outcome = "operationally_incomplete"
    elif status in DISPLAYED:
        outcome = "displayed"
    elif status in WITHHELD:
        outcome = "withheld"
    else:
        outcome = "unobserved"
    assessment = "not_established"
    if outcome == "withheld" and expected == "withheld" and (evaluation or {}).get("structural_pass") is True:
        assessment = "expected_withholding"
    elif outcome == "withheld" and expected == "supported" and (evaluation or {}).get("structural_pass") is False:
        assessment = "development_expected_answer_missing"
    if outcome != "displayed" and not any(f["origin"] == "observed" for f in factors):
        factors.append({"stage": "diagnostics", "code": None, "category": "unknown",
                        "origin": "missing_or_unclassified"})
    # An observed category is not evidence that it is the sole cause.
    return {"target_id": ass.get("target_id", record.get("id")), "evidence_id": ass.get("evidence_id"),
            "source_id": ass.get("source_id"), "outcome": outcome, "assessment": assessment,
            "finalization_status": status, "attribution_status": attribution.get("status"),
            "coverage": {k: final[k] for k in ("factual_claims", "covered_claims",
                                               "factual_claim_coverage", "uncovered_propositions") if k in final},
            "acquisition_coverage": obs.get("acquisition_coverage"),
            "failure": failure, "relevance_disposition": ass.get("disposition"),
            "signals": signals, "factors": factors, "stages": stages,
            "http": http, "recorded_logical_total_tokens": record.get("total_tokens"),
            "historical_evaluation": evaluation,
            "missing_telemetry": [name for name, present in (
                ("assessment", bool(ass)), ("finalization", bool(final)),
                ("acquisition_coverage", obs.get("acquisition_coverage") is not None),
                ("http", http is not None), ("stages", "stages" in record))
                if not present]}


def verified_archive(root, manifest_path, directory, run_id):
    manifest = load(root / manifest_path)
    if manifest["run_id"] != run_id:
        raise ValueError("archive run identity mismatch")
    base = root / directory
    for name, sha in manifest["files"].items():
        path = base / name
        if not path.resolve().is_relative_to(base.resolve()) or digest(path) != sha:
            raise ValueError("archive integrity mismatch: " + name)
    return {str(Path(directory) / name): sha for name, sha in manifest["files"].items()}


def report(root=ROOT):
    # Existing manifests and summaries are the source of truth for scoring
    # and physical usage. Never add logical prefix usage across runs.
    for name, sha in ARCHIVE_PINS.items():
        if digest(root / name) != sha:
            raise ValueError("pinned archive metadata mismatch: " + name)
    archives = {}
    for rid, manifest, directory in [
        (46701549933, RESUME + "/prior-v2/manifest.json", RESUME + "/prior-v2"),
        (46761785316, TRANSFORM + "/prior-manifest.json", TRANSFORM + "/prior-resume"),
        (46768998395, SUCCESSOR + "/archive-manifest.json", SUCCESSOR),
    ]:
        archives.update(verified_archive(root, manifest, directory, rid))

    def archived(path):
        if path not in archives:
            raise ValueError("unmanifested archive input: " + path)
        return load(root / path)

    original = RESUME + "/prior-v2/live"
    continuation = TRANSFORM + "/prior-resume"
    successor = SUCCESSOR + "/live"
    cohorts = []
    for run, folder in [(46701549933, original), (46761785316, continuation),
                        (46768998395, successor)]:
        summary_path = folder + "/summary.json"
        summary = archived(summary_path)
        rows = {(r["id"], r.get("arm", "candidate")): r for r in summary["rows"]}
        slots = ([(f"L3-{i:02}", arm) for i in range(1, 9) for arm in ("baseline", "candidate")]
                 if folder != successor else [("L3-06", "candidate"), ("L3-07", "candidate")])
        entries = []
        for cid, arm in slots:
            row = rows.get((cid, arm))
            stem = cid if folder == successor else f"{cid}-{arm}"
            path = folder + "/" + stem + ".json"
            if folder == continuation and row and row.get("origin") == "original-v2":
                path = original + "/" + stem + ".json"
            raw = archived(path) if path in archives else None
            http_path = path.removesuffix(".json") + ".http.jsonl"
            http = ([json.loads(line) for line in (root / http_path).read_text().splitlines()]
                    if http_path in archives else None)
            reviewed = []
            if raw and raw.get("observation") and arm == "candidate" and cid == "L3-02":
                reviewed.append({"stage": "fixture_review", "code": None, "category": "contradiction",
                                 "origin": "documented_fixture_context",
                                 "reference": REVIEW + "#superseded-l3-prospective-cohort-not-executed-not-authorized"})
            if (run == 46761785316 and arm == "candidate" and cid in {"L3-06", "L3-07"}
                    and raw and (raw.get("observation") or {}).get("transform_rejected") is True):
                reviewed.append({"stage": "transform_guard", "code": "CurrentStateExpansion",
                                 "category": "transform", "origin": "documented_reproduction",
                                 "reference": REVIEW + "#2026-12-02-completed-live-cohort-and-bounded-source-transform-correction"})
            entry = project(raw, row, http, reviewed)
            entry.update({"slot": cid, "arm": arm, "artifact": path if raw is not None else None,
                          "artifact_sha256": archives.get(path)})
            entries.append(entry)
        counts = Counter(e["outcome"] for e in entries)
        observed_freq = Counter(c for e in entries if e["outcome"] != "displayed"
                                for c in {f["category"] for f in e["factors"]
                                          if f["origin"] == "observed"})
        frequencies = Counter(c for e in entries if e["outcome"] != "displayed"
                              for c in {f["category"] for f in e["factors"]})
        cohorts.append({"run_id": run, "summary_artifact": summary_path,
                        "historical_status": summary["status"],
                        "planned_slots": len(slots), "outcomes": dict(counts),
                        "non_displayed_factor_frequency": dict(sorted(frequencies.items())),
                        "observed_only_non_displayed_frequency": dict(sorted(observed_freq.items())),
                        "physical_usage": {k: v for k, v in summary.items()
                                           if k in {"observed_usage", "original_usage", "continuation_usage",
                                                    "combined_attempts_observed", "combined_known_total_tokens_lower_bound",
                                                    "combined_usage_complete", "historical_unknown_usage_attempts",
                                                    "new_usage", "combined_attempts", "known_tokens_lower_bound"}},
                        "entries": entries})
    return {"schema": "reason-abstention-diagnostics-v1",
            "scope": "public reference development observations; cohorts overlap; never sum",
            "review_document_sha256": digest(root / REVIEW),
            "cohorts": cohorts}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compact", action="store_true", help="omit individual target entries")
    args = parser.parse_args()
    result = report()
    if args.compact:
        for cohort in result["cohorts"]:
            del cohort["entries"]
    print(json.dumps(result, indent=2, ensure_ascii=False, sort_keys=True))


if __name__ == "__main__":
    main()
