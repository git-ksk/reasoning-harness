import copy
import unittest
from unittest.mock import patch

import archived_quality_delta as delta


class QualityDeltaTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.cohorts = delta.archive.report()["cohorts"]
        cls.cases = delta.archive.load(delta.archive.ROOT / delta.checkpoint.CASES)

    def test_pinned_archives_match_recorded_structural_results(self):
        result = delta.report()
        initial = result["original_incomplete"]
        self.assertFalse(initial["complete_paired_cohort"])
        self.assertIsNone(initial["structural_pass_delta"])
        self.assertEqual(initial["paired_changes"], {"improved": 1, "incomplete": 7})
        self.assertEqual(result["completed_prior"]["structural_pass_delta"], 4)
        final = result["integrated_development"]
        self.assertTrue(final["complete_paired_cohort"])
        self.assertEqual(final["paired_changes"], {"improved": 6, "unchanged": 2})
        self.assertEqual(final["arms"]["baseline"]["structural_passes"], 2)
        self.assertEqual(final["arms"]["candidate"]["structural_passes"], 8)
        self.assertEqual(final["arms"]["baseline"]["negative_displayed"], 1)
        self.assertEqual(final["arms"]["candidate"]["negative_displayed"], 0)
        self.assertEqual(final["arms"]["candidate"]["semantic_review_required_rows"], 2)
        self.assertIsNone(final["arms"]["candidate"]["formal_f1"])
        self.assertEqual(result["replaced_candidate_slots"], ["L3-06", "L3-07"])
        self.assertEqual(result["logical_usage"], {
            "baseline": {"logical_calls": 16, "known_logical_tokens": 14100},
            "candidate": {"logical_calls": 20, "known_logical_tokens": 16268}})
        self.assertEqual(result["physical_usage"]["combined_attempts"], 37)
        self.assertEqual(result["physical_usage"]["known_tokens_lower_bound"], 30368)
        self.assertEqual(result["physical_usage"]["historical_unknown_usage_attempts"], 1)
        self.assertIsNone(result["latency_comparison"])
        self.assertFalse(result["release_authorized"])
        self.assertEqual(result["new_model_calls"], 0)

    def test_reject_missing_duplicate_or_unknown_slots(self):
        entries = self.cohorts[1]["entries"]
        for rows in (entries[:-1], entries + [entries[0]],
                     [{**entries[0], "slot": "unknown"}, *entries[1:]]):
            with self.subTest(length=len(rows)), self.assertRaises(ValueError):
                delta.compare_entries(rows, self.cases)

    def test_reject_changed_gold_case_identity_or_metric(self):
        for field, value in (("expected", "invalid"), ("id", "different"),
                             ("structural_pass", None), ("citation_integrity", 1),
                             ("displayed", True)):
            rows = copy.deepcopy(self.cohorts[1]["entries"])
            rows[0]["historical_evaluation"][field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                delta.compare_entries(rows, self.cases)

    def test_missing_or_operational_observation_never_full_score(self):
        rows = copy.deepcopy(self.cohorts[1]["entries"])
        rows[0]["outcome"] = "operationally_incomplete"
        result = delta.compare_entries(rows, self.cases)
        self.assertFalse(result["complete_paired_cohort"])
        self.assertIsNone(result["structural_pass_delta"])
        self.assertIsNone(result["arms"]["baseline"]["structural_passes"])

    def test_policy_pin_rejects_tamper_before_archive_read(self):
        with patch.object(delta.archive, "digest", return_value="0" * 64):
            with self.assertRaisesRegex(ValueError, "resume policy pin"):
                delta.report()

    def test_successor_scope_must_match_verified_replay(self):
        result = delta.checkpoint.replay()
        result["controls"] = []
        with patch.object(delta.checkpoint, "replay", return_value=result):
            with self.assertRaisesRegex(ValueError, "successor scope"):
                delta.report()

    def test_cohort_identity_and_limits_reject_mismatch(self):
        original = delta.archive.load

        def changed(path):
            result = original(path)
            if str(path).endswith(delta.RESUME_POLICY):
                result["model"] = "different-model"
            return result

        with patch.object(delta.archive, "load", side_effect=changed):
            with self.assertRaisesRegex(ValueError, "cohort/model identity"):
                delta.report()


class ScoredDeltaTests(unittest.TestCase):
    def test_frozen_scores_isolate_provider_track_and_denominator(self):
        result = delta.scored_report()
        groups = result["groups"]
        self.assertEqual(len(groups), 6)
        for provider in ("google", "mistral"):
            helper = groups[provider + "/helper_opt_in"]
            self.assertEqual(helper["status"], "complete_development")
            self.assertEqual(helper["baseline_full_metrics"]["f1"], 0.2222222222222222)
            self.assertEqual(helper["candidate_full_metrics"]["f1"], 0.4)
            self.assertAlmostEqual(helper["full_metric_delta"]["f1"], 0.1777777777777778)
            self.assertEqual(len(helper["reviewed_case_subset"]), 8)
            self.assertIsNone(groups[provider + "/e2e_normal"]["full_metric_delta"])
        google = groups["google/e2e_normal"]
        self.assertEqual(google["matched_partial_description"]["excluded_case"], "rw-20")
        self.assertEqual(google["baseline_complete"], 23)
        self.assertEqual(google["candidate_complete"], 23)
        mistral = groups["mistral/e2e_normal"]
        self.assertIsNone(mistral["matched_partial_description"])
        self.assertEqual((mistral["baseline_complete"], mistral["candidate_complete"]), (15, 13))
        for track in ("e2e_normal", "helper_opt_in"):
            held = groups["groq/" + track]
            self.assertEqual(held["status"], "not_run")
            self.assertIsNone(held["full_metric_delta"])
        self.assertFalse(result["release_authorized"])
        self.assertEqual(result["new_model_calls"], 0)

    def test_reject_tampered_score_archive(self):
        original = delta.archive.digest

        def digest(path):
            return "0" * 64 if str(path).endswith("first-score/report.json") else original(path)

        with patch.object(delta.archive, "digest", side_effect=digest):
            with self.assertRaisesRegex(ValueError, "scored archive pin"):
                delta.scored_report()

    def test_reject_mismatched_scoring_identity(self):
        original = delta.archive.load

        def load(path):
            value = original(path)
            if str(path).endswith("first-score/score-origin.json"):
                value["development_scoring_driver_sha256"] = "0" * 64
            return value

        with patch.object(delta.archive, "load", side_effect=load):
            with self.assertRaisesRegex(ValueError, "scoring identity mismatch"):
                delta.scored_report()

    def test_reject_incomplete_cohort_with_claimed_full_score(self):
        original = delta.archive.load

        def load(path):
            value = original(path)
            if str(path).endswith("first-score/report.json"):
                value["provider_tracks"]["mistral/e2e_normal"]["actual_answer_f1"] = 1.0
            return value

        with patch.object(delta.archive, "load", side_effect=load):
            with self.assertRaisesRegex(ValueError, "incomplete full score"):
                delta.scored_report()


if __name__ == "__main__":
    unittest.main()
