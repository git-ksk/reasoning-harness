import copy,datetime as dt,hashlib,json,tempfile,unittest
from pathlib import Path
from unittest.mock import MagicMock,patch
import schema_diagnostic as m

def claim(cid,statement,state,proposition,evidence):
    return dict(id=cid,statement=statement,proposed_state=state,proposition=proposition,evidence_ids=evidence)

def fact(key,value,evidence):
    return claim(key,key,"known",dict(key=key,value=value),[evidence])

def claims(name):
    left=fact("left.value","0","initial-left")
    if name=="structured":return [left,fact("right.value","1","e1")]
    return [left,claim("relay","The relay is enabled.","supported",None,["e1"]),claim("unknown","Right value unavailable.","unknown",dict(key="right.value",value="1"),[])]

def response(name,complete=True):
    return dict(response=dict(model=m.MODEL,provider_attempts=1,finish_reason="completed" if complete else "incomplete",usage=dict(input_tokens=635,output_tokens=150,total_tokens=785),text=json.dumps(dict(claims=claims(name),inferences=[])) if complete else '{"claims":['))

class SchemaTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.q=m.plan()
    def setUp(self):
        self.now=dt.datetime(2026,12,5,tzinfo=dt.timezone.utc)
        self.proof={"head":"a"*40};op=m.prior.op
        self.env=dict(GITHUB_ACTIONS="true",GITHUB_EVENT_NAME="workflow_dispatch",GITHUB_REF="refs/heads/"+op.BRANCH,GITHUB_REF_NAME=op.BRANCH,GITHUB_REPOSITORY=op.REPO,GITHUB_RUN_ATTEMPT="1",GITHUB_SHA=self.proof["head"],ENGINE076_TARGET=m.TARGET,GITHUB_WORKFLOW_REF=op.REPO+"/"+op.WORKFLOW+"@refs/heads/"+op.BRANCH,GITHUB_RUN_ID="999")
        self.att=dict(approval=m.APPROVAL,head=self.proof["head"],plan_sha256=m.PLAN_SHA,model=m.MODEL,prior_run_ids=sorted(m.history_ids()),last_manifest=m.LAST_MANIFEST,prior_generation=39,prior_metadata=10,prior_known_total=24901,prior_unknown=5,credential_binding="unchanged_ci_fingerprint_47157903109",credential_metadata_unchanged=True,checked_utc=self.now.isoformat(),expires_utc=(self.now+dt.timedelta(minutes=59)).isoformat(),billing_enabled=False,billing_account_linked=False,pages_complete=True,monitoring_window_hours=25,free_requests_per_day=500,free_requests_per_minute=15,free_input_tokens_per_minute=250000,observed_all_api_requests=73)
        common=dict(run_attempt=1,event="workflow_dispatch",head_branch=op.BRANCH,path=op.WORKFLOW)
        self.history=dict(total_count=len(m.history_ids())+1,workflow_runs=[dict(common,id=k,head_sha=v[0],status="completed",conclusion=v[1]) for k,v in m.history_ids().items()]+[dict(common,id=999,head_sha=self.proof["head"],status="in_progress")])
    def test_exact_schema_only(self):
        old=m.old.requests()["seed-only"];old["random_seed"]=86102
        q=copy.deepcopy(self.q["structured"])
        self.assertNotEqual(q["output_format"]["schema"],old["output_format"]["schema"])
        q["output_format"]["schema"]=old["output_format"]["schema"]
        self.assertEqual(q,old)
        for name,r in self.q.items():
            self.assertEqual(r["system"],old["system"]);self.assertEqual(r["random_seed"],86102)
            self.assertEqual(r["max_tokens"],1024)
            defs=r["output_format"]["schema"]["$defs"]
            for branch in ("DirectBoundClaim","UnboundClaim","UncertainTypedClaim"):
                self.assertEqual(set(defs[branch]["required"]),{"id","statement","proposed_state","proposition","evidence_ids"})
            self.assertEqual(defs["UnboundClaim"]["properties"]["proposition"],{"type":"null"})
            self.assertIn("unknown",defs["UncertainTypedClaim"]["properties"]["proposed_state"]["enum"])
            self.assertNotIn("minItems",defs["UncertainTypedClaim"]["properties"]["evidence_ids"])
            self.assertEqual(defs["DirectBoundClaim"]["properties"]["evidence_ids"]["minItems"],1)
            self.assertEqual(defs["DirectBoundClaim"]["properties"]["proposition"]["properties"]["value"],{"type":"string"})
    def test_contract_controls(self):
        for name in m.ORDER:
            self.assertTrue(m.score(name,response(name))["success"])
            self.assertFalse(m.score(name,response(name,False))["success"])
            for mutation in ("missing","long","wrong_value","wrong_id","duplicate","extra","state","inference"):
                with self.subTest(name=name,mutation=mutation):
                    r=response(name);o=json.loads(r["response"]["text"]);a=o["claims"][0]
                    if mutation=="missing":a.pop("evidence_ids")
                    elif mutation=="long":a["statement"]="x"*257
                    elif mutation=="wrong_value":a["proposition"]["value"]="2"
                    elif mutation=="wrong_id":a["evidence_ids"]=["e1"]
                    elif mutation=="duplicate":o["claims"].append(copy.deepcopy(a))
                    elif mutation=="extra":a["authority"]="verified"
                    elif mutation=="state":a["proposed_state"]="unknown"
                    else:o["inferences"]=[{"id":"fabricated"}]
                    r["response"]["text"]=json.dumps(o)
                    self.assertFalse(m.score(name,r)["success"])
        for mutation in ("no_unknown","invented_right","unknown_evidence","text_reversal","text_extra"):
            r=response("mixed");o=json.loads(r["response"]["text"])
            if mutation=="no_unknown":o["claims"].pop()
            elif mutation=="invented_right":o["claims"][-1]["proposed_state"]="known"
            elif mutation=="unknown_evidence":o["claims"][-1]["evidence_ids"]=["e1"]
            elif mutation=="text_reversal":o["claims"][1]["statement"]="The relay is not enabled."
            else:o["claims"][1]["statement"]="The relay is enabled and right.value is 1."
            r["response"]["text"]=json.dumps(o);self.assertFalse(m.score("mixed",r)["success"])
        r=response("structured");r["response"]["text"]='{"claims":[],"claims":[]}'
        self.assertFalse(m.score("structured",r)["valid_json"])
    def test_admission_history(self):
        m.admit(self.env,self.att,self.proof,self.now);m.history(self.env,self.history)
        for k,v in (("approval",m.old.APPROVAL),("last_manifest","bad"),("prior_generation",37),("prior_unknown",4),("billing_enabled",True),("observed_all_api_requests",398)):
            with self.assertRaises(ValueError):m.admit(self.env,dict(self.att,**{k:v}),self.proof,self.now)
        with self.assertRaises(ValueError):m.history(self.env,dict(self.history,total_count=1))
    def test_dispatch(self):
        for scenario in ("pass","content_fail","503","metadata","no_approval"):
            with self.subTest(scenario=scenario),tempfile.TemporaryDirectory() as d:
                out=Path(d)/"live";key="fixture-only";env=dict(self.env,GEMINI_API_KEY=key,ENGINE620_GEMINI_KEY_SHA256=hashlib.sha256(key.encode()).hexdigest())
                if scenario!="no_approval":env["ENGINE076_OPERATION_L3_ADMISSION_JSON"]=json.dumps(self.att)
                resp=MagicMock();resp.status=200;resp.geturl.return_value="https://generativelanguage.googleapis.com/v1beta/models/"+m.MODEL
                resp.read.return_value=json.dumps(dict(name="models/"+m.MODEL,version="wrong" if scenario=="metadata" else m.REVISION)).encode()
                opener=MagicMock();opener.open.return_value.__enter__.return_value=resp;calls=[]
                def invoke(pair,out,name,q,key):
                    calls.append(name);slot=out/name;slot.mkdir()
                    status=503 if scenario=="503" else 200
                    (slot/"http.jsonl").write_text("".join(json.dumps(dict(event=e,call_id="x",attempt=1,model=m.MODEL,status_code=status))+"\n" for e in ("attempt_start","http_headers","http_response")))
                    return response(name,scenario!="content_fail")
                with patch.object(m.old,"build_context",return_value=self.proof),patch.dict(m.os.environ,env,clear=True),patch.object(m.prior.op,"utc",return_value=self.now),patch.object(m.subprocess,"check_output",return_value=json.dumps(self.history)),patch.object(m.urllib.request,"build_opener",return_value=opener),patch.object(m.time,"sleep"),patch.object(m,"invoke",side_effect=invoke):
                    pre=dict(proof=self.proof,status="PASS",provider_calls=0)
                    if scenario=="no_approval":
                        with self.assertRaises(ValueError):m.run(Path(d),out,pre)
                        opener.open.assert_not_called();continue
                    rc=m.run(Path(d),out,pre);s=m.p.read(out/"summary.json")
                    self.assertFalse(s["release_credit"])
                    self.assertEqual(len(calls),{"pass":2,"content_fail":2,"503":1,"metadata":0}[scenario])
                    self.assertEqual(rc,int(scenario in ("503","metadata")))
if __name__=="__main__":unittest.main()
