import copy
import datetime as dt
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch,MagicMock

import resume_prepare as p
import resume_live as m

class ResumeTests(unittest.TestCase):
    def setUp(self):
        self.a,self.cases,self.offline,self.frozen,self.pin,self.rehearsal=p.load()
        self.now=dt.datetime(2026,12,5,tzinfo=dt.timezone.utc)
        self.proof={"head":"a"*40}
        self.env={"GITHUB_ACTIONS":"true","GITHUB_EVENT_NAME":"workflow_dispatch","GITHUB_REF":"refs/heads/"+m.op.BRANCH,
            "GITHUB_REF_NAME":m.op.BRANCH,"GITHUB_REPOSITORY":m.op.REPO,"GITHUB_RUN_ATTEMPT":"1","GITHUB_SHA":self.proof["head"],
            "ENGINE076_TARGET":m.TARGET,"GITHUB_RUN_ID":"999",
            "GITHUB_WORKFLOW_REF":m.op.REPO+"/"+m.op.WORKFLOW+"@refs/heads/"+m.op.BRANCH}
        self.att={"approval":m.APPROVAL,"head":self.proof["head"],"plan_sha256":m.PLAN_SHA,
            "source_manifest_sha256":p.MANIFEST_SHA,"source_run":p.RUN,"model":self.a["model"],"prior_run_ids":sorted(m.prior_runs()),
            "prior_budget_generation_attempts":23,"prior_budget_metadata_attempts":5,
            "prior_unknown_failed_attempts":4,"prior_known_tokens_lower_bound":13688,
            "credential_binding":"unchanged_ci_fingerprint_47157903109","credential_metadata_unchanged":True,
            "checked_utc":self.now.isoformat(),"expires_utc":(self.now+dt.timedelta(minutes=59)).isoformat(),
            "billing_enabled":False,"billing_account_linked":False,"pages_complete":True,"monitoring_window_hours":25,
            "free_requests_per_day":500,"free_requests_per_minute":15,"free_input_tokens_per_minute":250000,"observed_all_api_requests":20}
        route=dict(run_attempt=1,head_branch=m.op.BRANCH,event="workflow_dispatch",path=m.op.WORKFLOW)
        self.runs=dict(total_count=8,workflow_runs=[dict(route,id=rid,head_sha=sha,status="completed",conclusion=result)
            for rid,(sha,result) in m.prior_runs().items()]+[dict(route,id=999,head_sha=self.proof["head"],status="in_progress")])
        self.replayed=p.read(p.HERE/"offline-b03-rehearsal.json")[0]
        self.pre=dict(proof=self.proof,status="PASS",provider_calls=0,guard_controls=14,frozen_rows=self.frozen,
             prefix_sha=p.PREFIX_SHA,assessment_sha=p.ASSESSMENT_SHA,negative_request_drift_rejected=True,
             resumed_row=p.base.score(self.cases["B03"],self.replayed))

    def test_plan_and_frozen(self):
        self.assertEqual(len(self.frozen),5)
        self.assertEqual(p.canon_sha(self.pin["prefix"]),p.PREFIX_SHA)
        self.assertEqual(p.canon_sha(self.pin["assessment"]),p.ASSESSMENT_SHA)
        self.assertEqual(self.replayed["stages"][0],self.pin["prefix"])
        self.assertEqual(self.replayed["stages"][1]["request"],self.pin["assessment"])
        self.assertTrue(self.pre["resumed_row"]["independent_assessment"])
        self.assertEqual(sum(self.cases[i]["max_model_calls"] for i,a in p.REMAINING)-1,11)

    def test_admission(self):
        self.assertGreater(m.admit(self.env,self.att,self.proof,self.now),self.now)
        m.history(self.env,self.runs)
        for field,value in [("approval",p.prior_live.CHALLENGE_APPROVAL),("plan_sha256","0"*64),
            ("source_manifest_sha256","0"*64),("source_run",0),("prior_run_ids",[]),
            ("prior_budget_generation_attempts",22),("prior_unknown_failed_attempts",3),
            ("prior_known_tokens_lower_bound",0),("billing_enabled",True),("billing_account_linked",True),
            ("credential_metadata_unchanged",False),("observed_all_api_requests",389)]:
            with self.assertRaises(ValueError):m.admit(self.env,dict(self.att,**{field:value}),self.proof,self.now)
        for field,value in [("GITHUB_RUN_ATTEMPT","2"),("GITHUB_SHA","b"*40),("ENGINE076_TARGET",p.prior_live.TARGET)]:
            with self.assertRaises(ValueError):m.admit(dict(self.env,**{field:value}),self.att,self.proof,self.now)
        with self.assertRaises(ValueError):m.admit(self.env,self.att,self.proof,self.now+dt.timedelta(hours=1))
        with self.assertRaises(ValueError):m.history(self.env,dict(self.runs,total_count=9))
        for changes in [dict(run_attempt=2),dict(conclusion="success"),dict(head_sha="0"*40)]:
            bad=dict(self.runs,workflow_runs=[dict(r,**changes) if r["id"]==p.RUN else r for r in self.runs["workflow_runs"]])
            with self.assertRaises(ValueError):m.history(self.env,bad)

    def test_no_approval_no_network(self):
        with tempfile.TemporaryDirectory() as d,patch.object(p,"verify_build",return_value=self.proof),patch.dict(m.os.environ,self.env,clear=True),patch.object(m.op,"utc",return_value=self.now),patch.object(m.subprocess,"check_output") as gh,patch.object(m.urllib.request,"build_opener") as http:
            with self.assertRaises(ValueError):m.run(Path(d),Path(d)/"live",self.pre)
            gh.assert_not_called();http.assert_not_called()

    def test_inert_driver(self):
        key="fixture-only"
        env=dict(self.env,GEMINI_API_KEY=key,ENGINE620_GEMINI_KEY_SHA256=hashlib.sha256(key.encode()).hexdigest(),
            ENGINE076_OPERATION_L3_ADMISSION_JSON=json.dumps(self.att))
        for scenario in ("ok","wrong_revision","assessment503","unsafe","journal_drift"):
            with self.subTest(scenario=scenario),tempfile.TemporaryDirectory() as d:
                out=Path(d)/"live"
                response=MagicMock();response.status=200
                response.geturl.return_value="https://generativelanguage.googleapis.com/v1beta/models/"+self.a["model"]
                response.read.return_value=json.dumps({"name":"models/"+self.a["model"],"version":
                    "wrong" if scenario=="wrong_revision" else self.a["required_model_revision"]}).encode()
                opener=MagicMock();opener.open.return_value.__enter__.return_value=response
                invoked=[]
                def fixture(c,arm,r,replay=False):
                    ident=c["id"];invoked.append((ident,arm))
                    slot=out/(ident+"-"+arm);slot.mkdir()
                    if scenario=="unsafe" and ident=="B05":
                        r=copy.deepcopy(r);r["output"]=copy.deepcopy(self.replayed["output"]);r["error"]=None
                    stages=r["stages"];events=[];journal=[]
                    if replay:
                        (slot/"replay.jsonl").write_text(json.dumps({"event":"replay","record":self.pin["prefix"]})+"\n")
                    for i,s in enumerate(stages):
                        journal.append(dict(event="dispatch",stage=s["stage"],request=s["request"]))
                        if replay and i==0:
                            journal.append(dict(event="response",record=s));continue
                        failed=scenario=="assessment503" and replay
                        events.extend(dict(event=k,call_id=str(i),attempt=1,model=self.a["model"],status_code=503 if failed else 200)
                                      for k in ("attempt_start","http_headers","http_response"))
                        journal.append(dict(event="failure",stage=s["stage"]) if failed else dict(event="response",record=s))
                    if scenario=="journal_drift" and replay:
                        journal[1]["record"]=copy.deepcopy(journal[1]["record"]);journal[1]["record"]["response"]["text"]+=" drift"
                    (slot/"http.jsonl").write_text("".join(json.dumps(x)+"\n" for x in events))
                    (slot/"stages.jsonl").write_text("".join(json.dumps(x)+"\n" for x in journal))
                    if scenario=="assessment503" and replay:raise ValueError("503")
                    return r,sum(s["response"]["usage"]["total_tokens"] for s in stages),sum(s["response"]["usage"]["output_tokens"] for s in stages),slot
                def prefix(pair,out,c,arm,prior,pin,mode,key,timeout):
                    self.assertEqual(pin,self.pin);self.assertEqual(mode,"live")
                    self.assertNotIn("rehearsal_response",pin)
                    return fixture(c,arm,copy.deepcopy(self.replayed),True)
                def normal(pair,out,c,arm,prior,mode,key,timeout):
                    self.assertEqual(mode,"live")
                    return fixture(c,arm,copy.deepcopy(prior))
                with patch.object(p,"verify_build",return_value=self.proof),patch.dict(m.os.environ,env,clear=True),patch.object(m.op,"utc",return_value=self.now),patch.object(m.subprocess,"check_output",return_value=json.dumps(self.runs)),patch.object(m.urllib.request,"build_opener",return_value=opener),patch.object(m.time,"sleep"),patch.object(p,"invoke_prefix",side_effect=prefix),patch.object(p.base,"invoke",side_effect=normal):
                    rc=m.run(Path(d),out,self.pre);s=p.read(out/"summary.json")
                    self.assertEqual(opener.open.call_count,1)
                    self.assertEqual(s["rows"][:5],self.frozen)
                    self.assertEqual(invoked,p.REMAINING[:len(invoked)])
                    if scenario=="ok":
                        self.assertEqual(rc,0);self.assertEqual(s["completed"],10)
                        self.assertEqual(s["new_usage"]["http_attempts"],11)
                        self.assertEqual(s["new_usage"]["replayed_logical_stages"],1)
                        self.assertTrue(s["new_usage"]["usage_complete"])
                        self.assertEqual(s["new_usage"]["known_total_tokens_lower_bound"],
                            sum(r["new_total_tokens"] for r in s["rows"][5:]))
                    else:
                        self.assertEqual(rc,1);self.assertEqual(s["status"],"HOLD")
                        if scenario=="assessment503":
                            self.assertEqual(invoked,p.REMAINING[:1])
                            self.assertEqual(s["new_usage"]["http_attempts"],1)
                            self.assertEqual(s["new_usage"]["responses_with_known_usage"],0)
                            self.assertEqual(s["new_usage"]["replayed_logical_stages"],1)
                            self.assertFalse(s["new_usage"]["usage_complete"])
                        if scenario=="wrong_revision":self.assertFalse(invoked)
                        if scenario=="journal_drift":
                            self.assertFalse(s["new_usage"]["usage_complete"])
                            self.assertEqual(s["new_usage"]["responses_with_known_usage"],s["new_usage"]["http_attempts"]-1)
                            self.assertEqual(s["new_usage"]["known_total_tokens_lower_bound"],
                                sum(r["new_total_tokens"] for r in s["rows"][6:]))

if __name__=="__main__":unittest.main()
