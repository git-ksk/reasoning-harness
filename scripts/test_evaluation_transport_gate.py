"""No live credentials or provider traffic."""
import datetime as dt
from pathlib import Path
import tempfile
import unittest

from evaluation_checkpoint import CheckpointError
from evaluation_transport_gate import pinned_plan, fresh_quota, exercise, MODEL


class Clock:
    def __init__(self):
        self.t = 0
    def now(self):
        return self.t
    def sleep(self, seconds):
        self.t += seconds


class TransportGate(unittest.TestCase):
    def setUp(self):
        self.plan, self.wire = pinned_plan()
        self.clock = Clock()
        self.calls = []
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.path = Path(self.tmp.name)/"journal"

    def exchange(self, body, slot):
        row = self.wire[slot]
        self.assertEqual(body, row["wire_body"].encode())
        self.calls.append((slot,self.clock.now()))
        ident = str(len(self.calls))
        http = [dict(event=e,call_id=ident,model=MODEL,attempt=1,**k)
                for e,k in (("attempt_start",{}),("http_headers",{"status_code":200}),
                            ("http_response",{"status_code":200}))]
        return row["response"],http

    def run_fixture(self, exchange):
        return exercise(self.path, exchange, monotonic=self.clock.now, sleep=self.clock.sleep)

    def test_exact_dispatch_block_and_shared_pacing(self):
        report = self.run_fixture(self.exchange)
        self.assertEqual(report["status"],"COMPLETE_SCRIPTED")
        self.assertEqual((report["completed_slots"],report["attempts"]),(12,10))
        self.assertEqual([t for _,t in self.calls],list(range(0,300,30)))
        self.assertNotIn(("SIGN-04","candidate"),[s for s,_ in self.calls])
        self.assertNotIn(("SIGN-05","candidate"),[s for s,_ in self.calls])
        self.assertFalse(report["live_authorized"])

    def test_failure_is_terminal_and_not_retried(self):
        def fail(body,slot):
            self.exchange(body,slot)
            raise TimeoutError()
        report = self.run_fixture(fail)
        self.assertEqual(len(self.calls),1)
        self.assertEqual(report["status"],"HOLD")
        self.assertEqual(report["unknown_attempts"],1)
        self.assertFalse(report["resume_possible"])

    def test_unknown_usage_stops(self):
        def unknown(body,slot):
            response,http = self.exchange(body,slot)
            response = dict(response,usage={})
            return response,http
        report = self.run_fixture(unknown)
        self.assertEqual(len(self.calls),1)
        self.assertEqual(report["stop_reason"],"invalid_terminal_evidence")

    def test_quota_and_expiry_fail_closed(self):
        now = dt.datetime(2026,12,3,13,tzinfo=dt.timezone.utc)
        att = {"checked_utc":now.isoformat(),"expires_utc":(now+dt.timedelta(minutes=10)).isoformat(),
               "billing_enabled":False,"billing_account_linked":False,"pages_complete":True,
               "monitoring_window_hours":25,"free_requests_per_day":500,
               "free_requests_per_minute":15,"free_input_tokens_per_minute":250000,
               "observed_all_api_requests":31}
        self.assertEqual(fresh_quota(att,now)["reserved"],142)
        self.assertFalse(fresh_quota(att,now)["live_authorized"])
        for key,val in (("billing_enabled",True),("billing_account_linked",True),
                        ("pages_complete",False),("observed_all_api_requests",390),
                        ("expires_utc",(now+dt.timedelta(hours=1)).isoformat())):
            with self.assertRaises(CheckpointError):
                fresh_quota(dict(att,**{key:val}),now)
        with self.assertRaises(CheckpointError):
            fresh_quota(att,now+dt.timedelta(minutes=11))

    def test_pacing_failure_does_not_dispatch_next(self):
        with self.assertRaises(CheckpointError):
            exercise(self.path,self.exchange,monotonic=self.clock.now,sleep=lambda _:None)
        self.assertEqual(len(self.calls),1)


if __name__ == "__main__":
    unittest.main()
