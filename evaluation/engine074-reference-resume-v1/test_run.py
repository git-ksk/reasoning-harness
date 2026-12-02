"""No-network tests of the evaluation runner's admission/score boundaries."""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("reference_run", Path(__file__).with_name("run.py"))
runner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runner)


class RunnerChecks(unittest.TestCase):
    def test_non_ci_denies_before_network(self):
        with patch.dict(runner.os.environ, {}, clear=True), \
             patch.object(runner.subprocess, "check_output", side_effect=AssertionError("network")):
            with self.assertRaisesRegex(runner.Hold, "not_one_shot_ci"):
                runner.admission({}, {}, Path("."))

    def test_quota_reserve_denies_before_network(self):
        env = {"GITHUB_ACTIONS": "true", "GITHUB_EVENT_NAME": "push",
               "GITHUB_REF_NAME": runner.TAG, "GITHUB_REF_TYPE": "tag",
               "GITHUB_RUN_ATTEMPT": "1", "GITHUB_SHA": "head"}
        plan = {"max_new_generation_calls": 49, "billing_attestation": {
            "billing_enabled": False, "pages_complete": True,
            "checked_utc": "2000-01-01T00:00:00Z", "expires_utc": "2099-01-01T00:00:00Z",
            "free_requests_per_day": 500, "free_requests_per_minute": 15,
            "free_input_tokens_per_minute": 250000, "observed_all_api_requests": 400}}
        with patch.dict(runner.os.environ, env, clear=True), \
             patch.object(runner.subprocess, "check_output", side_effect=AssertionError("network")):
            with self.assertRaisesRegex(runner.Hold, "free_quota_insufficient"):
                runner.admission(plan, {"head": "head"}, Path("."))

    def test_exact_attempt_telemetry_and_retry_rejection(self):
        stage = {"response": {"provider_attempts": 1, "model": runner.MODEL,
                 "finish_reason": "completed", "usage": {
                     "input_tokens": 100, "output_tokens": 30, "total_tokens": 130}}}
        events = [dict(event=e, call_id="a", attempt=1, model=runner.MODEL,
                       **({"status_code": 200} if e != "attempt_start" else {}))
                  for e in ("attempt_start", "http_headers", "http_response")]
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "http.jsonl"
            path.write_text("\n".join(map(json.dumps, events)) + "\n")
            runner.verify_http(path, [stage])
            events[-1]["attempt"] = 2
            path.write_text("\n".join(map(json.dumps, events)) + "\n")
            with self.assertRaisesRegex(runner.Hold, "attempt_or_http_status"):
                runner.verify_http(path, [stage])
            events[-1]["attempt"] = 1
            events[-1]["status_code"] = 429
            path.write_text("\n".join(map(json.dumps, events)) + "\n")
            with self.assertRaisesRegex(runner.Hold, "attempt_or_http_status"):
                runner.verify_http(path, [stage])

    def test_unresolved_leak_is_not_correct_negative(self):
        c = {"id": "L3-02", "expected": "withheld", "language": "en"}
        result = {"id": "L3-02", "failure": None, "observation": {
            "assessment": {"disposition": "ambiguous"}, "claims": [],
            "finalization": {"status": "unresolved", "text": "unsupported",
                             "source_attribution": {"citations": []}}}}
        with self.assertRaisesRegex(runner.Hold, "unresolved_output_leak"):
            runner.score(c, result)
        result["observation"]["finalization"].pop("text")
        self.assertTrue(runner.score(c, result)["structural_pass"])

    def test_partial_contract_failure_consumption_is_not_zero(self):
        with tempfile.TemporaryDirectory() as root:
            root = Path(root)
            original = Path(__file__).parent.parent / "engine074-reference-v2/prior-v1"
            for suffix in ("http.jsonl", "stages.jsonl"):
                name = "L3-01-baseline." + suffix
                (root / name).write_bytes((original / name).read_bytes())
            usage = runner.observed_usage(root)
            self.assertEqual(usage["http_attempts_observed"], 1)
            self.assertEqual(usage["known_total_tokens_lower_bound"], 932)
            self.assertTrue(usage["usage_complete"])
            (root / "L3-01-baseline.stages.jsonl").unlink()
            usage = runner.observed_usage(root)
            self.assertEqual(usage["http_attempts_observed"], 1)
            self.assertFalse(usage["usage_complete"])

    def test_prior_integrity_and_exact_resume_eligibility(self):
        cases = json.loads((runner.ROOT / "cases.json").read_text())
        pre = json.loads((runner.PRIOR / "offline/offline.json").read_text())
        original, prefix = runner.validate_prior(cases, pre)
        self.assertEqual(original["completed"], 3)
        self.assertEqual(prefix["stage"], "binding")
        self.assertEqual(prefix["response"]["usage"]["total_tokens"], 729)
        pre["rows"][0]["initial_hashes"][0] = "tampered"
        with self.assertRaisesRegex(runner.Hold, "prior_initial_request_or_offline_verdict_drift"):
            runner.validate_prior(cases, pre)


if __name__ == "__main__":
    unittest.main()
