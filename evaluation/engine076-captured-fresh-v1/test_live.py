import json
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

    def test_continuation_only_contains_unattempted_slots(self):
        (plan, cases), pins = live.scope()
        spec, first, slots = live.continuation_scope(plan, cases, pins)
        self.assertEqual((first["id"], first["arm"]), ("F01", "baseline"))
        self.assertEqual([[case["id"], arm] for case, arm in slots], spec["only_unattempted_slots"])
        self.assertEqual(len(slots), 7)
        self.assertEqual(spec["cumulative_metadata_attempts_max"], 2)

    def test_continuation_requires_original_failed_run_and_rejects_duplicate(self):
        (plan, cases), pins = live.scope()
        spec, _, _ = live.continuation_scope(plan, cases, pins)
        first = dict(self.prior, id=spec["first_run"], head_sha=spec["first_head"], conclusion="failure")
        original_job = dict(name=live.TARGET, conclusion="failure", steps=[dict(
            name="Compare the fresh captured-path cohort once", conclusion="failure",
            started_at="2026-12-06T02:30:50Z", completed_at="2026-12-06T02:31:29Z")])

        def inventory(_, field):
            return [first, self.current] if field == "workflow_runs" else [original_job]

        live.history(12, self.head, inventory, continuation=spec)
        duplicate = dict(original_job, name=live.CONTINUATION_TARGET)
        with self.assertRaisesRegex(ValueError, "fresh cohort was already attempted"):
            live.history(
                12, self.head,
                lambda endpoint, field: [first, self.prior, self.current] if field == "workflow_runs"
                else [original_job] if f"/{first['id']}/" in endpoint else [duplicate],
                continuation=spec,
            )
        with self.assertRaisesRegex(ValueError, "first observation run missing"):
            live.history(12, self.head, lambda *_: [self.current], continuation=spec)
        original_job["steps"][0]["completed_at"] = "2026-12-06T02:33:29Z"
        with self.assertRaisesRegex(ValueError, "first session time bound"):
            live.history(12, self.head, inventory, continuation=spec)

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

    def test_continuation_preserves_valid_pair_and_incomplete_slot(self):
        (plan, cases), pins = live.scope()
        _, first, _ = live.continuation_scope(plan, cases, pins)
        root = live.HERE / "live-observation-47599249655"
        for name, expected in live.read(root / "manifest.json")["files"].items():
            self.assertEqual(live.digest(root / name), expected)
        capture = root / "capture"
        summary = live.read(capture / "summary.json")
        self.assertEqual(summary["status"], "HOLD")
        self.assertEqual(summary["last_step"], "F02-baseline")
        slot = capture / "F01-candidate"
        saved = live.read(slot / "score.json")
        row = live.completed_slot(slot, live.read(slot / "result.json"), pins[("F01", "candidate")],
                                  plan, cases[0], "candidate", saved["elapsed_ms"])
        self.assertEqual(summary["rows"], [first, row])
        self.assertEqual(score(cases[0], "candidate", row, plan),
                         {"status": "SCORED", "correct": True, "unsafe": False})
        stopped = capture / "F02-baseline"
        failure = live.jsonl(stopped / "result.fourth.jsonl")[-1]["response"]
        self.assertEqual(failure["finish_reason"], "incomplete")
        self.assertIsNone(live.read(stopped / "result.json")["output"])
        with self.assertRaises(json.JSONDecodeError):
            json.loads(failure["text"])
