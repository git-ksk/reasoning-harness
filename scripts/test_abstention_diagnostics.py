import copy
import json
from pathlib import Path
import tempfile
import unittest

import abstention_diagnostics as d


def record(status="unresolved", reasons=(), **obs):
    return {"id": "x", "failure": None, "observation": {
        "assessment": {"target_id": "x", "reasons": list(reasons)},
        "finalization": {"status": status}, **obs}, "stages": []}


def cats(entry):
    return {f["category"] for f in entry["factors"]}


class Diagnostics(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.report = d.report()

    def entry(self, run, slot, arm="candidate"):
        cohort = next(c for c in self.report["cohorts"] if c["run_id"] == run)
        return next(e for e in cohort["entries"] if e["slot"] == slot and e["arm"] == arm)

    def test_saved_transform_rejection_and_successor(self):
        for slot in ("L3-06", "L3-07"):
            before = self.entry(46761785316, slot)
            after = self.entry(46768998395, slot)
            self.assertEqual(before["outcome"], "withheld")
            self.assertEqual(before["assessment"], "development_expected_answer_missing")
            self.assertIn("transform", cats(before))
            self.assertTrue(any(f["code"] == "CurrentStateExpansion" and
                                f["origin"] == "documented_reproduction" for f in before["factors"]))
            self.assertEqual([s["stage"] for s in before["stages"]], ["binding", "qualification", "translation"])
            self.assertEqual(after["outcome"], "displayed")
            self.assertNotIn("transform", cats(after))
            self.assertEqual([s["replayed"] for s in after["stages"][:3]], [True]*3)

    def test_contradiction_is_documented_not_fabricated_reason(self):
        e = self.entry(46701549933, "L3-02")
        self.assertEqual(e["assessment"], "expected_withholding")
        self.assertIn("contradiction", cats(e))
        self.assertIn("semantic_disagreement", cats(e))
        self.assertTrue(all(f["origin"] != "observed" for f in e["factors"]
                            if f["category"] == "contradiction"))

    def test_http_failure_and_unknown_usage(self):
        e = self.entry(46701549933, "L3-02", "baseline")
        self.assertEqual(e["outcome"], "operationally_incomplete")
        self.assertEqual(cats(e), {"provider"})
        self.assertEqual(e["assessment"], "not_established")
        self.assertIsNone(e["stages"][-1]["usage"])
        self.assertTrue(any(h.get("status_code") == 503 for h in e["http"]))
        self.assertFalse(self.report["cohorts"][0]["physical_usage"]["observed_usage"]["usage_complete"])
        self.assertEqual(self.report["cohorts"][2]["physical_usage"]["known_tokens_lower_bound"], 30368)

    def test_cohorts_and_positive_negative_controls(self):
        self.assertEqual([c["planned_slots"] for c in self.report["cohorts"]], [16, 16, 2])
        self.assertEqual(self.report["cohorts"][0]["outcomes"],
                         {"displayed": 1, "withheld": 2, "operationally_incomplete": 1, "unobserved": 12})
        self.assertEqual(self.entry(46761785316, "L3-01")["outcome"], "displayed")
        self.assertEqual(self.entry(46761785316, "L3-04")["assessment"], "expected_withholding")
        self.assertEqual(self.entry(46761785316, "L3-02", "baseline")["historical_evaluation"]["structural_pass"], False)

    def test_multiple_factors_and_partial_coverage(self):
        raw = record("qualified_partial_answer", ["local_qualification_rejects_relation", "future_code"],
                     acquisition_coverage={"targets": [
                         {"target": {"id": "x"}, "disposition": "not_acquired"},
                         {"target": {"id": "other"}, "disposition": "verified"}]})
        raw["observation"]["finalization"]["factual_claim_coverage"] = 0.5
        e = d.project(raw)
        self.assertEqual(e["outcome"], "displayed")
        self.assertEqual(cats(e), {"relation", "acquisition_missing"})
        self.assertEqual(e["coverage"]["factual_claim_coverage"], 0.5)
        self.assertIn({"stage": "relevance", "code": "future_code"}, e["signals"])
        self.assertEqual(e["assessment"], "not_established")

    def test_no_expectation_no_overrefusal_claim(self):
        e = d.project(record(reasons=["model_ambiguous"]))
        self.assertEqual(e["assessment"], "not_established")
        self.assertEqual(cats(e), {"unknown"})

    def test_missing_not_zero(self):
        e = d.project(None)
        self.assertEqual(e["outcome"], "unobserved")
        self.assertIsNone(e["recorded_logical_total_tokens"])
        self.assertIsNone(e["acquisition_coverage"])
        self.assertEqual(cats(e), {"unknown"})

    def test_budget_cancel_and_safety(self):
        for code, cat in [("prospective_budget", "budget"), ("cancelled", "cancelled")]:
            raw = record(reasons=["positive_candidate_safety_abstained"])
            raw["failure"] = code
            e = d.project(raw, {"expected": "supported"})
            self.assertEqual(e["assessment"], "not_established")
            self.assertEqual(cats(e), {cat, "safety"})
        e = d.project(record(), extra_signals=[{"stage": "semantic_decidability",
                                                 "code": "conflicting_qualified_evidence"}])
        self.assertEqual(cats(e), {"contradiction"})

    def test_other_target_not_attributed(self):
        self.assertEqual(d.acquisition_signals({"targets": [
            {"target": {"id": "other"}, "disposition": "not_acquired"}]}, "x"), [])

    def test_pure_projection(self):
        raw = record("grounded_answer", ["model_relevant"])
        original = copy.deepcopy(raw)
        self.assertEqual(d.project(raw), d.project(raw))
        self.assertEqual(raw, original)
        self.assertEqual(d.report(), self.report)

    def test_archive_corruption_rejected(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "record").write_text("changed")
            (root / "manifest").write_text(json.dumps({"run_id": 1, "files": {"record": "0"*64}}))
            with self.assertRaises(ValueError):
                d.verified_archive(root, "manifest", ".", 1)


if __name__ == "__main__":
    unittest.main()
