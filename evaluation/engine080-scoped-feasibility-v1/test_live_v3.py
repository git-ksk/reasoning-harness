"""Accounted v3 model-output failures are observations, not admissible advice."""
import copy
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import live
import run


class LiveV3Tests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.binary=Path(os.environ["SCOPED_FEASIBILITY_BINARY"]).resolve()
        cls.rows,cls.plan=run.prepare(cls.binary,version=3)
        cls.head="a"*40
        cls.env={"GITHUB_ACTIONS":"true","GITHUB_REPOSITORY":live.REPO,
                 "GITHUB_EVENT_NAME":"workflow_dispatch","GITHUB_REF":"refs/heads/"+live.BRANCH,
                 "GITHUB_RUN_ATTEMPT":"1","GITHUB_SHA":cls.head,"GITHUB_WORKFLOW_SHA":cls.head,
                 "GITHUB_WORKFLOW_REF":f"{live.REPO}/{live.WORKFLOW}@refs/heads/{live.BRANCH}",
                 "ENGINE080_TARGET":live.V3_TARGET,"GITHUB_RUN_ID":"123"}
        current={"id":123,"head_sha":cls.head,"run_attempt":1,"head_branch":live.BRANCH,
                 "event":"workflow_dispatch","path":live.WORKFLOW,"status":"in_progress"}
        cls.history={"total_count":3,"workflow_runs":[current,
            dict(current,id=live.FIRST_RUN,head_sha=live.FIRST_HEAD,status="completed",conclusion="failure"),
            dict(current,id=live.SECOND_RUN,head_sha=live.SECOND_HEAD,status="completed",conclusion="failure")]}

    def test_exact_two_prior_archives_required(self):
        self.assertEqual(live.identity(self.env,self.head,version=3),123)
        live.history(123,self.head,self.history,version=3)
        for version in (1,2):
            with self.assertRaises(ValueError):
                live.history(123,self.head,self.history,version=version)
        for mutate in (
            lambda h:h["workflow_runs"][2].update(head_sha="b"*40),
            lambda h:h["workflow_runs"][1].update(run_attempt=2),
            lambda h:h["workflow_runs"][2].update(conclusion="success"),
            lambda h:h["workflow_runs"].append(copy.deepcopy(h["workflow_runs"][2])),
            lambda h:h["workflow_runs"].pop(),
        ):
            h=copy.deepcopy(self.history)
            mutate(h)
            with self.assertRaises(ValueError):
                live.history(123,self.head,h,version=3)
        with patch.object(live,"SECOND_MANIFEST","0"*64):
            with self.assertRaises(ValueError):
                live.history(123,self.head,self.history,version=3)

    def test_stage_score_independent(self):
        row=self.rows[1]
        result=run.invoke(self.binary,"score-stage-v3",dict(row["case"],stage="qualification",
                          responses=[row["scripted_reply"]]))
        self.assertEqual(result["stages"],[{"stage":"qualification","score":"exact_gold"}])
        self.assertFalse(result["strict_gold_pass"])
        self.assertIsNone(result["comparison"])

    def test_live_pins_reject_v2_and_wrong_slot(self):
        rows,_=run.prepare(self.binary,version=2)
        env=dict(self.env,REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS="30000",
                 REASON_GOOGLE_SHARED_PACER_PATH="/unused",
                 REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH="/unused")
        for request in (rows[0]["stage"]["request"],self.rows[1]["stage"]["request"],
                        dict(self.rows[0]["stage"]["request"],max_tokens=769)):
            result=subprocess.run([str(self.binary),"live-v3","0"],input=run.encode(request),
                                  text=True,capture_output=True,env=env,timeout=5)
            self.assertNotEqual(result.returncode,0)
            self.assertIn("live request pin mismatch",result.stderr)
        result=subprocess.run([str(self.binary),"live-v2","0"],input=run.encode(rows[0]["stage"]["request"]),
                              text=True,capture_output=True,env=env,timeout=5)
        self.assertNotEqual(result.returncode,0)
        self.assertIn("live identity denied",result.stderr)

    def simulate(self,fault):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)
            offline=root/"offline"
            run.rehearse(self.binary,offline,version=3)
            env=dict(self.env,GEMINI_API_KEY="fixture",
                     ENGINE620_GEMINI_KEY_SHA256=hashlib.sha256(b"fixture").hexdigest())
            calls=[]
            original=subprocess.check_output
            def dispatch(args,**kwargs):
                if args[:2]==["gh","api"]:
                    return run.encode(self.history)
                if args[1] in ("score-v3","score-stage-v3"):
                    return original(args,**kwargs)
                self.assertEqual(args[1],"live-v3")
                i=int(args[-1])
                self.assertEqual(i,len(calls))
                row=self.rows[i]
                self.assertEqual(kwargs["input"],row["stage"]["request_json"])
                calls.append(i)
                if fault=="quota" and i==0:
                    return run.encode({"failure":"Quota","attempts":1})
                http=Path(kwargs["env"]["REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH"])
                http.write_text("".join(run.encode(dict(event=e,model=live.MODEL,call_id=str(i),attempt=1,
                    **({} if e=="attempt_start" else {"status_code":200})))+"\n"
                    for e in ("attempt_start","http_headers","http_response")))
                text=row["scripted_reply"]
                if fault=="invalid" and i==0:
                    text="{}"
                return run.encode({"response":{"text":text,"model":live.MODEL,"provider_attempts":1,
                    "finish_reason":"incomplete" if fault=="incomplete" and i==0 else "completed",
                    "usage":{"input_tokens":100,"output_tokens":None if fault=="unknown_usage" and i==0 else 20,
                             "total_tokens":120}}})
            with patch.dict(os.environ,env,clear=True), \
                    patch.object(live,"git",side_effect=[self.head,"",""]), \
                    patch.object(live,"prepare",return_value=(self.rows,self.plan)), \
                    patch.object(live,"metadata") as meta,patch.object(live.time,"sleep"), \
                    patch.object(live.subprocess,"check_output",side_effect=dispatch):
                result=live.run(self.binary,root/"live",offline,version=3)
                self.assertEqual(result,int(fault is not None))
                meta.assert_called_once()
            report=run.strict_json((root/"live/summary.json").read_bytes())
            self.assertEqual(calls,list(range(1 if fault in ("quota","unknown_usage") else 6)))
            return report

    def test_complete_and_accounted_failures_cover_all_slots(self):
        for fault in (None,"invalid","incomplete"):
            with self.subTest(fault=fault):
                report=self.simulate(fault)
                self.assertEqual(report["known_total_tokens"],720)
                self.assertEqual(report["coverage"]["unattempted"],0)
                self.assertEqual(report["status"],"COMPLETE_FEASIBILITY" if fault is None else "HOLD_MODEL_OUTPUT")
                self.assertEqual(report["coverage"]["failed"],int(fault is not None))
                self.assertEqual(report["coverage"]["scored"],6-int(fault is not None))
                self.assertEqual(report["coverage"]["paired_cases"],["F01","F02","F03"] if fault is None else ["F02","F03"])
                self.assertEqual(len(report["case_scores"]),3-int(fault is not None))
                self.assertFalse(report["usage_may_be_incomplete"])

    def test_operational_or_unknown_usage_stops(self):
        for fault in ("quota","unknown_usage"):
            with self.subTest(fault=fault):
                report=self.simulate(fault)
                self.assertEqual(report["status"],"HOLD")
                self.assertEqual(report["attempted_generation_slots"],1)
                self.assertEqual(report["undispatched_slots"],5)
                self.assertEqual(report["pending_slot"],"F01-binding")
                self.assertEqual(report["coverage"]["failed"],1)
                self.assertEqual(report["coverage"]["unattempted"],5)
                self.assertEqual(report["failed_slots"][0]["decision"],"stop")
                self.assertTrue(report["usage_may_be_incomplete"])
