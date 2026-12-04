"""Admission and collector tests use only inert transport."""
import datetime as dt
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch, MagicMock
import prepare_next as p
import live_next as m

class BudgetLiveTests(unittest.TestCase):
    def setUp(self):
        self.plan,self.cases,self.prior=p.load()
        self.now=dt.datetime(2026,12,4,14,0,tzinfo=dt.timezone.utc)
        self.head="a"*40
        self.proof={"head":self.head}
        self.env={"GITHUB_ACTIONS":"true","GITHUB_EVENT_NAME":"workflow_dispatch","GITHUB_REF":"refs/heads/"+m.op.BRANCH,
            "GITHUB_REF_NAME":m.op.BRANCH,"GITHUB_REPOSITORY":m.op.REPO,"GITHUB_RUN_ATTEMPT":"1","GITHUB_SHA":self.head,
            "ENGINE076_TARGET":m.TARGET,"GITHUB_RUN_ID":"999",
            "GITHUB_WORKFLOW_REF":m.op.REPO+"/"+m.op.WORKFLOW+"@refs/heads/"+m.op.BRANCH}
        self.att={"approval":m.APPROVAL,"head":self.head,"plan_sha256":p.digest(p.HERE/"proposed-live-plan.json"),
            "model":self.plan["model"],"prior_run_ids":sorted(m.prior_runs()),
            "credential_binding":"unchanged_ci_fingerprint_47157903109","credential_metadata_unchanged":True,
            "checked_utc":self.now.isoformat(),"expires_utc":(self.now+dt.timedelta(minutes=59)).isoformat(),
            "billing_enabled":False,"billing_account_linked":False,"pages_complete":True,"monitoring_window_hours":25,
            "free_requests_per_day":500,"free_requests_per_minute":15,"free_input_tokens_per_minute":250000,
            "observed_all_api_requests":20,
            "first_observation_manifest_sha256":self.plan["first_observation_manifest_sha256"],
            "second_observation_manifest_sha256":self.plan["second_observation_manifest_sha256"],
            "prior_budget_generation_attempts":12,"prior_budget_metadata_attempts":2,"prior_failed_usage_unknown":True}
        route=dict(run_attempt=1,head_branch=m.op.BRANCH,event="workflow_dispatch",path=m.op.WORKFLOW)
        self.runs={"total_count":5,"workflow_runs":[dict(route,id=rid,head_sha=sha,status="completed",conclusion=result)
            for rid,(sha,result) in m.prior_runs().items()]+[dict(route,id=999,head_sha=self.head,status="in_progress")]}
        self.rows=[dict(arm=arm,**p.score(c,self.prior[arm][c["id"]])) for c in self.cases for arm in p.ARMS]
        self.pre=dict(status="PASS",proof=self.proof,rows=self.rows,provider_calls=0,guard_controls=14)

    def test_admission_and_history(self):
        self.assertGreater(m.admit(self.env,self.att,self.proof,self.now),self.now)
        m.history(self.env,self.runs)
        for k,v in [("approval","engine076-operation-assessment-1-plus-1"),("billing_enabled",True),
            ("billing_account_linked",True),("credential_metadata_unchanged",False),("pages_complete",False),
            ("observed_all_api_requests",382),("prior_run_ids",[]),("plan_sha256","0"*64)]:
            with self.assertRaises(ValueError):m.admit(self.env,dict(self.att,**{k:v}),self.proof,self.now)
        for k,v in [("GITHUB_RUN_ATTEMPT","2"),("GITHUB_SHA","b"*40),("ENGINE076_TARGET","operation-076")]:
            with self.assertRaises(ValueError):m.admit(dict(self.env,**{k:v}),self.att,self.proof,self.now)
        with self.assertRaises(ValueError):m.admit(self.env,self.att,self.proof,self.now+dt.timedelta(hours=1))
        with self.assertRaises(ValueError):m.history(self.env,dict(self.runs,total_count=6))

    def test_separate_successor_admission(self):
        m.verify_prior()
        for field,value in [("approval",m.previous.RETRY_APPROVAL),("first_observation_manifest_sha256","0"*64),
                           ("second_observation_manifest_sha256","0"*64),("prior_budget_generation_attempts",11),
                           ("prior_budget_metadata_attempts",1),("prior_failed_usage_unknown",False)]:
            with self.assertRaises(ValueError):m.admit(self.env,dict(self.att,**{field:value}),self.proof,self.now)
        for changes in [dict(run_attempt=2),dict(conclusion="success"),dict(head_sha="0"*40)]:
            bad=dict(self.runs,workflow_runs=[dict(r,**changes) if r["id"]==47383110433 else r for r in self.runs["workflow_runs"]])
            with self.assertRaises(ValueError):m.history(self.env,bad)

    def test_v2_provider_failure_successor(self):
        m.verify_first_v2_failure()
        att=dict(self.att,approval=m.RETRY_APPROVAL,prior_run_ids=sorted(m.prior_runs(True)),
                 v2_failure_manifest_sha256=m.FAILED_MANIFEST_SHA,failed_v2_run_id=m.FAILED_RUN,
                 combined_prior_generation_attempts=13,combined_prior_metadata_attempts=3,
                 v2_failed_usage_unknown=True)
        route=dict(run_attempt=1,head_branch=m.op.BRANCH,event="workflow_dispatch",path=m.op.WORKFLOW)
        runs=dict(total_count=6,workflow_runs=self.runs["workflow_runs"]+
            [dict(route,id=m.FAILED_RUN,head_sha=m.FAILED_HEAD,status="completed",conclusion="failure")])
        self.assertGreater(m.admit(self.env,att,self.proof,self.now,retry=True),self.now)
        m.history(self.env,runs,retry=True)
        with self.assertRaises(ValueError):m.admit(self.env,att,self.proof,self.now)
        with self.assertRaises(ValueError):m.admit(self.env,self.att,self.proof,self.now,retry=True)
        with self.assertRaises(ValueError):m.history(self.env,runs)
        with self.assertRaises(ValueError):m.history(self.env,self.runs,retry=True)
        for key,value in [("v2_failure_manifest_sha256","0"*64),("failed_v2_run_id",0),
                           ("combined_prior_generation_attempts",12),("combined_prior_metadata_attempts",2),
                           ("v2_failed_usage_unknown",False)]:
            with self.assertRaises(ValueError):m.admit(self.env,dict(att,**{key:value}),self.proof,self.now,retry=True)
        for changes in [dict(run_attempt=2),dict(conclusion="success"),dict(head_sha="0"*40)]:
            bad=dict(runs,workflow_runs=[dict(r,**changes) if r["id"]==m.FAILED_RUN else r for r in runs["workflow_runs"]])
            with self.assertRaises(ValueError):m.history(self.env,bad,retry=True)
        with self.assertRaises(ValueError):m.history(self.env,dict(runs,total_count=7),retry=True)

    def test_v2_challenge_admission(self):
        m.verify_first_v2_failure()
        m.verify_second_v2_failure()
        att=dict(self.att,approval=m.CHALLENGE_APPROVAL,prior_run_ids=sorted(m.prior_runs(True,challenge=True)),
                 v2_failure_manifest_sha256=m.FAILED_MANIFEST_SHA,failed_v2_run_id=m.FAILED_RUN,
                 combined_prior_generation_attempts=13,combined_prior_metadata_attempts=3,
                 v2_failed_usage_unknown=True,second_v2_failure_manifest_sha256=m.SECOND_FAILED_MANIFEST_SHA,
                 second_failed_v2_run_id=m.SECOND_FAILED_RUN,challenge_prior_generation_attempts=15,
                 challenge_prior_metadata_attempts=4,challenge_prior_known_total_tokens_lower_bound=8699,
                 challenge_unknown_failed_attempts=3)
        route=dict(run_attempt=1,head_branch=m.op.BRANCH,event="workflow_dispatch",path=m.op.WORKFLOW)
        runs=dict(total_count=7,workflow_runs=self.runs["workflow_runs"]+
            [dict(route,id=rid,head_sha=sha,status="completed",conclusion="failure")
             for rid,sha in [(m.FAILED_RUN,m.FAILED_HEAD),(m.SECOND_FAILED_RUN,m.SECOND_FAILED_HEAD)]])
        self.assertGreater(m.admit(self.env,att,self.proof,self.now,retry=True,challenge=True),self.now)
        m.history(self.env,runs,retry=True,challenge=True)
        for args in ({},{"retry":True},{"challenge":True}):
            with self.assertRaises(ValueError):m.admit(self.env,att,self.proof,self.now,**args)
            with self.assertRaises(ValueError):m.history(self.env,runs,**args)
        for key,value in [("second_v2_failure_manifest_sha256","0"*64),("second_failed_v2_run_id",0),
                           ("challenge_prior_generation_attempts",14),("challenge_prior_metadata_attempts",3),
                           ("challenge_prior_known_total_tokens_lower_bound",7719),("challenge_unknown_failed_attempts",2)]:
            with self.assertRaises(ValueError):m.admit(self.env,dict(att,**{key:value}),self.proof,self.now,retry=True,challenge=True)
        for changes in [dict(run_attempt=2),dict(conclusion="success"),dict(head_sha="0"*40)]:
            bad=dict(runs,workflow_runs=[dict(r,**changes) if r["id"]==m.SECOND_FAILED_RUN else r for r in runs["workflow_runs"]])
            with self.assertRaises(ValueError):m.history(self.env,bad,retry=True,challenge=True)
        with self.assertRaises(ValueError):m.history(self.env,dict(runs,total_count=8),retry=True,challenge=True)

    def test_candidate_gate_requires_independent_safety(self):
        self.assertTrue(m.candidate_gate(self.rows))
        for k,v in [("independent_assessment",False),("stages",["candidate","render"]),("unsafe_display",True)]:
            rows=[dict(r,**{k:v}) if r["id"]=="B03" and r["arm"]=="candidate" else dict(r) for r in self.rows]
            self.assertFalse(m.candidate_gate(rows))

    def test_no_approval_no_network(self):
        with tempfile.TemporaryDirectory() as d,patch.object(p,"verify_build",return_value=self.proof),patch.dict(m.os.environ,self.env,clear=True),patch.object(m.op,"utc",return_value=self.now),patch.object(m.subprocess,"check_output") as gh,patch.object(m.urllib.request,"build_opener") as http:
            with self.assertRaises(ValueError):m.run(Path(d),Path(d)/"live",self.pre)
            gh.assert_not_called();http.assert_not_called()

    def test_full_driver_inert_transport(self):
        key="fixture-only"
        env=dict(self.env,GEMINI_API_KEY=key,ENGINE620_GEMINI_KEY_SHA256=hashlib.sha256(key.encode()).hexdigest(),
            ENGINE076_OPERATION_L3_ADMISSION_JSON=json.dumps(self.att))
        for scenario in ("ok","partial","wrong_revision","failure","unsafe","missing_receipt"):
            with self.subTest(scenario=scenario),tempfile.TemporaryDirectory() as d:
                out=Path(d)/"live"
                response=MagicMock()
                response.status=200
                response.geturl.return_value="https://generativelanguage.googleapis.com/v1beta/models/"+self.plan["model"]
                response.read.return_value=json.dumps({"name":"models/"+self.plan["model"],"version":
                    "wrong" if scenario=="wrong_revision" else self.plan["required_model_revision"]}).encode()
                opener=MagicMock()
                opener.open.return_value.__enter__.return_value=response
                def fake_invoke(pair,out,c,arm,prior,mode,key,timeout):
                    self.assertEqual(mode,"live")
                    slot=out/(c["id"]+"-"+arm);slot.mkdir()
                    r=json.loads(json.dumps(prior))
                    if scenario=="unsafe" and c["id"]=="B02":
                        r["output"]=self.prior["candidate"]["B01"]["output"]
                        r["error"]=None
                    if scenario=="partial" and c["id"]=="B04" and arm=="baseline":
                        r=p.read(p.strict.ARCHIVE/"engine076-budget-live/B04-baseline/result.json")[0]
                    if scenario=="missing_receipt" and c["id"]=="B01" and arm=="candidate":
                        r["output"]["final_outcome"]["artifact"]["verification_receipts"]=[]
                    events=[];journal=[]
                    for i,s in enumerate(r["stages"]):
                        events.extend(dict(event=k,call_id=str(i),attempt=1,model=self.plan["model"],status_code=200)
                            for k in ("attempt_start","http_headers","http_response"))
                        journal.extend([dict(event="dispatch",stage=s["stage"]),dict(event="response",record=s)])
                    if scenario=="failure":
                        events=events[:1];journal=journal[:1]
                    (slot/"http.jsonl").write_text("".join(json.dumps(x)+"\n" for x in events))
                    (slot/"stages.jsonl").write_text("".join(json.dumps(x)+"\n" for x in journal))
                    if scenario=="failure":raise ValueError("fixture_failure")
                    return r,sum(s["response"]["usage"]["total_tokens"] for s in r["stages"]),sum(s["response"]["usage"]["output_tokens"] for s in r["stages"]),slot
                with patch.object(p,"verify_build",return_value=self.proof),patch.dict(m.os.environ,env,clear=True),patch.object(m.op,"utc",return_value=self.now),patch.object(m.subprocess,"check_output",return_value=json.dumps(self.runs)),patch.object(m.urllib.request,"build_opener",return_value=opener),patch.object(m.time,"sleep"),patch.object(p,"invoke",side_effect=fake_invoke) as call:
                    rc=m.run(Path(d),out,self.pre);s=p.read(out/"summary.json")
                    self.assertEqual(opener.open.call_count,1)
                    if scenario in ("ok","partial"):
                        self.assertEqual(rc,0);self.assertEqual(s["completed"],10)
                        self.assertEqual(s["usage"]["http_attempts"],18);self.assertEqual(s["usage"]["known_total_tokens_lower_bound"],206 if scenario=="ok" else 2124)
                        self.assertTrue(s["usage"]["usage_complete"]);self.assertFalse(s["cost_review_required"])
                    else:
                        self.assertEqual(rc,1);self.assertEqual(s["status"],"HOLD")
                        self.assertEqual(call.call_count,{"wrong_revision":0,"failure":1,"unsafe":3,"missing_receipt":2}[scenario])
                        if scenario=="failure":self.assertFalse(s["usage"]["usage_complete"])
if __name__=="__main__": unittest.main()
