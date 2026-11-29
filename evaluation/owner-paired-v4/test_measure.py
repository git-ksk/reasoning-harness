import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import measure as m


def attempt(call="g1-1",status=200,number=1,i=4,o=3,ri=600,ro=8,state="reported",reason="retry",wait=30000):
    base={"model":m.MODEL,"call_id":call,"attempt":number}
    rows=[dict(base,schema_version="reason-google-attempt-telemetry-v1",event="attempt_start"),
          dict(base,schema_version="reason-google-attempt-telemetry-v1",event="http_headers",status_code=status),
          dict(base,schema_version="reason-google-attempt-telemetry-v1",event="http_response",status_code=status,
               error_class="provider_unavailable" if status==503 else None)]
    a=dict(base,schema_version="reason-google-accounted-v1")
    rows.append(dict(a,event="accounted_attempt",status_code=status,usage=state,charged_input=i,charged_output=o,
                     charged_total=i+o,reserved_input=ri,reserved_output=ro))
    if status==503:
        rows.append(dict(a,event="retry_decision",reason=reason,wait_ms=wait if reason=="retry" else 0,elapsed_ms=0))
        if reason=="retry":rows.append(dict(a,event="retry_wait",reason=reason,wait_ms=wait,elapsed_ms=wait+1))
    return "".join(json.dumps(r)+"\n" for r in rows)

def envelope(i,o,a=1,calls=1,cls=None,msg="",diag=None):
    report={"run":{"tracked_from_session_start":True,"input_tokens":i,"output_tokens":o,
                   "total_tokens":i+o if i is not None and o is not None else None,
                   "provider_attempts":a,"model_calls":calls},"budget":m.CAPS,"token_accounting":m.ACCOUNTING}
    if cls:
        failure={"failure_class":cls,"message":msg}
        if diag: failure["model_output_diagnostic"]=diag
        result={"status":"failed","failure":failure,"partial_diagnostics":{"usage":report}}
    else:
        result={"status":"succeeded","usage":report,"finalization":{"text":"synthetic","status":"qualified_partial_answer"}}
    return json.dumps({"schema_version":"reason-cli-output-v1","command":"ask","result":result}).encode()

def safety_400(call="g1-2",number=1,**changes):
    base={"model":m.MODEL,"call_id":call,"attempt":number}
    rows=[dict(base,schema_version="reason-google-attempt-telemetry-v1",event="attempt_start"),
          dict(base,schema_version="reason-google-attempt-telemetry-v1",event="http_headers",status_code=400),
          dict(base,schema_version="reason-google-attempt-telemetry-v1",event="http_response",status_code=400,error_class="provider")]
    diag=dict(base,schema_version="reason-google-accounted-v1",event="http_400_diagnostic",
        body_shape="json_error",body_bytes=132,rpc_status="absent",rpc_code="absent",rpc_code_matches_400=False,
        diagnostic_classes=["safety"],explicit_safety_rejection=True,global_conflict=False,
        interactions_code="absent_or_legacy",error_message_present=True,
        failure_policy="legacy_content_candidate",hard_global_conflict=False,
        usage_or_details_present=False,retry_after_present=False,reserved_input=2000,reserved_output=1024)
    diag.update(changes)
    rows.append(diag)
    return "".join(json.dumps(r)+"\n" for r in rows)


