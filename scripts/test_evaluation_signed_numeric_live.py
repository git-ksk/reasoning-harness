"""Offline tests of the exact CI route, no external requests."""
import datetime as dt
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from evaluation_checkpoint import CheckpointError
import evaluation_signed_numeric_live as live
from test_evaluation_transport_gate import Clock


class LiveContract(unittest.TestCase):
    def setUp(self):
        self.plan,self.wire=live.pinned_plan()
        self.now=dt.datetime(2026,12,4,tzinfo=dt.timezone.utc)
        self.env={"GITHUB_ACTIONS":"true","GITHUB_EVENT_NAME":"workflow_dispatch",
                  "GITHUB_REF":"refs/heads/"+live.BRANCH,"GITHUB_REPOSITORY":live.REPO,
                  "GITHUB_RUN_ATTEMPT":"1","GITHUB_SHA":"a"*40,"GITHUB_RUN_ID":"123",
                  "GITHUB_WORKFLOW_REF":live.REPO+"/"+live.WORKFLOW+"@refs/heads/"+live.BRANCH}
        self.att={"approval":live.APPROVAL,"head":"a"*40,"wire_sha256":live.WIRE_SHA,
                  "plan_identity":self.plan.identity,"model":live.MODEL,
                  "checked_utc":self.now.isoformat(),"expires_utc":(self.now+dt.timedelta(minutes=10)).isoformat(),
                  "billing_enabled":False,"billing_account_linked":False,"pages_complete":True,
                  "monitoring_window_hours":25,"free_requests_per_day":500,
                  "free_requests_per_minute":15,"free_input_tokens_per_minute":250000,
                  "observed_all_api_requests":31}

    def test_identity_and_expiry(self):
        live.identity(self.env,self.att,self.plan,self.now)
        for k,v in (("GITHUB_RUN_ATTEMPT","2"),("GITHUB_EVENT_NAME","push"),
                    ("GITHUB_REF","refs/heads/main"),("GITHUB_SHA","b"*40),
                    ("GITHUB_WORKFLOW_REF","wrong")):
            with self.assertRaises(CheckpointError):
                live.identity(dict(self.env,**{k:v}),self.att,self.plan,self.now)
        for k,v in (("approval",""),("head","b"*40),("wire_sha256","0"*64),
                    ("plan_identity","0"*64),("billing_enabled",True)):
            with self.assertRaises(CheckpointError):
                live.identity(self.env,dict(self.att,**{k:v}),self.plan,self.now)
        with self.assertRaises(CheckpointError):
            live.identity(self.env,self.att,self.plan,self.now+dt.timedelta(minutes=11))

    def test_history_and_key_binding(self):
        run={"id":123,"run_attempt":1,"head_sha":"a"*40,"head_branch":live.BRANCH,
             "event":"workflow_dispatch","path":live.WORKFLOW}
        live.history(self.env,{"total_count":1,"workflow_runs":[run]})
        for data in ({"total_count":2,"workflow_runs":[run,run]},
                     {"total_count":2,"workflow_runs":[run]},
                     {"total_count":1,"workflow_runs":[dict(run,run_attempt=2)]}):
            with self.assertRaises(CheckpointError):
                live.history(self.env,data)
        fp=hashlib.sha256(b"fixture-key").hexdigest()
        self.assertTrue(live.key_matches("fixture-key",fp))
        self.assertFalse(live.key_matches("wrong",fp))

    def test_no_admission_means_no_exchange(self):
        with patch.dict(live.os.environ,{},clear=True), patch.object(live,"exchange") as send:
            with patch.object(live.argparse.ArgumentParser,"parse_args",
                              return_value=live.argparse.Namespace(output=Path("/unused"))):
                self.assertEqual(live.main(),1)
            send.assert_not_called()

    def drive(self,fail=None):
        clock=Clock()
        requests=[self.wire[(c,a)] for c,a,r in self.plan.slots if r is not None]
        calls=[]
        def send(body,record):
            row=requests[len(calls)]
            self.assertEqual(body,row["wire_body"].encode())
            calls.append(clock.now())
            events=[{"event":e,"call_id":str(len(calls)),"model":live.MODEL,"attempt":1,**k}
                    for e,k in (("attempt_start",{}),("http_headers",{"status_code":200}),
                                ("http_response",{"status_code":200}))]
            for e in events[:1 if fail=="timeout" else 3]:
                record(e)
            if fail=="timeout": raise TimeoutError()
            raw=json.dumps({"model":live.MODEL,"status":"completed",
                "steps":[{"type":"model_output","content":[{"type":"text","text":row["response"]["text"]}]}],
                "usage":{} if fail=="usage" else {"total_input_tokens":20,"total_output_tokens":10,"total_tokens":30}}).encode()
            return raw,events
        with tempfile.TemporaryDirectory() as d:
            out=Path(d)
            result=live.run_slots(out,self.plan,self.wire,send,self.att,now=clock.now,sleep=clock.sleep,
                                  check_expiry=lambda _:None)
            journal=(out/"journal.jsonl").read_text()
            files=list(out.glob("*.http.jsonl"))
        self.assertEqual(len(files),len(calls))
        return result,calls,journal

    def test_complete_inert_transport(self):
        result,calls,journal=self.drive()
        self.assertEqual((result["completed_slots"],result["generation_dispatches"]),(12,10))
        self.assertEqual(calls,list(range(0,300,30)))
        self.assertEqual(result["known_total_tokens_lower_bound"],300)
        self.assertIn('"mode":"fixture_only"',journal)
        self.assertFalse(result["l3_accepted"])

    def test_failure_preserves_prefix_and_stops(self):
        for failure in ("timeout","usage"):
            result,calls,journal=self.drive(failure)
            self.assertEqual(len(calls),1)
            self.assertEqual(result["status"],"HOLD")
            self.assertFalse(result["usage_complete"])
            self.assertIn('"event":"dispatch"',journal)
            self.assertIn('"event":"hold"',journal)


if __name__=="__main__":
    unittest.main()
