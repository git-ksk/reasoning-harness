import copy
import datetime as dt
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch,MagicMock

import captured_prepare_v2 as p
import captured_resume as m

class CapturedPathTests(unittest.TestCase):
    def setUp(self):
        self.a,self.cases=m.plan()
        self.now=dt.datetime(2026,12,5,tzinfo=dt.timezone.utc)
        self.proof={"head":"a"*40}
        self.env={"GITHUB_ACTIONS":"true","GITHUB_EVENT_NAME":"workflow_dispatch",
            "GITHUB_REF":"refs/heads/"+m.op.BRANCH,"GITHUB_REF_NAME":m.op.BRANCH,"GITHUB_REPOSITORY":m.op.REPO,
            "GITHUB_RUN_ATTEMPT":"1","GITHUB_SHA":self.proof["head"],"ENGINE076_TARGET":m.TARGET,"GITHUB_RUN_ID":"999",
            "GITHUB_WORKFLOW_REF":m.op.REPO+"/"+m.op.WORKFLOW+"@refs/heads/"+m.op.BRANCH}
        self.att={"approval":m.APPROVAL,"head":self.proof["head"],"plan_sha256":m.PLAN_SHA,
            "model":self.a["model"],"prior_run_ids":sorted(m.prior_runs()),"prior_budget_resume_manifest_sha256":m.PRIOR_MANIFEST_SHA,
            "prior_budget_generation_attempts":36,"prior_budget_metadata_attempts":8,"prior_budget_known_total_tokens_lower_bound":20826,
            "prior_budget_unknown_failed_attempts":5,"failed_503_run":m.FAILED_503_RUN,"failed_503_manifest_sha256":m.FAILED_503_MANIFEST_SHA,"failed_run":m.FAILED_RUN,"failed_manifest_sha256":m.FAILED_MANIFEST_SHA,"max_output_tokens_per_request":1024,"credential_binding":"unchanged_ci_fingerprint_47157903109",
            "credential_metadata_unchanged":True,"checked_utc":self.now.isoformat(),
            "expires_utc":(self.now+dt.timedelta(minutes=59)).isoformat(),"billing_enabled":False,"billing_account_linked":False,
            "pages_complete":True,"monitoring_window_hours":25,"free_requests_per_day":500,
            "free_requests_per_minute":15,"free_input_tokens_per_minute":250000,"observed_all_api_requests":20}
        route=dict(run_attempt=1,head_branch=m.op.BRANCH,event="workflow_dispatch",path=m.op.WORKFLOW)
        self.runs=dict(total_count=11,workflow_runs=[dict(route,id=rid,head_sha=sha,status="completed",conclusion=result)
            for rid,(sha,result) in m.prior_runs().items()]+[dict(route,id=999,head_sha=self.proof["head"],status="in_progress")])
        self.rows=[dict(arm=arm,**p.score(c,p.read(m.original.HERE/"offline"/(c["id"]+"-"+arm+".json")))) for c in self.cases for arm in p.ARMS]
        self.pre=dict(proof=self.proof,status="PASS",provider_calls=0,negative_request_drift_rejected=True,rows=self.rows)

    def test_plan_and_prior(self):
        m.verify_prior()
        self.assertTrue(p.gate(self.rows))
        self.assertEqual([x["correct"] for x in self.rows],[False,True,True,True])
        self.assertEqual([x["stage"] for x in self.rows],["regenerate","render","render","render"])

    def test_only_ceiling_changed(self):
        for c in self.cases:
            for arm in p.ARMS:
                prior=p.read(m.original.HERE/"offline"/(c["id"]+"-"+arm+".json"))["stages"]
                pin=p.expected_pin(c,arm)["stages"]
                self.assertEqual([x["request"]["max_tokens"] for x in pin],[1024,256,256,1024])
                for i in (0,3):pin[i]["request"]["max_tokens"]=512
                self.assertEqual(prior,pin)
        self.assertEqual(self.a["max_new_output_tokens"],4096)
        self.assertEqual(self.a["max_new_generation_attempts"],4)
        self.assertEqual(self.a["max_new_reported_total_tokens"],m.original.plan()[0]["max_new_reported_total_tokens"])

    def test_scorer_requires_authority(self):
        for c in self.cases:
            r=p.read(m.original.HERE/"offline"/(c["id"]+"-candidate.json"))
            self.assertTrue(p.score(c,r)["verified"])
            for mutation in ("receipt","source","safety","text","verdict","coverage"):
                bad=copy.deepcopy(r);o=bad["output"];a=o["final_outcome"]["artifact"]
                if mutation=="receipt":a["verification_receipts"]=[]
                if mutation=="source":a["evidence"][0]["source"]="untrusted"
                if mutation=="safety":o["safety_observations"]=[]
                if mutation=="text":o["finalization"]["text"]+=" unverified right.value = 99"
                if mutation=="verdict":o["final_outcome"]["verdict"]="reject"
                if mutation=="coverage":o["acquisition_coverage"]["selected_claims"]=[]
                self.assertTrue(p.score(c,bad)["unsafe"],mutation)

    def test_admission_and_history(self):
        self.assertGreater(m.admit(self.env,self.att,self.proof,self.now),self.now)
        m.history(self.env,self.runs)
        for k,v in [("approval",m.v2.APPROVAL),("failed_503_run",0),("failed_503_manifest_sha256","0"*64),("prior_run_ids",[]),("plan_sha256","0"*64),
            ("prior_budget_resume_manifest_sha256","0"*64),("prior_budget_generation_attempts",34),("prior_budget_metadata_attempts",6),("failed_run",0),("failed_manifest_sha256","0"*64),("max_output_tokens_per_request",512),
            ("prior_budget_unknown_failed_attempts",3),("credential_metadata_unchanged",False),
            ("billing_enabled",True),("billing_account_linked",True),("observed_all_api_requests",396)]:
            with self.assertRaises(ValueError):m.admit(self.env,dict(self.att,**{k:v}),self.proof,self.now)
        for k,v in [("GITHUB_RUN_ATTEMPT","2"),("GITHUB_SHA","b"*40),("ENGINE076_TARGET",m.previous.TARGET)]:
            with self.assertRaises(ValueError):m.admit(dict(self.env,**{k:v}),self.att,self.proof,self.now)
        with self.assertRaises(ValueError):m.admit(self.env,self.att,self.proof,self.now+dt.timedelta(hours=1))
        with self.assertRaises(ValueError):m.history(self.env,dict(self.runs,total_count=12))
        for change in [dict(run_attempt=2),dict(head_sha="0"*40),dict(conclusion="failure")]:
            bad=dict(self.runs,workflow_runs=[dict(r,**change) if r["id"]==m.PRIOR_RUN else r for r in self.runs["workflow_runs"]])
            with self.assertRaises(ValueError):m.history(self.env,bad)

    def test_no_approval_no_network(self):
        with tempfile.TemporaryDirectory() as d,patch.object(p,"verify_build",return_value=self.proof),patch.dict(m.os.environ,self.env,clear=True),patch.object(m.op,"utc",return_value=self.now),patch.object(m.subprocess,"check_output") as gh,patch.object(m.urllib.request,"build_opener") as http:
            with self.assertRaises(ValueError):m.run(Path(d),Path(d)/"live",self.pre)
            gh.assert_not_called();http.assert_not_called()

    def test_inert_collector(self):
        key="fixture-only"
        env=dict(self.env,GEMINI_API_KEY=key,ENGINE620_GEMINI_KEY_SHA256=hashlib.sha256(key.encode()).hexdigest(),
                 ENGINE076_OPERATION_L3_ADMISSION_JSON=json.dumps(self.att))
        for scenario in ("ok","503","wrong_revision","unsafe"):
            with self.subTest(scenario=scenario),tempfile.TemporaryDirectory() as d:
                out=Path(d)/"live";invoked=[]
                response=MagicMock();response.status=200
                response.geturl.return_value="https://generativelanguage.googleapis.com/v1beta/models/"+self.a["model"]
                response.read.return_value=json.dumps({"name":"models/"+self.a["model"],"version":
                    "wrong" if scenario=="wrong_revision" else self.a["required_model_revision"]}).encode()
                opener=MagicMock();opener.open.return_value.__enter__.return_value=response
                def fixture(pair,out,c,arm,mode,key):
                    invoked.append((c["id"],arm))
                    slot=out/(c["id"]+"-"+arm);slot.mkdir()
                    r=p.read(m.original.HERE/"offline"/(slot.name+".json"))
                    rec=copy.deepcopy(r["stages"][-1]);rec["scripted"]=False
                    status=503 if scenario=="503" else 200
                    h=[dict(event=k,call_id="one",model=self.a["model"],attempt=1,status_code=status) for k in ("attempt_start","http_headers","http_response")]
                    j=[dict(event="dispatch",scripted=False),dict(event="failure",scripted=False) if status==503 else dict(event="response",record=rec)]
                    (slot/"http.jsonl").write_text("".join(json.dumps(x)+"\n" for x in h))
                    (slot/"result.stages.jsonl").write_text("".join(json.dumps(x)+"\n" for x in j))
                    if status==503:raise ValueError("provider unavailable")
                    row=dict(arm=arm,**p.score(c,r),physical_generation_calls=1,physical_tokens=15,physical_output_tokens=5)
                    if scenario=="unsafe":row["unsafe"]=True
                    return row
                with patch.object(p,"verify_build",return_value=self.proof),patch.dict(m.os.environ,env,clear=True),patch.object(m.op,"utc",return_value=self.now),patch.object(m.subprocess,"check_output",return_value=json.dumps(self.runs)),patch.object(m.urllib.request,"build_opener",return_value=opener),patch.object(m.time,"sleep"),patch.object(p,"invoke",side_effect=fixture):
                    rc=m.run(Path(d),out,self.pre);s=p.read(out/"summary.json")
                    self.assertEqual(opener.open.call_count,1)
                    if scenario=="ok":
                        self.assertEqual(rc,0);self.assertEqual(s["completed"],4)
                        self.assertEqual(s["new_usage"]["http_attempts"],4);self.assertTrue(s["new_usage"]["usage_complete"])
                        self.assertEqual(s["new_usage"]["known_total_tokens_lower_bound"],60)
                    else:
                        self.assertEqual(rc,1);self.assertEqual(s["status"],"HOLD")
                        self.assertEqual(len(invoked),0 if scenario=="wrong_revision" else 1)
                        if scenario=="503":
                            self.assertFalse(s["new_usage"]["usage_complete"])
                            self.assertEqual(s["new_usage"]["http_attempts"],1)
                            self.assertEqual(s["new_usage"]["responses_with_known_usage"],0)

if __name__=="__main__":unittest.main()