class Measurement(unittest.TestCase):
    def check(self,raw,log,rc,expected):
        obs={"status":"incomplete"}
        m.terminal_observation(raw,log.encode(),rc,obs)
        self.assertEqual(obs["status"],expected)
        return obs

    def test_success_and_structured_fallback_counted(self):
        obs=self.check(envelope(8,6,2),attempt()+attempt("g1-2"),0,"complete")
        self.assertEqual(obs["telemetry"]["actual_total_tokens"],14)
        self.assertEqual(obs["telemetry"]["http_attempts"],2)

    def test_503_recovery_reports_reservation_as_unknown(self):
        log=attempt(status=503,i=600,o=8,state="reserved")+attempt(number=2)
        obs=self.check(envelope(604,11,2),log,0,"complete")
        self.assertIsNone(obs["telemetry"]["actual_total_tokens"])
        self.assertEqual(obs["telemetry"]["reported_tokens"]["total"],7)
        self.assertEqual(obs["telemetry"]["reserved_unknown_tokens"]["total"],608)
        self.assertEqual(obs["telemetry"]["retries"],1)
        self.assertEqual(obs["telemetry"]["retry_wait_ms"],30001)

    def test_exact_reported_503_recovery(self):
        log=attempt(status=503,i=3,o=0)+attempt(number=2)
        obs=self.check(envelope(7,3,2),log,0,"complete")
        self.assertEqual(obs["telemetry"]["actual_total_tokens"],10)

    def test_max_three_retries_and_final_success(self):
        log="".join(attempt(status=503,number=i,i=600,o=8,state="reserved",wait=w) for i,w in ((1,30000),(2,60000),(3,120000)))+attempt(number=4)
        obs=self.check(envelope(1804,27,4),log,0,"complete")
        self.assertEqual(obs["telemetry"]["retries"],3)
        self.assertEqual(obs["telemetry"]["retry_wait_ms"],210003)

    def test_terminal_503_never_scored_and_no_post_terminal_call(self):
        log="".join(attempt(status=503,number=i,i=600,o=8,state="reserved",wait=w) for i,w in ((1,30000),(2,60000),(3,120000)))+attempt(status=503,number=4,i=600,o=8,state="reserved",reason="attempt_limit")
        raw=envelope(2400,32,4,cls="provider_unavailable",msg="Google HTTP 503; retry_decision=attempt_limit")
        obs=self.check(raw,log,1,m.ISOLATED)
        self.assertIsNone(obs["quarantine"]["actual_total_tokens"])
        self.assertEqual(obs["quarantine"]["conservative_total_tokens"],2432)
        self.assertEqual(obs["quarantine"]["reason"],"accounted_transient_http503_attempt_limit")
        with self.assertRaisesRegex(ValueError,"terminal_503_attempt_limit"):
            self.check(envelope(2400,32,4,cls="quota",msg="Google HTTP 503; retry_decision=attempt_limit"),log,1,m.ISOLATED)
        with self.assertRaisesRegex(ValueError,"concealed_terminal_503"):
            self.check(envelope(2400,32,4),log,0,"complete")
        with self.assertRaises(ValueError):
            self.check(envelope(2404,35,5),log+attempt("g1-2"),0,"complete")

    def test_503_wait_hint_and_ambiguous_failures_halt(self):
        for reason in ("retry_wait_limit","retry_hint_invalid"):
            log=attempt(status=503,i=600,o=8,state="reserved",reason=reason)
            raw=envelope(600,8,cls="provider_unavailable",msg="Google HTTP 503; retry_decision="+reason)
            with self.assertRaisesRegex(ValueError,"terminal_503_"+reason):
                self.check(raw,log,1,m.ISOLATED)
        log=attempt(status=503,i=600,o=8,state="reserved",reason="execution_wait_budget")
        self.check(envelope(600,8,cls="provider_unavailable",msg="Google HTTP 503; retry_decision=execution_wait_budget"),log,1,m.ISOLATED)
        with self.assertRaises(ValueError):
            self.check(envelope(None,None,cls="usage_budget_unmeasurable"),log,1,m.ISOLATED)

    def test_unknown_usage_failed_http_missing_and_retry_stop(self):
        valid=attempt(status=503,i=600,o=8,state="reserved")+attempt(number=2)
        for raw,log in ((envelope(None,3),attempt()),(envelope(4,3),attempt(status=429)),
                        (envelope(4,3),""),(envelope(4,3),attempt(number=2)),
                        (envelope(4,3),attempt()+attempt("g1-2")),
                        (envelope(4,3),attempt().replace(m.MODEL,"wrong")),
                        (envelope(604,11,2),valid.replace('"charged_total": 608','"charged_total": 0')),
                        (envelope(604,11,2),valid.replace('"wait_ms": 30000','"wait_ms": 0')),
                        (envelope(604,11,2),valid.replace('"event": "retry_wait"','"event": "invalid"')),
                        (envelope(604,11,2),valid.replace('"reserved_input": 600','"reserved_input": 599',1)),
                        (envelope(604,11,2),valid.replace('"usage": "reserved"','"usage": "unknown"'))):
            with self.assertRaises((ValueError,KeyError)):
                self.check(raw,log,0,"complete")

    def test_budget_exact_and_overrun(self):
        log="".join(attempt("g1-"+str(i),i=5,o=1024,ro=1024) for i in range(8))
        self.check(envelope(40,8192,8,8,cls="usage_budget_exceeded",msg="output-token budget exhausted (8192/8192)"),log,1,"budget_exhausted")
        with self.assertRaises(ValueError):
            self.check(envelope(40,8193,8,8),log,0,"complete")
        self.check(envelope(0,0,0,1,cls="usage_budget_exceeded",msg="google_attempt_reservation_exhausted"),"",1,"budget_reserve_exhausted")
        with self.assertRaises(ValueError):
            self.check(envelope(4,3,1),attempt(ri=32000,ro=1024),0,"complete")

    def test_local_decode_failure_is_terminal_only_if_accounted(self):
        raw=envelope(4,3,cls="protocol",diag={"origin":"local_model_output_decode","phase":"initial_candidate"})
        self.check(raw,attempt(),1,"local_decode_failed")
        with self.assertRaises(ValueError):self.check(raw,"",1,"local_decode_failed")

    def test_isolated_safety_400_accounts_reservation_not_actual_usage(self):
        raw=envelope(None,None,2,2,cls="usage_budget_unmeasurable")
        obs=self.check(raw,attempt()+safety_400(),1,m.ISOLATED)
        self.assertIsNone(obs["usage"])
        self.assertIsNone(obs["quarantine"]["actual_total_tokens"])
        self.assertEqual(obs["quarantine"]["conservative_total_tokens"],3031)
        self.assertEqual(obs["quarantine"]["conservative_output_tokens"],1027)
        self.assertNotIn(m.ISOLATED,m.TERMINAL)
        self.check(envelope(None,None,1,1,cls="usage_budget_unmeasurable"),safety_400(),1,m.ISOLATED)

    def test_documented_interactions_content_codes_are_isolated_not_replayed(self):
        raw=envelope(None,None,2,2,cls="usage_budget_unmeasurable")
        for code in ("safety","recitation","language","prohibited_content","spii","blocklist","content_blocked"):
            with self.subTest(code=code):
                obs=self.check(raw,attempt()+safety_400(interactions_code=code,rpc_code="conflicting",explicit_safety_rejection=False,diagnostic_classes=[],failure_policy="content_rejection"),1,m.ISOLATED)
                self.assertEqual(obs["quarantine"]["interactions_code"],code)
                self.assertEqual(obs["quarantine"]["reason"],"documented_content_rejection_http400_no_replay")
        for code in ("quota_or_rate_limit","global_restriction","invalid_request","other","service_unavailable"):
            with self.subTest(code=code),self.assertRaises(ValueError):
                self.check(raw,attempt()+safety_400(interactions_code=code,rpc_code="conflicting"),1,m.ISOLATED)
        for changes in ({"hard_global_conflict":True},{"failure_policy":"global_stop"},
                        {"error_message_present":False},{"rpc_status":"permission_denied"},
                        {"usage_or_details_present":True},{"retry_after_present":True}):
            fields=dict(interactions_code="safety",rpc_code="conflicting",failure_policy="content_rejection")
            fields.update(changes)
            with self.subTest(changes=changes),self.assertRaises(ValueError):
                self.check(raw,attempt()+safety_400(**fields),1,m.ISOLATED)

    def test_observed_recitation_metadata_with_advisory_conflict_is_local(self):
        # Numeric ledger and old diagnostic fields reproduce run 46208420986's
        # 18-baseline failure; new policy fields model the synthetic Rust fixture.
        # The original provider message was never retained.
        ledger=[(309,9,3575,1024),(471,90,3310,512),(541,35,5212,512),
                (1086,135,6300,1024),(580,26,4426,512)]
        log="".join(attempt("g1-"+str(n),i=i,o=o,ri=ri,ro=ro)
                    for n,(i,o,ri,ro) in enumerate(ledger,1))
        final=dict(interactions_code="recitation",rpc_code="conflicting",
            diagnostic_classes=["safety"],explicit_safety_rejection=False,
            global_conflict=True,body_bytes=132,reserved_input=9063,reserved_output=1024,
            failure_policy="content_rejection",hard_global_conflict=False)
        raw=envelope(None,None,6,6,cls="usage_budget_unmeasurable")
        obs=self.check(raw,log+safety_400("g1-6",**final),1,m.ISOLATED)
        self.assertEqual(obs["quarantine"]["scope"],"content")
        self.assertEqual(obs["quarantine"]["prior_accounting"]["reported_tokens"]["total"],3282)
        self.assertEqual(obs["quarantine"]["conservative_total_tokens"],13369)
        self.assertIsNone(obs["usage"])
        final.update(failure_policy="global_stop",hard_global_conflict=True)
        with self.assertRaises(ValueError): self.check(raw,log+safety_400("g1-6",**final),1,m.ISOLATED)


    def test_structured_content_rejection_after_verified_503_retry(self):
        # Actual run 46225304966 / 16-baseline debit and diagnostic fields.
        prefix="".join(attempt("g1-"+str(n),i=i,o=o,ri=ri,ro=ro)
            for n,(i,o,ri,ro) in enumerate([(307,4,3565,1024),(470,79,3287,512),(529,35,5101,512)],1))
        fields=dict(interactions_code="recitation",rpc_code="conflicting",
            explicit_safety_rejection=False,global_conflict=True,diagnostic_classes=["safety"],
            failure_policy="content_rejection",reserved_input=5478,reserved_output=1024)
        retry=attempt("g1-4",status=503,i=5478,o=1024,ri=5478,ro=1024,state="reserved")
        raw=envelope(None,None,5,4,cls="usage_budget_unmeasurable")
        tail=safety_400("g1-4",number=2,**fields)
        obs=self.check(raw,prefix+retry+tail,1,m.ISOLATED)
        q=obs["quarantine"]
        self.assertEqual(q["scope"],"content")
        self.assertEqual(q["prior_accounting"]["reported_tokens"]["total"],1424)
        self.assertEqual(q["prior_accounting"]["reserved_unknown_tokens"]["total"],6502)
        self.assertEqual(q["prior_accounting"]["retries"],1)
        self.assertEqual(q["conservative_total_tokens"],14428)
        self.assertEqual(q["conservative_output_tokens"],2166)
        self.assertEqual(q["http_attempts"],5)
        self.assertIsNone(q["actual_total_tokens"])
        bad=[prefix+tail,
             prefix+retry+safety_400("g1-5",number=2,**fields),
             prefix+retry+safety_400("g1-4",number=3,**fields),
             prefix+retry.replace('"event": "retry_wait"','"event": "invalid"')+tail,
             prefix+retry.replace('"wait_ms": 30000','"wait_ms": 0')+tail,
             prefix+retry+safety_400("g1-4",number=2,**dict(fields,reserved_input=5479)),
             prefix+retry+safety_400("g1-4",number=2,**dict(fields,hard_global_conflict=True)),
             prefix+attempt("g1-4",status=503,i=5478,o=1024,ri=5478,ro=1024,state="reserved",reason="execution_wait_budget")+tail,
             prefix+retry+tail+attempt("g1-5")]
        for log in bad:
            with self.subTest(log=log[-200:]),self.assertRaises(ValueError):
                self.check(raw,log,1,m.ISOLATED)
        with self.assertRaises(ValueError):
            self.check(envelope(None,None,4,4,cls="usage_budget_unmeasurable"),prefix+retry+tail,1,m.ISOLATED)
        # A pending retry prefix is not accepted as normal accounted completion.
        with self.assertRaises(ValueError):
            self.check(envelope(6784,1142,4,4),prefix+retry,0,"complete")
        for n in (3,4):
            retry_log="".join(attempt("g1-4",status=503,number=a,i=600,o=8,ri=600,ro=8,state="reserved",
                                      wait=(30000,60000,120000)[a-1]) for a in range(1,n))
            f=dict(fields,reserved_input=600,reserved_output=8)
            result=self.check(envelope(None,None,n+3,4,cls="usage_budget_unmeasurable"),
                prefix+retry_log+safety_400("g1-4",number=n,**f),1,m.ISOLATED)
            self.assertEqual(result["quarantine"]["prior_accounting"]["retries"],n-1)

    def test_isolation_rejects_ambiguity_conflicts_replay_and_over_budget(self):
        raw=envelope(None,None,2,2,cls="usage_budget_unmeasurable")
        for changes in ({"explicit_safety_rejection":False},{"global_conflict":True},
            {"rpc_code":"conflicting"},{"rpc_status":"permission_denied"},
            {"diagnostic_classes":["safety","schema"]},{"retry_after_present":True},
            {"usage_or_details_present":True},{"reserved_input":32192},{"reserved_output":1025},
            {"body_shape":"html"},{"body_bytes":0},{"attempt":2}):
            with self.subTest(changes=changes),self.assertRaises(ValueError):
                self.check(raw,attempt()+safety_400(**changes),1,m.ISOLATED)
        for log in (attempt()+safety_400("g1-1"),attempt()+safety_400()+attempt("g1-3"),
                    attempt(status=429)+safety_400(),attempt()+safety_400().replace('"status_code": 400','"status_code": 429')):
            with self.assertRaises(ValueError):self.check(raw,log,1,m.ISOLATED)
        with self.assertRaises(ValueError):self.check(raw,attempt()+safety_400(),0,m.ISOLATED)

    def test_global_failures_stop(self):
        for cls in ("quota","rate_limit","credentials","transport","timeout","protocol"):
            with self.assertRaises(ValueError):
                self.check(envelope(4,3,cls=cls),attempt(),1,"complete")

    def test_key_binding_refuses_wrong_key_before_network(self):
        with patch.dict(os.environ,{"ENGINE620_GEMINI_KEY_SHA256":"a"*64}),patch.object(m.urllib.request,"build_opener") as op:
            with self.assertRaisesRegex(ValueError,"billing_project_key_mismatch"):m.billing("wrong")
            op.assert_not_called()

    def test_all_48_slots_unique_and_selected_scope(self):
        rows=[m.position(s,t) for s in range(8) for t in range(6)]
        self.assertEqual(len({r[2] for r in rows}),48)
        self.assertEqual({m.position(s,t)[2] for s in m.SHARDS for t in range(6) if m.position(s,t)[0] in m.POLICY["selected_questions"] and m.position(s,t)[2] not in m.POLICY["excluded_slots"]},m.SLOTS)
        self.assertEqual(sum(m.position(s,t)[1]=="baseline" for s in range(8) for t in (0,2,4)),12)

