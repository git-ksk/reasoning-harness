"""Provider-free checks; no credential or external request."""
import datetime as dt
import hashlib
import importlib.util
from pathlib import Path
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("engine076_operation", Path(__file__).with_name("run.py"))
run = importlib.util.module_from_spec(spec)
spec.loader.exec_module(run)


class AdmissionTests(unittest.TestCase):
    def setUp(self):
        self.now = dt.datetime(2026, 12, 4, 12, tzinfo=dt.timezone.utc)
        self.head = "a" * 40
        self.proof = {"head": self.head}
        self.env = {"GITHUB_ACTIONS": "true", "GITHUB_EVENT_NAME": "workflow_dispatch",
                    "GITHUB_REF": "refs/heads/" + run.BRANCH, "GITHUB_REF_NAME": run.BRANCH,
                    "GITHUB_REPOSITORY": run.REPO, "GITHUB_RUN_ATTEMPT": "1", "ENGINE076_TARGET": run.TARGET,
                    "GITHUB_WORKFLOW_REF": run.REPO + "/" + run.WORKFLOW + "@refs/heads/" + run.BRANCH,
                    "GITHUB_SHA": self.head, "GITHUB_RUN_ID": "123"}
        self.fp = hashlib.sha256(b"fixture-not-real").hexdigest()
        self.att = {"approval": "engine076-operation-32-plus-1", "head": self.head,
                    "plan_sha256": run.digest(run.HERE / "plan.json"), "model": run.MODEL,
                    "credential_binding": "unchanged_ci_fingerprint_47157903109",
                    "prior_run_id": 47157903109, "credential_metadata_unchanged": True,
                    "checked_utc": self.now.isoformat(),
                    "expires_utc": (self.now + dt.timedelta(minutes=55)).isoformat(),
                    "billing_enabled": False, "billing_account_linked": False, "pages_complete": True,
                    "monitoring_window_hours": 25, "free_requests_per_day": 500,
                    "free_requests_per_minute": 15, "free_input_tokens_per_minute": 250000,
                    "observed_all_api_requests": 11}

    def test_pins_and_client_guard(self):
        plan, cases = run.plan()
        self.assertEqual(len(cases), 4)
        self.assertEqual(plan["max_generation_attempts"], 32)
        source = run.adapted_client()
        self.assertIn(b"ENGINE076_OPERATION_ADMITTED", source)
        self.assertIn(run.BRANCH.encode(), source)
        self.assertNotIn(b'"eval-engine074-reference-v2"', source)

    def test_identity_and_billing(self):
        run.admission(self.env, self.att, self.proof, self.now)
        for k, v in [("billing_enabled", True), ("billing_account_linked", True),
                     ("pages_complete", False), ("monitoring_window_hours", 24),
                     ("observed_all_api_requests", 368), ("credential_binding", ""),
                     ("prior_run_id", 0), ("credential_metadata_unchanged", False),
                     ("plan_sha256", "0" * 64), ("head", "b" * 40), ("approval", "")]:
            with self.subTest(k=k), self.assertRaises(run.Hold):
                run.admission(self.env, dict(self.att, **{k: v}), self.proof, self.now)
        for k, v in [("GITHUB_RUN_ATTEMPT", "2"), ("GITHUB_EVENT_NAME", "push"),
                     ("GITHUB_REF_NAME", "main"), ("ENGINE076_TARGET", "gemini")]:
            with self.subTest(k=k), self.assertRaises(run.Hold):
                run.admission(dict(self.env, **{k: v}), self.att, self.proof, self.now)
        with self.assertRaises(run.Hold):
            run.admission(self.env, self.att, self.proof, self.now + dt.timedelta(hours=1))

    def test_key_binding(self):
        self.assertTrue(run.key_bound("fixture-not-real", self.fp))
        self.assertFalse(run.key_bound("wrong", self.fp))
        self.assertFalse(run.key_bound("fixture-not-real", "0" * 64))
        self.assertFalse(run.key_bound("", self.fp))

    def test_history(self):
        row = {"id": 123, "run_attempt": 1, "head_sha": self.head, "head_branch": run.BRANCH,
               "event": "workflow_dispatch", "path": run.WORKFLOW}
        run.history(self.env, {"total_count": 1, "workflow_runs": [row]})
        for data in [{"total_count": 2, "workflow_runs": [row]},
                     {"total_count": 2, "workflow_runs": [row, row]},
                     {"total_count": 1, "workflow_runs": [dict(row, run_attempt=2)]}]:
            with self.assertRaises(run.Hold):
                run.history(self.env, data)

    def test_no_admission_stops_before_network(self):
        # Admission rejects unauthenticated invocation before provider transport.
        with patch.object(run.urllib.request, "build_opener") as opener:
            with self.assertRaises(run.Hold):
                run.admission({}, self.att, self.proof, self.now)
            opener.assert_not_called()


if __name__ == "__main__":
    unittest.main()
