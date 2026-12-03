import hashlib
import json
import tempfile
import unittest
from pathlib import Path
from evaluation_preflight import preflight
from evaluation_checkpoint import CheckpointError

PROFILE = Path(__file__).resolve().parents[1] / "evaluation/engine075-signed-numeric-v1/profile.json"

class PreflightTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.path = Path(self.tmp.name) / "profile.json"
        self.p = json.loads(PROFILE.read_text())
        self.raw = (PROFILE.parent / "cases.json").read_bytes()
        (self.path.parent / "cases.json").write_bytes(self.raw)
        self.save()

    def save(self):
        self.path.write_text(json.dumps(self.p))

    def test_profile(self):
        r = preflight(self.path)
        self.assertEqual((r["cases"], r["slots"], r["planned_generation_calls"]), (6,12,10))
        self.assertEqual(r["status"], "HOLD")
        self.assertFalse(r["live_authorized"])

    def test_digest(self):
        (self.path.parent / "cases.json").write_bytes(b"[]")
        with self.assertRaisesRegex(CheckpointError, "case_digest"):
            preflight(self.path)

    def test_paid_fallback(self):
        self.p["paid_fallback"] = True
        self.save()
        with self.assertRaisesRegex(CheckpointError, "unsafe_policy"):
            preflight(self.path)

    def test_call_budget(self):
        self.p["max_generation_calls"] = 12
        self.save()
        with self.assertRaisesRegex(CheckpointError, "generation_budget_mismatch"):
            preflight(self.path)

    def test_mode(self):
        self.p["mode"] = "live"
        self.save()
        with self.assertRaisesRegex(CheckpointError, "unsafe_policy"):
            preflight(self.path)

    def test_manifest(self):
        m = {"profile_sha256": hashlib.sha256(self.path.read_bytes()).hexdigest(),
             "baseline": self.p["baseline"], "candidate": self.p["candidate"], "observations": []}
        req = {"max_tokens": 1024, "random_seed": 74004,
               "output_format": {"type": "json_schema", "schema": {"type": "object",
                 "required": ["answer"], "properties": {"answer": {"type": "string"}},
                 "additionalProperties": False}}}
        for c in json.loads(self.raw):
            for arm in ("baseline", "candidate"):
                row = {"case_id": c["id"], "arm": arm}
                if c[arm + "_request_expected"]:
                    row.update(outcome="request",record={"stage":"assessment","request":req,
                               "request_sha256":"a"*64,"request_bytes":200})
                else:
                    row.update(outcome="blocked",reason="NumericPrecisionExpansion")
                m["observations"].append(row)
        mp = self.path.parent / "manifest.json"
        mp.write_text(json.dumps(m))
        self.assertTrue(preflight(self.path, mp)["request_manifest_validated"])
        self.assertFalse(preflight(self.path, mp)["live_authorized"])
        m["observations"].pop()
        mp.write_text(json.dumps(m))
        with self.assertRaisesRegex(CheckpointError, "manifest_incomplete"):
            preflight(self.path, mp)

if __name__ == "__main__":
    unittest.main()
