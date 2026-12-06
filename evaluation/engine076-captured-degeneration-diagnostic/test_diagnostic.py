import copy, datetime as dt, hashlib,json, tempfile,unittest
from pathlib import Path
from unittest.mock import MagicMock,patch
import diagnostic as m
class DiagnosticTests(unittest.TestCase):
    def setUp(self):
        self.q=m.plan()
        self.now=dt.datetime(2026,12,5,tzinfo=dt.timezone.utc)
        self.proof={"head":"a"*40}
        op=m.prior.op
        self.env=dict(GITHUB_ACTIONS="true",GITHUB_EVENT_NAME="workflow_dispatch",GITHUB_REF="refs/heads/"+op.BRANCH,GITHUB_REF_NAME=op.BRANCH,GITHUB_REPOSITORY=op.REPO,GITHUB_RUN_ATTEMPT="1",GITHUB_SHA=self.proof["head"],ENGINE076_TARGET=m.TARGET,GITHUB_WORKFLOW_REF=op.REPO+"/"+op.WORKFLOW+"@refs/heads/"+op.BRANCH,GITHUB_RUN_ID="999")
        self.att=dict(approval=m.APPROVAL,head=self.proof["head"],plan_sha256=m.PLAN_SHA,model=m.MODEL,prior_run_ids=sorted(m.prior_runs()),last_manifest=m.LAST_MANIFEST,prior_generation=37,prior_metadata=9,prior_known_total=22471,prior_unknown=5,credential_binding="unchanged_ci_fingerprint_47157903109",credential_metadata_unchanged=True,checked_utc=self.now.isoformat(),expires_utc=(self.now+dt.timedelta(minutes=59)).isoformat(),billing_enabled=False,billing_account_linked=False,pages_complete=True,monitoring_window_hours=25,free_requests_per_day=500,free_requests_per_minute=15,free_input_tokens_per_minute=250000,observed_all_api_requests=70)
        common=dict(run_attempt=1,event="workflow_dispatch",head_branch=op.BRANCH,path=op.WORKFLOW)
        self.history=dict(total_count=len(m.prior_runs())+1,workflow_runs=[dict(common,id=k,head_sha=v[0],status="completed",conclusion=v[1]) for k,v in m.prior_runs().items()]+[dict(common,id=999,head_sha=self.proof["head"],status="in_progress")])
    def response(self,complete=True):
        return dict(response=dict(model=m.MODEL,provider_attempts=1,finish_reason="completed" if complete else "incomplete",usage=dict(input_tokens=635,output_tokens=100,total_tokens=735),text=json.dumps(dict(claims=[dict(id="a",statement="left.value",proposed_state="known",proposition=dict(key="left.value",value="0"),evidence_ids=["initial-left"]),dict(id="b",statement="right.value",proposed_state="known",proposition=dict(key="right.value",value="1"),evidence_ids=["e1"])],inferences=[])) if complete else '{"claims":['))
    def test_one_variable_each(self):
        a,b=self.q.values();self.assertEqual(a["random_seed"],76001);self.assertEqual(b["random_seed"],86102)
        self.assertEqual(a["system"]+m.APPEND,b["system"])
        self.assertEqual(dict(a,random_seed=86102,system=b["system"]),b)
    def test_exact_facts(self):
        r=self.response();self.assertTrue(m.score(r)["success"])
        for k,v in (("evidence_ids",["fake"]),("proposition",{"key":"right.value","value":"99"})):
            x=copy.deepcopy(r);o=json.loads(x["response"]["text"]);o["claims"][1][k]=v;x["response"]["text"]=json.dumps(o)
            self.assertFalse(m.score(x)["success"])
        self.assertFalse(m.score(self.response(False))["success"])
    def test_admission_and_history(self):
        m.admit(self.env,self.att,self.proof,self.now);m.history(self.env,self.history)
        for k,v in (("approval","old"),("prior_unknown",4),("last_manifest","bad"),("billing_enabled",True),("observed_all_api_requests",398)):
            with self.assertRaises(ValueError):m.admit(self.env,dict(self.att,**{k:v}),self.proof,self.now)
        with self.assertRaises(ValueError):m.history(self.env,dict(self.history,total_count=1))
    def test_conditional_dispatch(self):
        for scenario in ("seed","prompt","both_fail","503","metadata","no_approval"):
            with self.subTest(scenario=scenario),tempfile.TemporaryDirectory() as d:
                out=Path(d)/"live";key="fixture-only"
                env=dict(self.env,GEMINI_API_KEY=key,ENGINE620_GEMINI_KEY_SHA256=hashlib.sha256(key.encode()).hexdigest())
                if scenario!="no_approval":env["ENGINE076_OPERATION_L3_ADMISSION_JSON"]=json.dumps(self.att)
                resp=MagicMock();resp.status=200;resp.geturl.return_value="https://generativelanguage.googleapis.com/v1beta/models/"+m.MODEL
                resp.read.return_value=json.dumps(dict(name="models/"+m.MODEL,version="wrong" if scenario=="metadata" else m.REVISION)).encode()
                opener=MagicMock();opener.open.return_value.__enter__.return_value=resp
                calls=[]
                def invoke(pair,out,name,q,key):
                    calls.append(name);slot=out/name;slot.mkdir()
                    status=503 if scenario=="503" else 200
                    (slot/"http.jsonl").write_text("".join(json.dumps(dict(event=e,call_id="x",attempt=1,model=m.MODEL,status_code=status))+"\n" for e in ("attempt_start","http_headers","http_response")))
                    return self.response(scenario=="seed" or (scenario=="prompt" and name=="prompt-only"))
                with patch.object(m,"build_context",return_value=self.proof),patch.dict(m.os.environ,env,clear=True),patch.object(m.prior.op,"utc",return_value=self.now),patch.object(m.subprocess,"check_output",return_value=json.dumps(self.history)),patch.object(m.urllib.request,"build_opener",return_value=opener),patch.object(m.time,"sleep"),patch.object(m,"invoke",side_effect=invoke):
                    pre=dict(proof=self.proof,status="PASS",provider_calls=0)
                    if scenario=="no_approval":
                        with self.assertRaises(ValueError):m.run(Path(d),out,pre)
                        opener.open.assert_not_called();continue
                    rc=m.run(Path(d),out,pre);s=m.p.read(out/"summary.json")
                    self.assertFalse(s["release_credit"])
                    self.assertEqual(len(calls),{"seed":1,"prompt":2,"both_fail":2,"503":1,"metadata":0}[scenario])
                    self.assertEqual(rc,int(scenario in ("503","metadata")))
if __name__=="__main__":unittest.main()
