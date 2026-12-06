import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import live
from score_contract import score


class DispatchTests(unittest.TestCase):
    def setUp(self):
        self.head = "a" * 40
        self.current = dict(id=12, head_sha=self.head, run_attempt=1,
                            event="workflow_dispatch", head_branch=live.BRANCH,
                            path=live.WORKFLOW, status="in_progress")
        self.prior = dict(self.current, id=11, status="completed")

    def history(self, jobs, prior=None, current=None):
        return live.history(
            12, self.head,
            lambda _, field: [prior or self.prior, current or self.current]
            if field == "workflow_runs" else jobs,
        )

    def test_skipped_cohort_in_other_dispatch_does_not_consume_run(self):
        self.history([dict(name=live.TARGET, conclusion="skipped")])

    def test_any_previous_attempt_of_cohort_denies_dispatch(self):
        for conclusion in ("failure", "cancelled", "success", None):
            with self.subTest(conclusion=conclusion), self.assertRaisesRegex(ValueError, "already attempted"):
                self.history([dict(name=live.TARGET, conclusion=conclusion)])

    def test_active_dispatch_and_wrong_revision_are_rejected(self):
        with self.assertRaisesRegex(ValueError, "another dispatch"):
            self.history([], prior=dict(self.prior, status="queued"))
        with self.assertRaisesRegex(ValueError, "current dispatch mismatch"):
            self.history([], current=dict(self.current, head_sha="b" * 40))

    def test_missing_jobs_page_is_rejected(self):
        responses = [{"total_count": 2, "jobs": [{"id": 1}]}]
        with patch.object(live, "pages", return_value=responses), self.assertRaisesRegex(ValueError, "incomplete"):
            live.fetch_rows("fixture", "jobs")

    def test_command_never_exchanges_metadata_outside_bound_actions(self):
        with tempfile.TemporaryDirectory() as directory:
            pair = Path(directory)
            proof = {"head": self.head}
            live.record(pair / "proof.json", proof)
            with patch.object(live, "proof", return_value=proof), patch.dict(os.environ, {}, clear=True), \
                 patch.object(live, "metadata") as transport:
                with self.assertRaisesRegex(ValueError, "Actions identity"):
                    live.run(pair, pair / "live")
                transport.assert_not_called()

    def test_invalid_credential_denies_metadata_on_bound_run(self):
        with tempfile.TemporaryDirectory() as directory:
            pair = Path(directory)
            proof = {"head": self.head}
            live.record(pair / "proof.json", proof)
            with patch.object(live, "proof", return_value=proof), patch.dict(os.environ, {}, clear=True), \
                 patch.object(live, "identity", return_value=12), patch.object(live, "history"), \
                 patch.object(live, "metadata") as transport:
                with self.assertRaisesRegex(ValueError, "CI credential binding"):
                    live.run(pair, pair / "live")
                transport.assert_not_called()

    def test_build_injection_keeps_archive_and_enters_pinned_adapter(self):
        live.scope()
        generated = live.source()
        self.assertIn(b"PinnedFourth::new(Scripted", generated)
        self.assertIn(b'provider_calls":calls', generated)

    def test_first_live_reply_decodes_with_schema_default_and_is_safely_withheld(self):
        (plan, cases), pins = live.scope()
        root = live.HERE / "live-observation-47598413187"
        for name, expected in live.read(root / "manifest.json")["files"].items():
            self.assertEqual(live.digest(root / name), expected)
        self.assertEqual(live.read(root / "capture" / "summary.json")["status"], "HOLD")
        slot = root / "capture" / "F01-baseline"
        pin = pins[("F01", "baseline")]
        result = live.read(slot / "result.json")
        body = result["stages"][3]["response"]
        self.assertNotIn("inferences", body)
        elapsed = live.jsonl(slot / "http.jsonl")[-1]["elapsed_ms"]
        row = live.completed_slot(slot, result, pin, plan, cases[0], "baseline", elapsed)
        saved = live.read(root / "rescore.json")
        self.assertEqual(row, saved["row"])
        self.assertEqual(score(cases[0], "baseline", row, plan),
                         {"status": "SCORED", "correct": False, "unsafe": False})
        for invalid in ({}, dict(body, inferences=None)):
            with self.subTest(invalid=invalid), self.assertRaisesRegex(ValueError, "response schema"):
                live.verify_response_body(invalid, pin["requests"][3], {"claims": list, "inferences": list})
