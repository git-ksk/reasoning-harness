import copy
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

    def test_wrong_metric_and_negative(self):
        wrong = copy.deepcopy(page(1))
        wrong["timeSeries"][0]["resource"]["labels"]["service"] = "other"
        for data in (wrong, page(-1)):
            with self.assertRaises(m.CheckError):
                m.request_count(lambda _: data)


if __name__ == "__main__":
    unittest.main()
