"""Prospective offline controls. Uses the compiled example, never a live endpoint."""
import copy
import json
import os
from pathlib import Path
import tempfile
import unittest

import run


class FeasibilityTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.binary = Path(os.environ["SCOPED_FEASIBILITY_BINARY"]).resolve()
        cls.rows, cls.plan = run.prepare(cls.binary)

    def test_pins_and_full_loopback(self):
        self.assertEqual(self.plan, run.strict_json((run.HERE / "pins.json").read_bytes()))
        with tempfile.TemporaryDirectory() as tmp:
            dest = Path(tmp) / "session"
            report = run.rehearse(self.binary, dest)
            self.assertEqual((report["attempts"], report["completed"]), (6, 6))
            self.assertTrue(report["strict_gold_pass"])
            self.assertEqual(report["real_provider_calls"], 0)
            self.assertFalse(report["live_authorized"])
            events = [run.strict_json(s) for s in (dest / "journal.jsonl").read_text().splitlines()]
            self.assertEqual([e["event"] for e in events],
                             ["session"] + ["dispatch", "response", "score"] * 6 + ["summary"])
            with self.assertRaises(FileExistsError):
                run.rehearse(self.binary, dest)

    def test_failure_stops_without_retry(self):
        for fault in ["quota", "truncated", "invalid_json", "unknown_usage", "over_output"]:
            with self.subTest(fault=fault), tempfile.TemporaryDirectory() as tmp:
                dest = Path(tmp) / "session"
                report = run.rehearse(self.binary, dest, fault=fault)
                self.assertEqual((report["status"], report["attempts"], report["completed"]),
                                 ("HOLD", 1, 0))
                self.assertFalse(report["strict_gold_pass"])
                events = [run.strict_json(s) for s in (dest / "journal.jsonl").read_text().splitlines()]
                self.assertEqual(sum(e["event"] == "dispatch" for e in events), 1)
                self.assertEqual(sum(e["event"] == "response" for e in events), 1)
                self.assertIn("stop", [e["event"] for e in events])

    def score(self, offset, mutate):
        rows = self.rows[offset:offset+2]
        replies = []
        for row in rows:
            value = json.loads(row["scripted_reply"])
            mutate(value)
            replies.append(run.encode(value))
        return run.invoke(self.binary, "score", dict(rows[0]["case"], responses=replies))

    def test_shared_scope_erasure_not_gold_pass(self):
        def mutate(v):
            v["w"]["d"] = [[]]
            v["g"] = 0
            v["l"] = []
            v["w"]["a"][0]["g"] = [0]
        result = self.score(0, mutate)
        self.assertFalse(result["strict_gold_pass"])

    def test_shared_false_disjointness_not_gold_pass(self):
        def mutate(v):
            alternative = copy.deepcopy(v["w"]["d"][0])
            alternative[1]["v"] = ["omitted"]
            v["w"]["d"].append(alternative)
            v["w"]["a"][1]["f"]["d"] = 2
        result = self.score(4, mutate)
        self.assertEqual(result["comparison"], "agreed_unverified")
        self.assertEqual([s["score"] for s in result["stages"]], ["gold_mismatch"] * 2)
        self.assertFalse(result["strict_gold_pass"])

    def test_explicit_abstention_only_passes_negative(self):
        def mutate(v):
            w = v["w"]
            w.update(q=False, c=False, d=[], r=[], a=[], p=["u"] * len(w["p"]))
            v.update(g=None, l=[])
        positive = self.score(0, mutate)
        negative = self.score(4, mutate)
        self.assertFalse(positive["strict_gold_pass"])
        self.assertTrue(negative["strict_gold_pass"])
        self.assertEqual(negative["comparison"], "unresolved")

    def test_missing_requested_facet_not_gold_pass(self):
        def mutate(v):
            v["w"]["r"].pop()
        self.assertFalse(self.score(2, mutate)["strict_gold_pass"])

    def test_reordered_distinct_facets_preserve_gold(self):
        def mutate(v):
            v["w"]["a"].reverse()
            v["w"]["r"].reverse()
        self.assertTrue(self.score(2, mutate)["strict_gold_pass"])


if __name__ == "__main__":
    unittest.main()
