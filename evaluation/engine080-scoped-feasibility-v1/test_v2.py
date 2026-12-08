"""Successor wire rehearsal; immutable first observation stays v1."""
import copy
import json
import os
from pathlib import Path
import tempfile
import unittest
import run


class SuccessorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.binary = Path(os.environ["SCOPED_FEASIBILITY_BINARY"]).resolve()
        cls.rows, cls.plan = run.prepare(cls.binary, version=2)

    def test_pinned_successor_and_unchanged_original(self):
        old, original = run.prepare(self.binary)
        self.assertEqual(original, run.strict_json((run.HERE / "pins.json").read_bytes()))
        self.assertEqual(self.plan, run.strict_json((run.HERE / "pins-v2.json").read_bytes()))
        self.assertEqual(self.plan["case_sha256"], original["case_sha256"])
        self.assertEqual(self.plan["output_cap"], 768)
        for a, b in zip(old, self.rows):
            self.assertLess(b["stage"]["request_bytes"], a["stage"]["request_bytes"])
            self.assertNotEqual(a["stage"]["request_sha256"], b["stage"]["request_sha256"])
        with tempfile.TemporaryDirectory() as tmp:
            result = run.rehearse(self.binary, Path(tmp)/"session", version=2)
            self.assertEqual((result["attempts"], result["completed"]), (6, 6))
            self.assertTrue(result["strict_gold_pass"])

    def test_fail_closed_v2(self):
        for fault in ("quota", "truncated", "invalid_json", "unknown_usage", "over_output"):
            with self.subTest(fault=fault), tempfile.TemporaryDirectory() as tmp:
                result = run.rehearse(self.binary, Path(tmp)/"session", version=2, fault=fault)
                self.assertEqual((result["status"], result["attempts"], result["completed"]), ("HOLD", 1, 0))

    def test_shared_alias_error_still_fails_gold(self):
        replies = []
        for row in self.rows[4:]:
            value = json.loads(row["scripted_reply"])
            alternate = copy.deepcopy(value["d"][0])
            alternate[1]["v"] = ["omitted"]
            value["d"].append(alternate)
            value["a"][1]["f"]["d"] = 2
            replies.append(run.encode(value))
        result = run.invoke(self.binary, "score-v2", dict(self.rows[4]["case"], responses=replies))
        self.assertEqual(result["comparison"], "agreed_unverified")
        self.assertFalse(result["strict_gold_pass"])

    def test_first_observation_archive_hashes(self):
        archive = run.HERE / "live-observation-48078792748"
        manifest = run.strict_json((archive/"manifest.json").read_bytes())
        self.assertEqual(manifest["generation_attempts"], 1)
        self.assertEqual(manifest["known_total_tokens"], 850)
        self.assertEqual(manifest["undispatched_slots"], 5)
        for name, digest in manifest["files"].items():
            self.assertEqual(run.sha((archive/name).read_bytes()), digest)
        first = run.strict_json((archive/"F01-binding.result.json").read_bytes())
        self.assertEqual(first["response"]["finish_reason"], "incomplete")
        self.assertEqual(first["response"]["usage"]["output_tokens"], 176)
