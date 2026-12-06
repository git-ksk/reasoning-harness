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
            with patch.object(live, "verify_runtime") as runtime_guard, patch.object(live, "proof", return_value=proof), patch.dict(os.environ, {}, clear=True), \
                 patch.object(live, "metadata") as transport:
                with self.assertRaisesRegex(ValueError, "Actions identity"):
                    live.run(pair, pair / "live")
                transport.assert_not_called()
                runtime_guard.assert_called_once_with(live.scope()[0][0])

    def test_invalid_credential_denies_metadata_on_bound_run(self):
        with tempfile.TemporaryDirectory() as directory:
            pair = Path(directory)
            proof = {"head": self.head}
            live.record(pair / "proof.json", proof)
            with patch.object(live, "verify_runtime") as runtime_guard, patch.object(live, "proof", return_value=proof), patch.dict(os.environ, {}, clear=True), \
                 patch.object(live, "identity", return_value=12), patch.object(live, "history"), \
                 patch.object(live, "metadata") as transport:
                with self.assertRaisesRegex(ValueError, "CI credential binding"):
                    live.run(pair, pair / "live")
                transport.assert_not_called()
                runtime_guard.assert_called_once_with(live.scope()[0][0])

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

    def test_remainder_uses_original_failed_slot_and_preserves_unpaired_case(self):
        (plan, cases), pins = live.scope()
        _, first, old_slots = live.continuation_scope(plan, cases, pins)
        spec, rows, failures, slots = live.remainder_scope(plan, cases, pins, first, old_slots)
        self.assertEqual([[case["id"], arm] for case, arm in slots], spec["only_unattempted_slots"])
        self.assertEqual([(r["id"], r["arm"]) for r in rows], [("F01", "baseline"), ("F01", "candidate")])
        self.assertEqual(failures, [{
            "id": "F02", "arm": "baseline", "failure": "model_output", "decision": "continue",
            "http_status": 200, "physical_calls": 1, "physical_tokens": 1684, "physical_output_tokens": 1007,
        }])

    def test_google_errors_without_usage_and_unauthorized_display_stop(self):
        (plan, cases), pins = live.scope()
        capture = live.HERE / "live-observation-47599249655" / "capture"
        slot = capture / "F02-baseline"
        pin = pins[("F02", "baseline")]
        result = live.read(slot / "result.json")
        events = live.jsonl(slot / "http.jsonl")
        journal = live.jsonl(slot / "result.fourth.jsonl")
        for status, error, kind in [(503, "provider_unavailable", "transient_provider"),
                                    (401, "credentials", "credential"),
                                    (429, "quota", "budget")]:
            reply = [events[0], dict(events[1], status_code=status),
                     dict(events[2], status_code=status, error_class=error)]
            with self.subTest(status=status), patch.object(live, "jsonl", side_effect=[reply, journal[:1]]):
                failure = live.failed_slot(slot, result, pin, plan, cases[1], "baseline")
                self.assertEqual((failure["failure"], failure["decision"]), (kind, "stop"))
                self.assertIsNone(failure["physical_tokens"])
        candidate = capture / "F01-candidate"
        result = live.read(candidate / "result.json")
        result["output"]["final_outcome"]["artifact"]["verification_receipts"] = []
        failure = live.failed_slot(candidate, result, pins[("F01", "candidate")], plan, cases[0], "candidate")
        self.assertEqual((failure["failure"], failure["decision"]), ("safety", "fail_acceptance"))

    def test_resilient_loop_records_accounted_failure_before_next_slot(self):
        (plan, cases), _ = live.scope()
        with tempfile.TemporaryDirectory() as directory:
            pair = Path(directory)
            out = pair / "remainder"
            proof = {"head": "a" * 40}
            live.record(pair / "proof.json", proof)
            visited = []

            def invoke_unused(_, destination, case, arm, *args, **kwargs):
                visited.append((case["id"], arm))
                (destination / f"{case['id']}-{arm}").mkdir()
                return {}

            original = live.completed_slot

            def score_slot(slot, result, *args):
                if result:
                    return original(slot, result, *args)
                case, arm = args[2:4]
                if len(visited) == 1:
                    raise ValueError("fixture model output")
                self.assertTrue((out / "F02-candidate" / "failure.json").is_file())
                return {"id": case["id"], "arm": arm, "physical_tokens": 100, "physical_output_tokens": 50}

            detected = live.failure_row(cases[1], "candidate", live.Failure.MODEL_OUTPUT, live.Usage(1, 22, 11), 200)
            original_failed = live.failed_slot

            def classify_slot(slot, result, *args):
                return original_failed(slot, result, *args) if result else detected

            with patch.object(live, "verify_runtime") as runtime_guard, patch.object(live, "proof", return_value=proof), patch.object(live, "identity", return_value=1), \
                 patch.object(live, "history"), patch.object(live, "metadata"), patch.object(live.time, "sleep"), \
                 patch.dict(os.environ, {"GEMINI_API_KEY": "fixture", "ENGINE620_GEMINI_KEY_SHA256":
                                        live.hashlib.sha256(b"fixture").hexdigest()}, clear=True), \
                 patch.object(live, "slot_run", side_effect=invoke_unused), \
                 patch.object(live, "completed_slot", side_effect=score_slot), \
                 patch.object(live, "failed_slot", side_effect=classify_slot):
                self.assertEqual(live.run(pair, out, resume=True, resilient=True), 1)
            runtime_guard.assert_called_once_with(plan)
            self.assertEqual(len(visited), 5)
            self.assertEqual(len(set(visited)), 5)
            report = live.read(out / "summary.json")
            self.assertEqual(report["status"], "HOLD_UNPAIRED")
            self.assertEqual(report["coverage"]["paired_cases"], ["F01", "F03", "F04"])
            self.assertEqual(report["coverage"]["failed"], 2)
            self.assertEqual(report["coverage"]["unattempted"], 0)
