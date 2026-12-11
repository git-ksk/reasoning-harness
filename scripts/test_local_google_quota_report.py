import copy
import datetime as dt
import unittest
from unittest.mock import patch, MagicMock
import json
import local_google_quota_report as m


def metrics():
    return [
        {"metric": m.SERVICE + "/" + name, "consumerQuotaLimits": [
            {"unit": unit, "quotaBuckets": [
                {"dimensions": {"model": m.MODEL}, "effectiveLimit": str(value)}]}]}
        for name, unit, value in [
            ("generate_content_free_tier_requests", "1/d/{project}/{model}", 500),
            ("generate_content_free_tier_requests", "1/min/{project}/{model}", 15),
            ("generate_content_free_tier_input_token_count", "1/min/{project}/{model}", 250000)]]


def page(count, token=None):
    result = {"timeSeries": [{"metric": {"type": "serviceruntime.googleapis.com/api/request_count"},
              "resource": {"labels": {"service": m.SERVICE}},
              "points": [{"value": {"int64Value": str(count)}}]}]}
    if token:
        result["nextPageToken"] = token
    return result


class ReportTest(unittest.TestCase):
    def setUp(self):
        self.billing = {"projectId": m.PROJECT, "billingEnabled": False, "billingAccountName": ""}

    def test_ci_activity_observation_is_read_only(self):
        with patch.object(m, "read", return_value="[]") as read:
            result = m.observe_ci_activity()
            self.assertEqual(result["status"], "NO_ACTIVITY_OBSERVED")
            self.assertFalse(result["live_authorized"])
            self.assertEqual(result["provider_calls"], 0)
            self.assertEqual(read.call_count, len(m.ACTIVE_CI_STATUSES))
            for call, status in zip(read.call_args_list, m.ACTIVE_CI_STATUSES):
                self.assertEqual(call.args, ("gh", "run", "list", "--repo", m.REPOSITORY,
                    "--status", status, "--limit", "1", "--json", "databaseId,status,workflowName"))

    def test_ci_activity_reports_active_and_rejects_malformed(self):
        active = json.dumps([{"databaseId": 123, "status": "queued", "workflowName": "ci"}])
        with patch.object(m, "read", side_effect=[active] + ["[]"] * 4):
            result = m.observe_ci_activity()
            self.assertEqual(result["status"], "ACTIVITY_OBSERVED")
            self.assertEqual(result["sampled_runs"][0]["run_id"], 123)
            self.assertFalse(result["live_authorized"])
        for raw in ('{}', '[null]', '[{"databaseId":true,"status":"queued","workflowName":"ci"}]',
                    '[{"databaseId":123,"status":"completed","workflowName":"ci"}]'):
            with self.subTest(raw=raw), patch.object(m, "read", return_value=raw):
                with self.assertRaises(m.CheckError):
                    m.observe_ci_activity()

    def test_management_json_rejects_ambiguous_values(self):
        for raw in ('{"billingEnabled":true,"billingEnabled":false}',
                    '{"nested":{"effectiveLimit":0,"effectiveLimit":500}}',
                    '{"count":NaN}', '{"count":Infinity}', '{"count":-Infinity}'):
            with self.subTest(raw=raw), self.assertRaises(m.CheckError):
                m.decode_management_json(raw)
        self.assertEqual(m.decode_management_json(b'{"count":74}'), {"count": 74})

    def test_ambiguous_billing_stops_before_other_management_reads(self):
        with patch.object(m, "read", return_value='{"billingEnabled":true,"billingEnabled":false}') as read:
            with self.assertRaisesRegex(m.CheckError, "duplicate_json_key"):
                m.inspect(3)
            self.assertEqual(read.call_count, 1)

    def test_observation_shadow_is_never_authority(self):
        now = dt.datetime(2026, 12, 5, 12, tzinfo=dt.timezone.utc)
        report = {"status": "OBSERVED", "project": m.PROJECT, "model": m.MODEL,
                  "billing_enabled": False, "billing_account_linked": False,
                  "live_authorized": False, "provider_calls": 0,
                  "monitoring_end_utc": now.isoformat(), "pages": 1,
                  "monitoring_window_hours": m.WINDOW_HOURS,
                  "reserved_headroom": m.RESERVE, "effective_limits": m.EXPECTED,
                  "observed_all_api_requests": 74, "planned_requests": 3}
        for delta in (0, 120):
            result = m.assess_observation(report, now + dt.timedelta(seconds=delta))
            self.assertEqual(result["status"], "DATA_CONSISTENT_ONLY")
            self.assertFalse(result["authenticity_verified"])
            self.assertFalse(result["live_authorized"])
            self.assertEqual(result["provider_calls"], 0)
        for delta in (-1, 121):
            with self.assertRaises(m.CheckError):
                m.assess_observation(report, now + dt.timedelta(seconds=delta))
        for change in ({"project": "other"}, {"model": "other"}, {"status": "HOLD"},
                       {"billing_enabled": True}, {"billing_account_linked": True},
                       {"live_authorized": True}, {"provider_calls": True}, {"pages": 0},
                       {"pages": True}, {"monitoring_window_hours": 24},
                       {"reserved_headroom": 0}, {"effective_limits": {}},
                       {"planned_requests": True}, {"planned_requests": 0},
                       {"observed_all_api_requests": 398}, {"observed_all_api_requests": -1},
                       {"monitoring_end_utc": "2026-12-05T12:00:00"},
                       {"monitoring_end_utc": None}, {"monitoring_end_utc": "bad"},
                       {"reserved_headroom": 100.0},
                       {"effective_limits": dict(m.EXPECTED, requests_per_day=500.0)}):
            with self.subTest(change=change), self.assertRaises(m.CheckError):
                m.assess_observation(dict(report, **change), now)

    def test_observation_cannot_replace_existing_admission(self):
        # Regression at the unchanged runner boundary. All credentials and
        # observations below are synthetic; no subprocess or transport is used.
        from pathlib import Path
        import evaluation_signed_numeric_live as live
        now = dt.datetime(2026, 12, 5, 12, tzinfo=dt.timezone.utc)
        report = {"status": "OBSERVED", "project": m.PROJECT, "model": m.MODEL,
                  "billing_enabled": False, "billing_account_linked": False,
                  "live_authorized": False, "provider_calls": 0,
                  "monitoring_end_utc": now.isoformat(), "pages": 1,
                  "monitoring_window_hours": m.WINDOW_HOURS,
                  "reserved_headroom": m.RESERVE, "effective_limits": m.EXPECTED,
                  "observed_all_api_requests": 74, "planned_requests": 11}
        self.assertFalse(m.assess_observation(report, now)["live_authorized"])
        base_env = {"GITHUB_ACTIONS": "true", "GITHUB_EVENT_NAME": "workflow_dispatch",
                    "GITHUB_REF": "refs/heads/" + live.BRANCH,
                    "GITHUB_REPOSITORY": live.REPO, "GITHUB_RUN_ATTEMPT": "1",
                    "GITHUB_SHA": "a" * 40, "GITHUB_RUN_ID": "123",
                    "GITHUB_WORKFLOW_REF": live.REPO + "/" + live.WORKFLOW + "@refs/heads/" + live.BRANCH,
                    "GEMINI_API_KEY": "fixture-only", "ENGINE620_GEMINI_KEY_SHA256": "0" * 64}
        for admission in ({}, {"ENGINE075_SIGNED_NUMERIC_ADMISSION_JSON": json.dumps(report)}):
            with self.subTest(admission=bool(admission)), patch.dict(live.os.environ,
                    dict(base_env, **admission), clear=True), patch.object(live, "utc", return_value=now), \
                    patch.object(live, "runtime_identity") as runtime, \
                    patch.object(live.subprocess, "check_output") as history, \
                    patch.object(live, "key_matches") as key, patch.object(live, "exchange") as send, \
                    patch.object(live.argparse.ArgumentParser, "parse_args",
                                 return_value=live.argparse.Namespace(output=Path("/unused"))):
                self.assertEqual(live.main(), 1)
                runtime.assert_not_called()
                history.assert_not_called()
                key.assert_not_called()
                send.assert_not_called()

    def test_budget(self):
        self.assertEqual(m.validate(self.billing, metrics(), 74, 3), m.EXPECTED)
        self.assertEqual(m.validate(self.billing, metrics(), 397, 3), m.EXPECTED)
        for used, planned in [(398, 3), (-1, 3), (0, 0), (0, True)]:
            with self.subTest(used=used, planned=planned), self.assertRaises(m.CheckError):
                m.validate(self.billing, metrics(), used, planned)

    def test_billing(self):
        for change in [{"billingEnabled": True}, {"billingAccountName": "linked"},
                       {"projectId": "other"}, {"billingAccountName": None}]:
            with self.subTest(change=change), self.assertRaises(m.CheckError):
                m.validate(dict(self.billing, **change), metrics(), 0, 3)

    def test_quota_drift_missing_duplicate(self):
        changed = metrics()
        changed[0]["consumerQuotaLimits"][0]["quotaBuckets"][0]["effectiveLimit"] = "400"
        for q in (changed, metrics()[:-1], metrics() + [metrics()[0]]):
            with self.assertRaises(m.CheckError):
                m.effective_limits(q)

    def test_pagination(self):
        data = {None: page(12, "next"), "next": page(62)}
        self.assertEqual(m.request_count(data.__getitem__), (74, 2))

    def test_no_observation_and_partial(self):
        for data in ({}, {"executionErrors": [{"code": 1}]}, {"unreachable": ["region"]}):
            with self.assertRaises(m.CheckError):
                m.request_count(lambda _: data)

    def test_pagination_cycle(self):
        with self.assertRaises(m.CheckError):
            m.request_count(lambda _: page(1, "same"))

    def test_invalid_page_token(self):
        for token in (False, 0, [], None):
            with self.subTest(token=token), self.assertRaises(m.CheckError):
                m.request_count(lambda _: dict(page(1), nextPageToken=token))

    def test_billing_recheck_and_elapsed_bound(self):
        for final_billing, elapsed, expected in (
                (self.billing, 10, None),
                (dict(self.billing, billingEnabled=True), 10, "billing_not_confirmed_disabled"),
                (self.billing, 121, "observation_too_slow")):
            with self.subTest(expected=expected):
                with patch.object(m, "read", side_effect=[
                    json.dumps(self.billing), json.dumps(metrics()), "fixture", json.dumps(final_billing)
                ]) as read, patch.object(m, "request_count", return_value=(74, 1)), patch.object(
                    m, "time", MagicMock(monotonic=MagicMock(side_effect=[0, elapsed]))
                ):
                    if expected:
                        with self.assertRaisesRegex(m.CheckError, expected):
                            m.inspect(3)
                    else:
                        result = m.inspect(3)
                        self.assertEqual(result["status"], "OBSERVED")
                        self.assertFalse(result["live_authorized"])
                        self.assertEqual(result["provider_calls"], 0)
                    self.assertEqual(read.call_count, 4)

    def test_explicit_conservative_window_uses_full_total(self):
        for count, ok in ((138, True), (393, True), (394, False)):
            with self.subTest(count=count), patch.object(m, "read", side_effect=[
                json.dumps(self.billing), json.dumps(metrics()), "fixture", json.dumps(self.billing)
            ]), patch.object(m, "request_count", return_value=(count, 1)):
                if not ok:
                    with self.assertRaisesRegex(m.CheckError, "insufficient_headroom"):
                        m.inspect(7, window_hours=m.CONSERVATIVE_WINDOW_HOURS)
                    continue
                result = m.inspect(7, window_hours=m.CONSERVATIVE_WINDOW_HOURS)
                self.assertEqual(result["monitoring_window_hours"], 168)
                self.assertEqual(result["observed_all_api_requests"], count)
                self.assertIn("full_extended_window_count_not_daily_usage", result["limitations"])
                now = dt.datetime.fromisoformat(result["monitoring_end_utc"])
                self.assertFalse(m.assess_observation(result, now)["live_authorized"])
                self.assertFalse(result["live_authorized"])
        for hours in (24, 169, True, 168.0):
            with self.subTest(hours=hours), patch.object(m, "read") as read:
                with self.assertRaisesRegex(m.CheckError, "monitoring_window"):
                    m.inspect(7, window_hours=hours)
                read.assert_not_called()

    def test_wrong_metric_and_negative(self):
        wrong = copy.deepcopy(page(1))
        wrong["timeSeries"][0]["resource"]["labels"]["service"] = "other"
        for data in (wrong, page(-1)):
            with self.assertRaises(m.CheckError):
                m.request_count(lambda _: data)


if __name__ == "__main__":
    unittest.main()
