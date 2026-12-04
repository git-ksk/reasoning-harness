"""Offline-only admission and continuation controls."""
import datetime as dt
import hashlib
import importlib.util
import json
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import MagicMock, patch

spec=importlib.util.spec_from_file_location("continuation",Path(__file__).with_name("run.py"))
m=importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)

class ContinuationTests(unittest.TestCase):
    def setUp(self):
        self.now=dt.datetime(2026,12,4,14,0,tzinfo=dt.timezone.utc)
        self.head="a"*40
        self.env={"GITHUB_ACTIONS":"true","GITHUB_EVENT_NAME":"workflow_dispatch",
                  "GITHUB_REF":"refs/heads/"+m.op.BRANCH,"GITHUB_REF_NAME":m.op.BRANCH,
                  "GITHUB_REPOSITORY":m.op.REPO,"GITHUB_RUN_ATTEMPT":"1","ENGINE076_TARGET":m.TARGET,
                  "GITHUB_SHA":self.head,"GITHUB_RUN_ID":"999",
                  "GITHUB_WORKFLOW_REF":m.op.REPO+"/"+m.op.WORKFLOW+"@refs/heads/"+m.op.BRANCH}
        self.proof={"head":self.head}
        self.att={"approval":m.APPROVAL,"head":self.head,
                  "plan_sha256":m.digest(m.HERE/"proposed-continuation.json"),
                  "assessment_request_sha256":m.read(m.HERE/"assessment-request.json")["request_sha256"],
                  "model":m.op.MODEL,"prior_run_id":m.PRIOR_RUN,
                  "credential_binding":"unchanged_ci_fingerprint_47157903109","credential_metadata_unchanged":True,
                  "checked_utc":self.now.isoformat(),"expires_utc":(self.now+dt.timedelta(minutes=30)).isoformat(),
                  "billing_enabled":False,"billing_account_linked":False,"pages_complete":True,
                  "monitoring_window_hours":25,"free_requests_per_day":500,"free_requests_per_minute":15,
                  "free_input_tokens_per_minute":250000,"observed_all_api_requests":20}
        route={"run_attempt":1,"head_branch":m.op.BRANCH,"event":"workflow_dispatch","path":m.op.WORKFLOW}
        self.runs={"total_count":2,"workflow_runs":[dict(route,id=m.PRIOR_RUN,head_sha=m.PRIOR_HEAD,status="completed",conclusion="failure"),
                                                   dict(route,id=999,head_sha=self.head,status="in_progress")]}
    def test_frozen_prefix_and_pin(self):
        p,c,r,pin=m.load()
        self.assertEqual(len(c),4)
        self.assertEqual(len(r["L3-02"]["stages"]),3)
        self.assertEqual(pin["request_sha256"],p["assessment_request_sha256"])
        self.assertIn(b'input.case.id == "L3-02"',m.adapted_source())
        self.assertIn(b'if name != "assessment" || index != 3 || self.prefix.len() != 3',m.adapted_source())
        self.assertIn(b'adapter.set_single_attempt(true)',m.adapted_source())
    def test_exact_admission(self):
        self.assertGreater(m.admit(self.env,self.att,self.proof,self.now),self.now)
        for field,value in [("GITHUB_RUN_ATTEMPT","2"),("ENGINE076_TARGET","operation-076"),("GITHUB_SHA","b"*40),("GITHUB_EVENT_NAME","push")]:
            with self.assertRaises(m.op.Hold):
                m.admit(dict(self.env,**{field:value}),self.att,self.proof,self.now)
        for field,value in [("approval","engine076-operation-32-plus-1"),("billing_enabled",True),
                            ("billing_account_linked",True),("pages_complete",False),
                            ("observed_all_api_requests",399),("credential_metadata_unchanged",False),
                            ("prior_run_id",0),("assessment_request_sha256","0"*64)]:
            with self.assertRaises(m.op.Hold):
                m.admit(self.env,dict(self.att,**{field:value}),self.proof,self.now)
        with self.assertRaises(m.op.Hold):
            m.admit(self.env,self.att,self.proof,self.now+dt.timedelta(hours=1))
    def test_history(self):
        m.history(self.env,self.runs)
        for rows in [self.runs["workflow_runs"][:1],self.runs["workflow_runs"]+[dict(self.runs["workflow_runs"][1],id=998)],
                     [self.runs["workflow_runs"][0],dict(self.runs["workflow_runs"][1],run_attempt=2)]]:
            with self.assertRaises(m.op.Hold):
                m.history(self.env,{"total_count":len(rows),"workflow_runs":rows})
    def test_missing_admission_never_networks(self):
        _,c,_,pin=m.load()
        pre={"proof":self.proof,"status":"PASS","provider_calls":0,"new_assessment":pin,"rows":[{"structural_pass":True} for _ in c]}
        with tempfile.TemporaryDirectory() as tmp,patch.object(m,"build_proof",return_value=self.proof),patch.dict(m.os.environ,self.env,clear=True),patch.object(m.subprocess,"check_output") as gh,patch.object(m.urllib.request,"build_opener") as http:
            # load() does no network or subprocess work.
            with self.assertRaises(m.op.Hold):
                m.live(Path(tmp),Path(tmp)/"live",pre)
            gh.assert_not_called()
            http.assert_not_called()
    def test_live_target_guard(self):
        _,cases,records,pin=m.load()
        c=next(x for x in cases if x["id"]=="L3-01")
        with patch.object(m.subprocess,"run") as runner:
            with self.assertRaises(m.op.Hold):
                m.invoke(Path("not-a-client"),Path("."),c,records[c["id"]],pin,"live","fixture")
            runner.assert_not_called()

    def test_full_live_driver_with_inert_transport(self):
        _,cases,records,pin=m.load()
        prior=records["L3-02"]
        pre={"proof":self.proof,"status":"PASS","provider_calls":0,"new_assessment":pin,
             "rows":[{"structural_pass":True} for _ in cases]}
        key="fixture-not-a-real-key"
        env=dict(self.env,GEMINI_API_KEY=key,ENGINE620_GEMINI_KEY_SHA256=hashlib.sha256(key.encode()).hexdigest(),
                 ENGINE076_OPERATION_L3_ADMISSION_JSON=json.dumps(self.att))
        for scenario in ("accepted","bad_revision","bad_journal","transport_failure"):
            with self.subTest(scenario=scenario),tempfile.TemporaryDirectory() as tmp:
                out=Path(tmp)/"live"
                response=MagicMock()
                response.status=200
                response.geturl.return_value="https://generativelanguage.googleapis.com/v1beta/models/"+m.op.MODEL
                response.read.return_value=json.dumps({"name":"models/"+m.op.MODEL,
                    "version":"wrong" if scenario=="bad_revision" else "3.5-flash-lite-07-2026"}).encode()
                opener=MagicMock()
                opener.open.return_value.__enter__.return_value=response
                def fake_client(args,**kwargs):
                    self.assertEqual(args[-1],"live")
                    payload=json.loads(kwargs["input"])
                    self.assertEqual(payload["case"]["id"],"L3-02")
                    self.assertEqual(payload["prefix"],prior["stages"])
                    self.assertEqual(payload["expected_assessment"],pin)
                    self.assertEqual(kwargs["env"]["ENGINE076_OPERATION_ASSESSMENT_ADMITTED"],"1")
                    result=m.read(m.HERE/"offline/L3-02.json")
                    result["mode"]="live"
                    last=result["stages"][-1]
                    scripted=last.pop("scripted")
                    last.update(response={"model":m.op.MODEL,"text":json.dumps(scripted),
                        "provider_attempts":1,"finish_reason":"completed",
                        "usage":{"input_tokens":400,"output_tokens":40,"total_tokens":440}},elapsed_ms=1)
                    result["total_tokens"]+=440
                    result["output_tokens"]+=40
                    journal=[{"event":"replay","record":x} for x in result["stages"][:3]]
                    journal += [{"event":"dispatch","record":pin}]
                    events=[{"event":kind,"call_id":"fixture","attempt":1,"model":m.op.MODEL,
                             "status_code":200} for kind in ("attempt_start","http_headers","http_response")]
                    if scenario!="transport_failure":
                        journal.append({"event":"response","record":last})
                    else:
                        events=events[:1]
                        result["failure"]="provider_failure"
                    if scenario=="bad_journal":
                        journal[3]["record"]={"stage":"wrong"}
                    (out/"L3-02.stages.jsonl").write_text("".join(json.dumps(x)+"\n" for x in journal))
                    (out/"L3-02.http.jsonl").write_text("".join(json.dumps(x)+"\n" for x in events))
                    return SimpleNamespace(stdout=json.dumps(result),returncode=int(scenario=="transport_failure"))
                with patch.object(m,"build_proof",return_value=self.proof),patch.dict(m.os.environ,env,clear=True),patch.object(m.op,"utc",return_value=self.now),patch.object(m.subprocess,"check_output",return_value=json.dumps(self.runs)),patch.object(m.urllib.request,"build_opener",return_value=opener),patch.object(m.time,"sleep"),patch.object(m.subprocess,"run",side_effect=fake_client) as runner:
                    status=m.live(Path(tmp),out,pre)
                    summary=m.read(out/"summary.json")
                    self.assertEqual(opener.open.call_count,1)
                    self.assertEqual(summary["metadata_attempts"],1)
                    if scenario=="accepted":
                        self.assertEqual(status,0)
                        self.assertEqual(summary["status"],"REVIEW_REQUIRED")
                        self.assertEqual(summary["combined_generation_attempts"],23)
                        self.assertEqual(summary["combined_known_total_tokens"],17739)
                        self.assertTrue(summary["new_usage"]["usage_complete"])
                        self.assertEqual(runner.call_count,1)
                    else:
                        self.assertEqual(status,1)
                        self.assertEqual(summary["status"],"HOLD")
                        self.assertEqual(runner.call_count,0 if scenario=="bad_revision" else 1)
                        if scenario=="transport_failure":
                            self.assertFalse(summary["new_usage"]["usage_complete"])

if __name__=="__main__":
    unittest.main()
