import json
import unittest
from unittest.mock import patch
import measure as m

def envelope(i=50,o=10,n=1,calls=1,**kw):
    result=dict(usage={"run":{"input_tokens":i,"output_tokens":o,"total_tokens":i+o,
        "model_calls":calls,"provider_attempts":n,"tracked_from_session_start":True},
        "budget":m.CAPS}, finalization={"text":"synthetic","status":"qualified_partial_answer"})
    result.update(kw)
    return json.dumps({"schema_version":"reason-cli-output-v1","command":"ask","result":result}).encode()

def events(call="x",status=200,attempt=1,model=m.MODEL):
    return [dict(schema_version="reason-google-attempt-telemetry-v1",model=model,call_id=call,attempt=attempt,event=event,
                 **({"status_code":status} if event!="attempt_start" else {}))
            for event in ("attempt_start","http_headers","http_response")]

def raw(rows):return b"".join(json.dumps(r).encode()+b"\n" for r in rows)

class ExactRelease(unittest.TestCase):
    def test_accepts_only_measured_single_attempt(self):
        obs={}
        m.terminal_observation(envelope(),raw(events()),0,obs)
        self.assertEqual(obs["status"],"complete")
        self.assertEqual(obs["telemetry"]["actual_total_tokens"],60)
        self.assertEqual(obs["telemetry"]["retries"],0)
        m.terminal_observation(envelope(n=2),raw(events()+events("y")),0,{})
    def test_rejects_http_errors_retries_duplicates_and_missing(self):
        for rows in [events(status=400),events(status=429),events(status=503),events(attempt=2),
                     events(model="other"),events()[:-1],events()+events(),[],events()+[dict(event="retry_scheduled")]]:
            with self.subTest(rows=rows),self.assertRaises(ValueError):
                m.terminal_observation(envelope(),raw(rows),0,{})
    def test_rejects_usage_overrun_and_unknown(self):
        for arg in [dict(i=32192),dict(o=8193),dict(calls=13),dict(n=2)]:
            with self.assertRaises(ValueError):m.terminal_observation(envelope(**arg),raw(events()),0,{})
        d=json.loads(envelope());d["result"]["usage"]["run"]["total_tokens"]=None
        with self.assertRaises(ValueError):m.terminal_observation(json.dumps(d).encode(),raw(events()),0,{})
        d=json.loads(envelope());d["result"]["usage"]["token_accounting"]="reported_plus_conservative_reservations_v1"
        with self.assertRaises(ValueError):m.terminal_observation(json.dumps(d).encode(),raw(events()),0,{})
    def test_candidate_scope(self):
        self.assertEqual(m.SLOTS,{f"{i:02}-candidate" for i in range(24)}-{"10-candidate","19-candidate"})
        self.assertEqual(m.ARMS["candidate"],"e9233e32c27e1e35896e5a0d08c416ee9b2b9f75")
        self.assertIsNone(m.COMMON_PATCH_SHA)
        self.assertEqual(m.POLICY["max_retries_per_http_logical_request"],0)
        self.assertEqual(m.SEALED_TERMINAL,m.TERMINAL)
    def test_no_billing_key_mismatch_network(self):
        with patch.dict(m.os.environ,{"ENGINE620_GEMINI_KEY_SHA256":"a"*64}),patch.object(m.urllib.request,"build_opener") as op:
            with self.assertRaisesRegex(ValueError,"billing_project_key_mismatch"):m.billing("wrong")
            op.assert_not_called()
    def test_prior_remainder_required(self):
        h="36e01c8a81dd8cea262648ff3b8357d616f54ba7"
        c="05da1766cdfc6699d94b85bd1ef1155ef66e2077239f5f022113fc471ce6d789"
        _,cp,sp,_=m.names(c)
        slots={f"{i:02}-candidate" for i in range(24)}-m.R4_FOCUS_SLOTS
        claims={cp+x:h for x in slots};seals={sp+x+"-fake":h for x in slots}
        run={"status":"completed","conclusion":"success","head_sha":h,"run_attempt":1}
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]),patch.object(m,"matching",side_effect=[claims,seals,{},{}]),patch.object(m,"verify_seal") as verify:
            m.verify_completed_r4_remainder()
            self.assertEqual(verify.call_count,12)
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]),patch.object(m,"matching",side_effect=[claims,{},seals,{}]):
            with self.assertRaisesRegex(ValueError,"r4_remainder_seal_inventory"):m.verify_completed_r4_remainder()

    def test_integrated_release_full_inventory_required(self):
        c="19b0177b65cbdae1165177ab34070da0180b52f9ec10d14c9ad5d67823f302e5"
        h="82d6d03f20256d2ce4b0f5c94bc862be7849f8e3"
        _,cp,sp,_=m.names(c)
        slots={f"{i:02}-candidate" for i in range(24)}
        claims={cp+x:h for x in slots};seals={sp+x+"-fake":h for x in slots}
        run={"status":"completed","conclusion":"success","head_sha":h,"run_attempt":1}
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]),patch.object(m,"matching",side_effect=[claims,seals,{},{}]),patch.object(m,"verify_seal") as verify:
            m.verify_completed_integrated_release()
            self.assertEqual(verify.call_count,24)
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]),patch.object(m,"matching",side_effect=[claims,{},seals,{}]):
            with self.assertRaisesRegex(ValueError,"integrated_release_seal_inventory"):
                m.verify_completed_integrated_release()

    def test_r5_focus_complete_disjoint_inventory_required(self):
        c="9c0c738887e964ee613ee9dba22a857a4ec9cbb08fb45de107c70635439830b2"
        h="3dea929d79dbd21f424a0a7660b0edf1f9c0ac12"
        _,cp,sp,_=m.names(c)
        slots={"10-candidate","19-candidate"}
        claims={cp+x:h for x in slots};seals={sp+x+"-fake":h for x in slots}
        run={"status":"completed","conclusion":"success","head_sha":h,"run_attempt":1}
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]),patch.object(m,"matching",side_effect=[claims,seals,{},{}]),patch.object(m,"verify_seal") as verify:
            m.verify_completed_r5_focus()
            self.assertEqual(verify.call_count,2)
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]),patch.object(m,"matching",side_effect=[claims,{},seals,{}]):
            with self.assertRaisesRegex(ValueError,"r5_focus_seal_inventory"):
                m.verify_completed_r5_focus()

if __name__=="__main__":unittest.main()
