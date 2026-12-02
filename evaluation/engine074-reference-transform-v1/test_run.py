import importlib.util
import json
from pathlib import Path
import os
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("runner",Path(__file__).with_name("run.py"))
runner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runner)

class Checks(unittest.TestCase):
    def test_non_ci_denies_before_network(self):
        with patch.dict(os.environ,{},clear=True), patch.object(runner.urllib.request,"build_opener") as net:
            with self.assertRaises(runner.historical.Hold):
                runner.admission({}, {}, Path("."))
            net.assert_not_called()

    def test_expired_or_insufficient_quota_denies_before_network(self):
        plan=json.loads((runner.ROOT/"policy.json").read_text())
        env={"GITHUB_ACTIONS":"true","GITHUB_EVENT_NAME":"push","GITHUB_REF_NAME":runner.TAG,
             "GITHUB_REF_TYPE":"tag","GITHUB_RUN_ATTEMPT":"1","GITHUB_SHA":"fixed"}
        with patch.dict(os.environ,env,clear=True), patch.object(runner.urllib.request,"build_opener") as net:
            plan["billing_attestation"]["expires_utc"]="2000-01-01T00:00:00Z"
            with self.assertRaises(runner.historical.Hold):
                runner.admission(plan,{"head":"fixed"},Path("."))
            net.assert_not_called()

    def test_historical_manifest_and_budget(self):
        policy=json.loads((runner.ROOT/"policy.json").read_text())
        manifest=json.loads((runner.ROOT/"prior-manifest.json").read_text())
        self.assertEqual(runner.digest(runner.ROOT/"prior-manifest.json"),policy["manifest_sha256"])
        for name,digest in manifest["files"].items():
            self.assertEqual(runner.digest(runner.ROOT/"prior-resume"/name),digest)
        self.assertEqual(policy["historical_attempts"]+policy["max_new_generation_calls"],37)
        self.assertLessEqual(27+policy["max_new_generation_calls"],49)

if __name__=="__main__": unittest.main()