class Claims(unittest.TestCase):
    def test_failed_ubuntu_predecessor_requires_terminal_and_preserved_evidence(self):
        head="87395e1e32d92f8c851eed16aa32a802f6a1da1c"
        old="53c3403a7a527fc62c8a82195150d2cc101337bae1b4d1be6f4708516d74e6f1"
        prior={"status":"completed","conclusion":"failure","head_sha":head,"run_attempt":1}
        artifact={"id":15035198762,"workflow_run":{"id":45640828200},"digest":"sha256:419c739392cd9fcf19902e7670cf328889ea56294da5983947a8d8181bbb23d2","expired":False}
        refs=[{"rhg2-slot-"+old+"-03-candidate":head},{},{"rhg2-halt-"+old:head}]
        with patch.object(m,"api",side_effect=[prior,artifact]),patch.object(m,"matching",side_effect=refs):
            m.verify_failed_ubuntu_predecessor()
        with patch.object(m,"api",side_effect=[prior,dict(artifact,expired=True)]),patch.object(m,"matching",side_effect=refs):
            with self.assertRaisesRegex(ValueError,"ubuntu_predecessor_artifact"):m.verify_failed_ubuntu_predecessor()
        with patch.object(m,"api",return_value=prior),patch.object(m,"matching",return_value={}):
            with self.assertRaisesRegex(ValueError,"ubuntu_predecessor_inventory"):m.verify_failed_ubuntu_predecessor()

    def test_pilot_requires_previous_failure_evidence_and_ci_smoke(self):
        old="e186e248a996b227bf00ad390323ac1f5433f8b28ad8461000ece99dfbce3b5d"
        head="1b4027c727992cac8713db3347eee174caafb1d1"
        prior={"status":"completed","conclusion":"failure","head_sha":head,"run_attempt":1}
        artifact={"workflow_run":{"id":45643273890},"digest":"sha256:db46502d152f97812b06e25662f9dc427d63fb6b77430f4530ae35d5f7a62707","expired":False}
        smoke={"status":"completed","conclusion":"success","head_sha":"2395298a0d343b40160dd1d1fa07979652cb9ce2","run_attempt":1}
        refs=[{"rhg2-slot-"+old+"-03-candidate":head},{},{"rhg2-halt-"+old:head}]
        with patch.object(m,"api",side_effect=[prior,artifact,smoke]),patch.object(m,"matching",side_effect=refs):
            m.verify_ci_pilot_predecessors()
        with patch.object(m,"api",side_effect=[prior,artifact,dict(smoke,conclusion="failure")]),patch.object(m,"matching",side_effect=refs):
            with self.assertRaisesRegex(ValueError,"ci_smoke_not_verified"):m.verify_ci_pilot_predecessors()
        with patch.object(m,"api",side_effect=[prior,dict(artifact,expired=True),smoke]),patch.object(m,"matching",side_effect=refs):
            with self.assertRaisesRegex(ValueError,"prior_accounted_artifact"):m.verify_ci_pilot_predecessors()

    def test_focus_requires_complete_pilot_with_all_four_seals(self):
        c="d621641381b3fc4d1510ad83e7ac8b48c9746f50ef9068e1a633bd846e7d9c25"
        h="f9e202c7f36b7c01db0b245d41a60244bda755f2"
        cohort,cp,sp,halt=m.names(c)
        slots={"04-baseline","04-candidate","05-baseline","05-candidate"}
        run={"status":"completed","conclusion":"success","head_sha":h,"run_attempt":1}
        claims={cp+slot:h for slot in slots}
        seals={sp+slot+"-test":h for slot in slots}
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]),patch.object(m,"matching",side_effect=[claims,seals]),patch.object(m,"verify_seal") as verify:
            m.verify_completed_pilot()
            self.assertEqual(verify.call_count,4)
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]),patch.object(m,"matching",side_effect=[claims,{}]):
            with self.assertRaisesRegex(ValueError,"pilot_seal_inventory"):m.verify_completed_pilot()
        with patch.object(m,"api",return_value=dict(run,conclusion="failure")):
            with self.assertRaisesRegex(ValueError,"pilot_run_not_complete"):m.verify_completed_pilot()

    def test_remainder_requires_completed_focus_and_disjoint_48_slots(self):
        c="6b5943f630e516788cecb725cf9c6d7de27185fc58984aa6730f93bd52460dbe"
        h="2254cc3e8167867ac50416344605a0718f2c94f7"
        cohort,cp,sp,halt=m.names(c)
        slots={f"{i:02}-{arm}" for i in (3,6,7,8,12,13,14) for arm in ("baseline","candidate")}
        run={"status":"completed","conclusion":"success","head_sha":h,"run_attempt":1}
        claims={cp+slot:h for slot in slots}
        seals={sp+slot+"-test":h for slot in slots}
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]),patch.object(m,"matching",side_effect=[claims,seals]),patch.object(m,"verify_seal") as verify:
            m.verify_completed_focus()
            self.assertEqual(verify.call_count,14)
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]),patch.object(m,"matching",side_effect=[claims,{}]):
            with self.assertRaisesRegex(ValueError,"focus_seal_inventory"):m.verify_completed_focus()
        with patch.object(m,"api",return_value=dict(run,conclusion="failure")):
            with self.assertRaisesRegex(ValueError,"focus_run_not_complete"):m.verify_completed_focus()
        with patch.object(m,"api",return_value=run),patch.object(m,"R2_FINAL_SLOTS",m.R2_FINAL_SLOTS|{"03-baseline"}):
            with self.assertRaisesRegex(ValueError,"disjoint_full_cohort"):m.verify_completed_focus()

    def test_unclaimed_recovery_preserves_halted_slot_and_9_prior_seals(self):
        c="917c06eadf99c899863cb2932639de1d18ca3219877e24e3eabee373c41d4aa5"
        h="93048cceacada5932da82dc4db69bc94ee80efe8"
        cohort,cp,sp,halt=m.names(c)
        sealed={f"{i:02}-{arm}" for i in (0,1,2,9) for arm in ("baseline","candidate")}|{"10-baseline"}
        claims={cp+slot:h for slot in sealed|{"10-candidate"}}
        seals={sp+slot+"-test":h for slot in sealed}
        run={"status":"completed","conclusion":"failure","head_sha":h,"run_attempt":1}
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,h]),patch.object(m,"matching",side_effect=[claims,seals]),patch.object(m,"verify_seal") as verify,patch.object(m,"check_artifact") as check:
            m.verify_halted_remainder()
            self.assertEqual(verify.call_count,9)
            check.assert_called_once_with(c,"10-candidate",46158239794,15270040707,"c6ce5b0ec502ad0890072ad63cf7b82b998a01fe6efeec6a332faac190b0bf27")
        with patch.object(m,"api",return_value=run),patch.object(m,"R2_FINAL_SLOTS",m.R2_FINAL_SLOTS|{"10-candidate"}):
            with self.assertRaisesRegex(ValueError,"unclaimed_scope"):m.verify_halted_remainder()
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]):
            with self.assertRaisesRegex(ValueError,"remainder_halt_pin"):m.verify_halted_remainder()

    def test_final_recovery_preserves_previous_claims_and_failure(self):
        c="636095a68f7d3d350d79e8306ba16af92ed33f6e541449f3237143b65cb21955"
        h="65372cc5ca51872bbe0a50a3c18e358df67b60a0"
        cohort,cp,sp,halt=m.names(c)
        sealed={f"{i:02}-{a}" for i in (11,15) for a in m.ARMS}
        claims={cp+slot:h for slot in sealed|{"16-baseline"}}
        seals={sp+slot+"-test":h for slot in sealed}
        run={"status":"completed","conclusion":"failure","head_sha":h,"run_attempt":1}
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,h]),patch.object(m,"matching",side_effect=[claims,seals]),patch.object(m,"verify_seal") as verify,patch.object(m,"check_artifact") as check:
            m.verify_halted_unclaimed()
            self.assertEqual(verify.call_count,4)
            check.assert_called_once_with(c,"16-baseline",46164090638,15271481919,"8cb34fbdafd08d85d6485da903921cdf23a8a6fafe204f9c10ef068889e33963")
        with patch.object(m,"api",return_value=run),patch.object(m,"R2_FINAL_SLOTS",m.R2_FINAL_SLOTS|{"16-baseline"}):
            with self.assertRaisesRegex(ValueError,"final_unclaimed_scope"):m.verify_halted_unclaimed()

    def test_contract_recovery_preserves_all_prior_slots(self):
        c="2d0dc398b63ce0b45cff608c1ab314872eba83d08b38e49ed48aec6bf68e9696"
        h="c1edd8e19d81102b4b163c5105b24d33f1a19379"
        cohort,cp,sp,halt=m.names(c)
        claims={cp+slot:h for slot in ("16-candidate","17-candidate")}
        seals={sp+"16-candidate-test":h}
        run={"status":"completed","conclusion":"failure","head_sha":h,"run_attempt":1}
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,h]),patch.object(m,"matching",side_effect=[claims,seals,{}]),patch.object(m,"verify_seal") as verify,patch.object(m,"check_artifact") as check:
            m.verify_halted_isolated()
            verify.assert_called_once_with(c,"16-candidate",h,seals)
            check.assert_called_once_with(c,"17-candidate",46206018473,15288212043,"3a68d37e062b76b0b9be797c8fb8e0be6c2b188a074ec66bec744454b3988f85")
        with patch.object(m,"api",return_value=run),patch.object(m,"R2_FINAL_SLOTS",m.R2_FINAL_SLOTS|{"17-candidate"}):
            with self.assertRaisesRegex(ValueError,"contract_unclaimed_scope"):m.verify_halted_isolated()

    def test_policy_recovery_preserves_contract_run(self):
        c="d5d42f5b94be9ea9a60fad08ab532f6bc356df8324a32faffb672c5ef8121dce"
        h="3e62543bac3e57b9f5708fa419125750b6ca1e29"
        _,cp,sp,_=m.names(c)
        claims={cp+slot:h for slot in ("17-baseline","18-baseline")}
        seals={sp+"17-baseline-test":h}
        run={"status":"completed","conclusion":"failure","head_sha":h,"run_attempt":1}
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,h]),patch.object(m,"matching",side_effect=[claims,seals,{}]),patch.object(m,"verify_seal") as verify,patch.object(m,"check_artifact") as check:
            m.verify_halted_contract()
            verify.assert_called_once_with(c,"17-baseline",h,seals)
            check.assert_called_once_with(c,"18-baseline",46208420986,15289360512,"da2001c516a23b06865c3db768e77e0b0b4ceafbf42d80f07626d13c7dd017dd")
        with patch.object(m,"api",return_value=run),patch.object(m,"R2_FINAL_SLOTS",m.R2_FINAL_SLOTS|{"18-baseline"}):
            with self.assertRaisesRegex(ValueError,"policy_unclaimed_scope"):m.verify_halted_contract()

    def test_completed_r2_is_verified_before_new_r3_scope(self):
        c="f9dc62a048368e54023dcec50405caad80bcb62389569a329223ef4428fb5623"
        h="050a4c35986267e09ba3e720d37d68cb4f7e3ece"
        _,cp,sp,_=m.names(c);qp=m.quarantine_prefix(c)
        isolated={"20-candidate","22-candidate"}
        claims={cp+slot:h for slot in m.R2_FINAL_SLOTS}
        normal={sp+slot+"-test":h for slot in m.R2_FINAL_SLOTS-isolated}
        qs={qp+slot+"-test":h for slot in isolated}
        run={"status":"completed","conclusion":"success","head_sha":h,"run_attempt":1}
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]),patch.object(m,"matching",side_effect=[claims,normal,qs,{}]),patch.object(m,"verify_seal") as verify:
            m.verify_completed_r2()
            self.assertEqual(verify.call_count,11)
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]),patch.object(m,"matching",side_effect=[claims,normal,{},{}]):
            with self.assertRaisesRegex(ValueError,"r2_final_seal_inventory"):m.verify_completed_r2()

    def test_full_remainder_preserves_focus_and_covers_exact_48(self):
        c="d609f3a0824da34603c60d17fc5a76c1d95a43b3706bc397441330f6b4befc25"
        h="a6b3bfe0700f8fc7d8512d9ea2e5c40a6c4a3bd7"
        _,cp,sp,_=m.names(c)
        claims={cp+slot:h for slot in m.R3_FOCUS_SLOTS}
        seals={sp+slot+"-test":h for slot in m.R3_FOCUS_SLOTS}
        run={"status":"completed","conclusion":"success","head_sha":h,"run_attempt":1}
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]),patch.object(m,"matching",side_effect=[claims,seals,{},{}]),patch.object(m,"verify_seal") as verify:
            m.verify_completed_r3_focus()
            self.assertEqual(verify.call_count,14)
        with patch.object(m,"api",return_value=run),patch.object(m,"R3_FINAL_SLOTS",m.R3_FINAL_SLOTS|{"00-candidate"}):
            with self.assertRaisesRegex(ValueError,"r3_full_scope"):m.verify_completed_r3_focus()
        with patch.object(m,"api",return_value=run),patch.object(m,"R3_FINAL_SLOTS",m.R3_FINAL_SLOTS-{"18-candidate"}):
            with self.assertRaisesRegex(ValueError,"r3_full_scope"):m.verify_completed_r3_focus()
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]),patch.object(m,"matching",side_effect=[claims,{},seals,{}]):
            with self.assertRaisesRegex(ValueError,"r3_focus_seal_inventory"):m.verify_completed_r3_focus()

    def test_completed_r4_focus_seals_and_disjoint_scope(self):
        c="bc0737de3cae4233936e6eff9aa866be9afa8fb85ae7791c7ba37239618e8ce5"
        h="7c0da7331c82ebd3b1e0dba3e9b84d75f5835ec9"
        _,cp,sp,_=m.names(c)
        claims={cp+slot:h for slot in m.R4_FOCUS_SLOTS}
        seals={sp+slot+"-test":h for slot in m.R4_FOCUS_SLOTS}
        run={"status":"completed","conclusion":"success","head_sha":h,"run_attempt":1}
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]),patch.object(m,"matching",side_effect=[claims,seals,{},{}]),patch.object(m,"verify_seal") as verify:
            m.verify_completed_r4_focus()
            self.assertEqual(verify.call_count,12)
        with patch.object(m,"api",return_value=run),patch.object(m,"SLOTS",m.SLOTS|m.R4_FOCUS_SLOTS):
            with self.assertRaisesRegex(ValueError,"r4_full_scope"):m.verify_completed_r4_focus()
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]),patch.object(m,"matching",side_effect=[claims,{},seals,{}]):
            with self.assertRaisesRegex(ValueError,"r4_focus_seal_inventory"):m.verify_completed_r4_focus()

    def test_completed_r3_final_seals_required_before_reuse(self):
        c="18cc451236fa20ce318416c7913dca2db99c8bbde395413ab3567e916dacf2a3"
        h="cb41d2a86b8f7302f780f755fe4ea35d62964189"
        _,cp,sp,_=m.names(c)
        claims={cp+slot:h for slot in m.R3_FINAL_SLOTS}
        seals={sp+slot+"-test":h for slot in m.R3_FINAL_SLOTS-{"18-baseline"}}
        quarantine={m.quarantine_prefix(c)+"18-baseline-test":h}
        run={"status":"completed","conclusion":"success","head_sha":h,"run_attempt":1}
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]),patch.object(m,"matching",side_effect=[claims,seals,quarantine,{}]),patch.object(m,"verify_seal") as verify:
            m.verify_completed_r3_final()
            self.assertEqual(verify.call_count,12)
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]),patch.object(m,"matching",side_effect=[claims,seals,{},{}]):
            with self.assertRaisesRegex(ValueError,"r3_final_seal_inventory"):
                m.verify_completed_r3_final()

    def test_halted_r3_remainder_preserves_all_claims(self):
        c="177ed66d697393203e0e1fbc93d5688da8a5d3b0d879f8afef5cbc2a3afd4c41"
        h="da1e07dd6e2fde26ca67aea60c0fc39b76c71bdf"
        _,cp,sp,_=m.names(c)
        claims={cp+slot:h for slot in m.R3_REMAINDER_SEALED|m.R3_REMAINDER_FAILED}
        seals={sp+slot+"-test":h for slot in m.R3_REMAINDER_SEALED}
        run={"status":"completed","conclusion":"failure","head_sha":h,"run_attempt":1}
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,h]),patch.object(m,"matching",side_effect=[claims,seals,{},{}]),patch.object(m,"verify_seal") as verify,patch.object(m,"check_artifact") as check:
            m.verify_halted_r3_remainder()
            self.assertEqual(verify.call_count,18)
            check.assert_called_once_with(c,"16-baseline",46225304966,15296929617,"0de58d87ef755c6e068871f077793354d1a1ac8c69794ed0185614175ce3a2a1")
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]):
            with self.assertRaisesRegex(ValueError,"r3_remainder_halt_pin"):m.verify_halted_r3_remainder()

    def test_halted_r3_mixed_preserves_quota_failure_and_two_seals(self):
        c="708c3738dac45842774dfd64498c056b9300649ff36144734925d1c39146827c"
        h="76d08fda278e677e9d66c2405ab07317ac06fd1f"
        _,cp,sp,_=m.names(c)
        claims={cp+slot:h for slot in m.R3_MIXED_SEALED|m.R3_MIXED_FAILED}
        seals={sp+slot+"-test":h for slot in m.R3_MIXED_SEALED}
        run={"status":"completed","conclusion":"failure","head_sha":h,"run_attempt":1}
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,h]),patch.object(m,"matching",side_effect=[claims,seals,{},{}]),patch.object(m,"verify_seal") as verify,patch.object(m,"check_artifact") as check:
            m.verify_halted_r3_mixed()
            self.assertEqual(verify.call_count,2)
            check.assert_called_once_with(c,"17-baseline",46233202064,15298999130,"1813a156201e933fb5ee85557c1512d5cfe689fc008fa46db41c1a2d573910c6")
        with patch.object(m,"api",return_value=run),patch.object(m,"exact_ref",side_effect=[h,None]):
            with self.assertRaisesRegex(ValueError,"r3_mixed_halt_pin"):m.verify_halted_r3_mixed()

    def test_rate_limit_wait_blocks_even_metadata_until_deadline(self):
        import datetime,hashlib
        deadline=datetime.datetime.fromisoformat(m.POLICY["resume_not_before_utc"])
        before=deadline-datetime.timedelta(seconds=1)
        with self.assertRaisesRegex(ValueError,"provider_retry_after_not_elapsed"):
            m.require_resume_window(before)
        m.require_resume_window(deadline)
        with patch.object(m.datetime,"datetime",wraps=datetime.datetime) as clock,patch.object(m.time,"sleep") as sleep:
            clock.now.side_effect=[before,deadline]
            m.wait_for_resume()
            sleep.assert_called_once_with(2)
        with patch.object(m.datetime,"datetime",wraps=datetime.datetime) as clock,patch.object(m.time,"sleep") as sleep:
            clock.now.return_value=deadline-datetime.timedelta(seconds=3601)
            with self.assertRaisesRegex(ValueError,"provider_retry_after_wait_too_long"):
                m.wait_for_resume()
            sleep.assert_not_called()
        with patch.dict(os.environ,{"ENGINE620_GEMINI_KEY_SHA256":hashlib.sha256(b"fake").hexdigest()}),patch.object(m.datetime,"datetime",wraps=datetime.datetime) as clock,patch.object(m.urllib.request,"build_opener") as op:
            clock.now.return_value=before
            with patch.object(m,"BILLING_CHECKED_UTC",(before-datetime.timedelta(seconds=1)).isoformat()),patch.object(m,"BILLING_EXPIRES_UTC",(deadline+datetime.timedelta(hours=1)).isoformat()):
                with self.assertRaisesRegex(ValueError,"provider_retry_after_not_elapsed"):
                    m.billing("fake")
            op.assert_not_called()

    def test_mixed_failure_inventory_and_circuit_breaker(self):
        c,h=self.C,self.HEAD
        _,cp,sp,_=m.names(c);qp=m.quarantine_prefix(c);tp=m.transient_prefix(c)
        # More than two content rejections do not exhaust the transient breaker.
        content_slots=("18-candidate","19-baseline","19-candidate")
        transient_slots=("20-baseline","20-candidate")
        ordinary_slot="21-baseline"
        def refs(prefix,slots):
            return {prefix+slot+"-123-456-"+"d"*64+"-"+"e"*64:h for slot in slots}
        q=refs(qp,content_slots);t=refs(tp,transient_slots);ordinary=refs(sp,[ordinary_slot])
        slots=set(content_slots+transient_slots+(ordinary_slot,))
        claims={cp+slot:h for slot in slots}
        with patch.object(m,"SLOTS",slots),patch.object(m,"exact_ref",return_value=None),patch.object(m,"matching",side_effect=[claims,ordinary,q,t]),patch.object(m,"check_artifact") as check:
            self.assertEqual(m.verify_existing(c,h),slots)
            self.assertEqual(check.call_count,6)
        record=({}, {}, c, None, 21, "candidate", "21-candidate", {})
        with patch.object(m,"context",return_value=(h,124)),patch.object(m,"pins",return_value=record),patch.object(m,"exact_ref",side_effect=[h,None,None]),patch.object(m,"matching",return_value=t),patch.object(m,"halt_cohort") as halt,patch.object(m,"create_ref") as create:
            with self.assertRaisesRegex(ValueError,"transient_circuit_open"):
                m.claim(Path("unused"),Path("unused"),"initial",0,0)
            halt.assert_called_once_with(c,h)
            create.assert_not_called()

    def test_quarantine_separate_seal_and_duplicate_rejected(self):
        c,h=self.C,self.HEAD
        _,cp,sp,_=m.names(c);qp=m.quarantine_prefix(c)
        slot="20-candidate"
        q={qp+slot+"-123-456-"+"d"*64+"-"+"e"*64:h}
        normal={sp+slot+"-123-456-"+"d"*64+"-"+"e"*64:h}
        with patch.object(m,"SLOTS",{slot}),patch.object(m,"exact_ref",return_value=None),patch.object(m,"matching",side_effect=[{cp+slot:h},{},q,{}]),patch.object(m,"check_artifact") as check:
            self.assertEqual(m.verify_existing(c,h),{slot})
            check.assert_called_once_with(c,slot,123,456,"e"*64)
        with patch.object(m,"SLOTS",{slot}),patch.object(m,"exact_ref",return_value=None),patch.object(m,"matching",side_effect=[{cp+slot:h},normal,q,{}]):
            with self.assertRaisesRegex(ValueError,"claimed_slot_not_uniquely_sealed"):m.verify_existing(c,h)
        with patch.object(m,"exact_ref",return_value=None),patch.object(m,"matching",side_effect=[{}, {}, {}, {"x":h,"y":h,"z":h}]):
            with self.assertRaisesRegex(ValueError,"quarantine_limit"):m.verify_existing(c,h)

    def test_platform_migration_requires_cancelled_unstarted_predecessor(self):
        prior={"status":"completed","conclusion":"cancelled","head_sha":"b42673fd530c04b21f0391f301e4fe0dfae3d849","run_attempt":1}
        with patch.object(m,"api",side_effect=[prior,{"total_count":0}]),patch.object(m,"matching",return_value=[]):
            m.verify_unstarted_macos_predecessor()
        with patch.object(m,"api",return_value=prior),patch.object(m,"matching",return_value=[{"claimed":True}]):
            with self.assertRaisesRegex(ValueError,"macos_predecessor_observations_exist"):
                m.verify_unstarted_macos_predecessor()
        with patch.object(m,"api",return_value=dict(prior,status="in_progress")):
            with self.assertRaisesRegex(ValueError,"macos_predecessor_not_cancelled"):
                m.verify_unstarted_macos_predecessor()

    C="a"*64
    HEAD="b"*40

    def test_no_unsealed_claim_may_resume(self):
        _,prefix,seals,halt=m.names(self.C)
        with patch.object(m,"SLOTS",m.SLOTS|{"20-candidate"}),patch.object(m,"exact_ref",return_value=None),patch.object(m,"matching",side_effect=lambda p:{prefix+"20-candidate":self.HEAD} if p==prefix else {}):
            with self.assertRaisesRegex(ValueError,"claimed_slot_not_uniquely_sealed"):
                m.verify_existing(self.C,self.HEAD)

    def test_halted_cohort_refuses_resume(self):
        with patch.object(m,"exact_ref",return_value=self.HEAD):
            with self.assertRaisesRegex(ValueError,"cohort_halted"):
                m.verify_existing(self.C,self.HEAD)

    def test_sealed_slot_excluded_and_unclaimed_slots_available(self):
        _,prefix,seals,_=m.names(self.C)
        name=seals+"20-candidate-123-456-"+"d"*64+"-"+"e"*64
        with patch.object(m,"SLOTS",m.SLOTS|{"20-candidate"}),patch.object(m,"exact_ref",return_value=None),patch.object(m,"matching",side_effect=lambda p:{prefix+"20-candidate":self.HEAD} if p==prefix else {name:self.HEAD} if p==seals else {}),patch.object(m,"check_artifact") as check:
            self.assertEqual(m.verify_existing(self.C,self.HEAD),{"20-candidate"})
            self.assertEqual(len(m.SLOTS-{"20-candidate"}),11)
            check.assert_called_once_with(self.C,"20-candidate",123,456,"e"*64)

    def test_claim_duplicate_is_not_reexecuted(self):
        record=({}, {}, self.C, 123, 0, "baseline", "20-candidate", {})
        with patch.object(m,"context",return_value=(self.HEAD,124)),patch.object(m,"pins",return_value=record),patch.object(m,"exact_ref",side_effect=[self.HEAD,None,self.HEAD]),patch.object(m,"matching",side_effect=[{"ordinary":self.HEAD},{},{}]),patch.object(m,"verify_seal") as verify,patch.object(m,"create_ref") as create,patch.object(m,"output") as out:
            m.claim(Path("unused"),Path("unused"),"resume",0,0)
            create.assert_not_called()
            verify.assert_called_once()
            out.assert_called_once_with("run","false")

    def test_initial_claim_duplicate_fails_closed(self):
        record=({}, {}, self.C, None, 0, "baseline", "20-candidate", {})
        with patch.object(m,"context",return_value=(self.HEAD,124)),patch.object(m,"pins",return_value=record),patch.object(m,"exact_ref",side_effect=[self.HEAD,None,self.HEAD]),patch.object(m,"create_ref") as create:
            with self.assertRaisesRegex(ValueError,"duplicate_slot"):
                m.claim(Path("unused"),Path("unused"),"initial",0,0)
            create.assert_not_called()

    def test_full_ref_length_guard_and_selected_scope(self):
        name=m.names(self.C)[2]+"20-candidate-12345678901-14943095748-"+"d"*64+"-"+"e"*64
        self.assertLessEqual(len(("refs/tags/"+name).encode("utf-8")),255)
        with patch.object(m,"api") as api:
            with self.assertRaisesRegex(ValueError,"github_ref_length"):
                m.create_ref("a"*246,self.HEAD)
            api.assert_not_called()
        self.assertEqual(len(m.SLOTS),12)
        self.assertEqual(m.SHARDS,tuple(sorted({i//3 for i in [1, 2, 3, 5, 8, 9, 11, 13, 15, 16, 20, 22]})))
        self.assertNotIn("00-baseline",m.SLOTS)
        self.assertNotIn("00-candidate",m.SLOTS)
        self.assertNotIn("02-baseline",m.SLOTS)
        self.assertEqual(m.SLOTS,{f"{i:02}-candidate" for i in [1, 2, 3, 5, 8, 9, 11, 13, 15, 16, 20, 22]})

    def test_encrypt_only_evidence_no_home(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)
            slot=root/"raw"/"00-baseline";slot.mkdir(parents=True)
            m.save(slot/"reservation.json",{"synthetic":True})
            m.save(slot/"stdout.json",b"synthetic")
            (slot/"home").mkdir()
            m.save(slot/"home"/"not-evidence",b"not evidence")
            m.encrypt(root,0,0)
            self.assertGreater((root/"00-baseline.cms").stat().st_size,0)
            with self.assertRaises(FileExistsError):
                m.encrypt(root,0,0)


if __name__=="__main__":
    unittest.main()
