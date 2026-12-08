"""No real credentials or network; exercise live admission and failure bounds."""
import copy
import hashlib
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import live
import run


class LiveTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.binary = Path(os.environ["SCOPED_FEASIBILITY_BINARY"]).resolve()
        cls.rows, cls.plan = run.prepare(cls.binary)
        cls.head = "a" * 40
        cls.env = {
            "GITHUB_ACTIONS": "true", "GITHUB_REPOSITORY": live.REPO,
            "GITHUB_EVENT_NAME": "workflow_dispatch",
            "GITHUB_REF": "refs/heads/" + live.BRANCH,
            "GITHUB_RUN_ATTEMPT": "1", "GITHUB_SHA": cls.head,
            "GITHUB_WORKFLOW_SHA": cls.head, "GITHUB_WORKFLOW_REF":
                f"{live.REPO}/{live.WORKFLOW}@refs/heads/{live.BRANCH}",
            "ENGINE080_TARGET": live.TARGET, "GITHUB_RUN_ID": "123",
        }
        cls.history = {"total_count": 1, "workflow_runs": [{
            "id": 123, "head_sha": cls.head, "run_attempt": 1,
            "head_branch": live.BRANCH, "event": "workflow_dispatch",
            "path": live.WORKFLOW, "status": "in_progress"}]}

    def test_identity_and_history(self):
        self.assertEqual(live.identity(self.env, self.head), 123)
        live.history(123, self.head, self.history)
        for k in self.env:
            with self.subTest(k=k), self.assertRaises(ValueError):
                live.identity(dict(self.env, **{k: "wrong"}), self.head)
        for value in ({"total_count": 2, "workflow_runs": self.history["workflow_runs"]},
                      {"total_count": 0, "workflow_runs": []},
                      {"total_count": 1, "workflow_runs": [dict(self.history["workflow_runs"][0], run_attempt=2)]}):
            with self.assertRaises(ValueError):
                live.history(123, self.head, value)
        self.assertTrue(live.key_bound("fixture", hashlib.sha256(b"fixture").hexdigest()))
        self.assertFalse(live.key_bound("fixture", "0" * 64))

    def test_v2_requires_exact_prior_run_and_never_reopens_v1(self):
        env = dict(self.env, ENGINE080_TARGET=live.V2_TARGET)
        self.assertEqual(live.identity(env, self.head, version=2), 123)
        with self.assertRaises(ValueError):
            live.identity(env, self.head)
        old = dict(self.history["workflow_runs"][0], id=live.FIRST_RUN,
                   head_sha=live.FIRST_HEAD, status="completed", conclusion="failure")
        history = {"total_count": 2, "workflow_runs": [self.history["workflow_runs"][0], old]}
        live.history(123, self.head, history, version=2)
        with self.assertRaises(ValueError):
            live.history(123, self.head, history)
        for change in ({"id":999}, {"head_sha":"b"*40}, {"run_attempt":2},
                       {"status":"in_progress"}, {"conclusion":"success"}):
            bad = dict(history, workflow_runs=[history["workflow_runs"][0],dict(old, **change)])
            with self.assertRaises(ValueError):
                live.history(123, self.head, bad, version=2)
        with self.assertRaises(ValueError):
            live.history(123, self.head, self.history, version=2)
        with self.assertRaises(ValueError):
            live.history(123, self.head, {"total_count":3,"workflow_runs":history["workflow_runs"]+[dict(old,id=999)]}, version=2)
        with patch.object(live,"FIRST_MANIFEST","0"*64):
            with self.assertRaises(ValueError):
                live.history(123,self.head,history,version=2)

    def test_v2_binary_rejects_cross_version_and_wrong_slot(self):
        import subprocess
        rows, _ = run.prepare(self.binary, version=2)
        env = dict(self.env, ENGINE080_TARGET=live.V2_TARGET,
                   REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS="30000",
                   REASON_GOOGLE_SHARED_PACER_PATH="/unused",
                   REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH="/unused")
        for req in (self.rows[0]["stage"]["request"],rows[1]["stage"]["request"],
                    dict(rows[0]["stage"]["request"],max_tokens=769)):
            result=subprocess.run([str(self.binary),"live-v2","0"], input=run.encode(req),
                                  text=True,capture_output=True,env=env,timeout=5)
            self.assertNotEqual(result.returncode,0)
            self.assertIn("live request pin mismatch",result.stderr)
        result=subprocess.run([str(self.binary),"live","0"],input=run.encode(rows[0]["stage"]["request"]),
                              text=True,capture_output=True,env=env,timeout=5)
        self.assertNotEqual(result.returncode,0)
        self.assertIn("live identity denied",result.stderr)

    def test_outside_ci_denied_before_any_external_call(self):
        with patch.dict(os.environ, {}, clear=True), patch.object(live, "git", return_value=self.head), \
                patch.object(live, "metadata") as meta, patch.object(live.subprocess, "check_output") as send:
            with self.assertRaises(ValueError):
                live.run(self.binary, Path("/unused"), Path("/unused"))
            meta.assert_not_called()
            send.assert_not_called()

    def test_binary_refuses_wrong_slot_before_credential_access(self):
        request = copy.deepcopy(self.rows[0]["stage"]["request"])
        request["max_tokens"] = 193
        import subprocess
        # No real key; even a spoofed test CI environment must reject drift.
        env = dict(self.env, REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS="30000",
                   REASON_GOOGLE_SHARED_PACER_PATH="/unused",
                   REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH="/unused")
        for index, req in [("0", request), ("6", self.rows[0]["stage"]["request"]),
                           ("1", self.rows[0]["stage"]["request"])]:
            result = subprocess.run([str(self.binary), "live", index], input=run.encode(req),
                                    text=True, capture_output=True, env=env, timeout=5)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("slot outside plan" if index == "6" else "live request pin mismatch", result.stderr)

    def test_live_http_and_usage_guards(self):
        response = {"response": {"model": live.MODEL, "provider_attempts": 1,
                    "finish_reason": "completed", "text": "{}",
                    "usage": {"input_tokens": 100, "output_tokens": 20, "total_tokens": 120}}}
        self.assertEqual(live.usage(response)["usage"]["total_tokens"], 120)
        for change in ({"provider_attempts": 2}, {"model": "other"},
                       {"usage": {"input_tokens": 100, "output_tokens": None, "total_tokens": 120}},
                       {"usage": {"input_tokens": 100, "output_tokens": 193, "total_tokens": 293}}):
            with self.assertRaises(ValueError):
                live.usage({"response": dict(response["response"], **change)})
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "http"
            rows = [dict(event=e, model=live.MODEL, call_id="one", attempt=1,
                         **({} if e == "attempt_start" else {"status_code": 200}))
                    for e in ("attempt_start", "http_headers", "http_response")]
            p.write_text("".join(run.encode(r) + "\n" for r in rows))
            seen = set()
            live.verify_http(p, seen)
            with self.assertRaises(ValueError):
                live.verify_http(p, seen)
            p.write_text(run.encode(rows[0]) + "\n")
            with self.assertRaises(ValueError):
                live.verify_http(p, set())

    def test_full_mocked_live_session_and_incomplete_response(self):
        import json
        for version, incomplete in ((1,False),(1,True),(2,False),(2,True)):
            with self.subTest(version=version,incomplete=incomplete), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                offline = root / "offline"
                run.rehearse(self.binary, offline, version=version)
                rows, plan = run.prepare(self.binary, version=version)
                history=copy.deepcopy(self.history)
                if version==2:
                    history["total_count"]=2
                    history["workflow_runs"].append(dict(history["workflow_runs"][0],id=live.FIRST_RUN,head_sha=live.FIRST_HEAD,status="completed",conclusion="failure"))
                env = dict(self.env, ENGINE080_TARGET=live.TARGET if version==1 else live.V2_TARGET, GEMINI_API_KEY="fixture",
                           ENGINE620_GEMINI_KEY_SHA256=hashlib.sha256(b"fixture").hexdigest())
                calls = []
                def fake_send(args, **kwargs):
                    if args[:2] == ["gh", "api"]:
                        return run.encode(history)
                    index = int(args[-1])
                    self.assertEqual(index, len(calls))
                    row = rows[index]
                    self.assertEqual(args[1],"live" if version==1 else "live-v2")
                    self.assertEqual(kwargs["input"], row["stage"]["request_json"])
                    http = Path(kwargs["env"]["REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH"])
                    self.assertEqual(kwargs["env"]["REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS"], "30000")
                    self.assertNotIn("ENGINE620_GEMINI_KEY_SHA256", kwargs["env"])
                    http.write_text("".join(run.encode(dict(event=e, model=live.MODEL,
                        call_id=str(index), attempt=1, **({} if e=="attempt_start" else {"status_code":200})))+"\n"
                        for e in ("attempt_start", "http_headers", "http_response")))
                    calls.append(index)
                    return run.encode({"response":{"text":row["scripted_reply"],"model":live.MODEL,
                        "provider_attempts":1,"finish_reason":"incomplete" if incomplete else "completed",
                        "usage":{"input_tokens":100,"output_tokens":20,"total_tokens":120}}})
                # The score calls still execute the actual local Rust scorer,
                # while the live child and all network operations are mocked.
                import subprocess
                original_check = subprocess.check_output
                def dispatch(args, **kwargs):
                    if len(args) > 1 and args[1] in ("score","score-v2"):
                        return original_check(args, **kwargs)
                    return fake_send(args, **kwargs)
                with patch.dict(os.environ, env, clear=True), \
                        patch.object(live, "git", side_effect=[self.head, "", ""]), \
                        patch.object(live, "prepare", return_value=(rows,plan)), \
                        patch.object(live, "metadata") as meta, patch.object(live.time, "sleep"), \
                        patch.object(live.subprocess, "check_output", side_effect=dispatch):
                    self.assertEqual(live.run(self.binary,root/"live",offline,version=version), int(incomplete))
                    meta.assert_called_once()
                result=json.loads((root/"live/summary.json").read_text())
                self.assertEqual(calls,list(range(1 if incomplete else 6)))
                self.assertEqual(result["known_total_tokens"],120 if incomplete else 720)
                self.assertEqual(result["status"],"HOLD" if incomplete else "COMPLETE_FEASIBILITY")
                if incomplete:
                    self.assertEqual(result["reason"],"incomplete_response")

    def test_session_stops_on_failed_first_generation(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            offline = root / "offline"
            run.rehearse(self.binary, offline)
            env = dict(self.env, GEMINI_API_KEY="fixture",
                       ENGINE620_GEMINI_KEY_SHA256=hashlib.sha256(b"fixture").hexdigest())
            with patch.dict(os.environ, env, clear=True), \
                    patch.object(live, "git", side_effect=[self.head, "", ""]), \
                    patch.object(live, "prepare", return_value=(self.rows, self.plan)), \
                    patch.object(live, "metadata") as meta, patch.object(live.time, "sleep"), \
                    patch.object(live.subprocess, "check_output", side_effect=[
                        run.encode(self.history), run.encode({"failure": "Quota", "attempts": 1})]) as send:
                self.assertEqual(live.run(self.binary, root / "live", offline), 1)
                meta.assert_called_once()
                self.assertEqual(send.call_count, 2)
            result = run.strict_json((root / "live/summary.json").read_bytes())
            self.assertEqual(result["attempted_generation_slots"], 1)
            self.assertEqual(result["undispatched_slots"], 5)
            self.assertTrue(result["usage_may_be_incomplete"])
            self.assertEqual(result["status"], "HOLD")


if __name__ == "__main__":
    unittest.main()
