"""Single-owner source role contract and preserved real observations."""
import copy
import json
import os
from pathlib import Path
import tempfile
import unittest
import run


class PartMembershipTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.binary = Path(os.environ["SCOPED_FEASIBILITY_BINARY"]).resolve()
        cls.rows, cls.plan = run.prepare(cls.binary, version=3)

    def score(self, offset, mutate):
        rows = self.rows[offset:offset+2]
        replies = []
        for row in rows:
            value = json.loads(row["scripted_reply"])
            mutate(value)
            replies.append(run.encode(value))
        return run.invoke(self.binary, "score-v3", dict(rows[0]["case"], responses=replies))

    def test_all_three_versions_pinned_and_typed_gold_unchanged(self):
        for version in (1, 2, 3):
            rows, plan = run.prepare(self.binary, version=version)
            file = run.HERE / ("pins.json" if version == 1 else f"pins-v{version}.json")
            self.assertEqual(plan, run.strict_json(file.read_bytes()))
            self.assertEqual(plan["case_sha256"], self.plan["case_sha256"])
        with tempfile.TemporaryDirectory() as tmp:
            report = run.rehearse(self.binary, Path(tmp)/"session", version=3)
            self.assertEqual((report["attempts"],report["completed"]),(6,6))
            self.assertTrue(report["strict_gold_pass"])
            self.assertEqual(report["real_provider_calls"],0)

    def test_invalid_memberships_fail_closed(self):
        for mutate in (
            lambda v: v["p"][0].update(claims=[0]),
            lambda v: v["p"][1].update(claims=[]),
            lambda v: v["p"][1].update(claims=[0,0]),
            lambda v: v["p"][1].update(claims=[1]),
            lambda v: v["p"][1].update(role="global",claims=[]),
            lambda v: v["p"].append(copy.deepcopy(v["p"][1])),
            lambda v: v["p"].pop(),
            lambda v: v.update(l=[0,1]),
            lambda v: v["p"][1].update(role=["global","claim"]),
            lambda v: v["p"][1].pop("claims"),
        ):
            with self.subTest(mutate=mutate):
                result=self.score(0,mutate)
                self.assertEqual(result["stages"][0]["score"],"invalid")
                self.assertFalse(result["strict_gold_pass"])

    def test_multi_claim_source_and_order_independence(self):
        # Reorder claims and reindex memberships; no semantic change.
        def mutate(v):
            n=len(v["a"])
            v["a"].reverse()
            for p in v["p"]:
                p["claims"]=sorted(n-1-i for i in p["claims"])
            v["r"].reverse()
        self.assertTrue(self.score(2,mutate)["strict_gold_pass"])

    def test_wrong_scope_never_becomes_gold(self):
        def mutate(v):
            v["g"]=0
            v["d"].pop()
        self.assertFalse(self.score(0,mutate)["strict_gold_pass"])

    def test_shared_scope_alias_error_remains_observable(self):
        def mutate(v):
            alternate=copy.deepcopy(v["d"][0])
            alternate[1]["v"]=["omitted"]
            v["d"].append(alternate)
            v["a"][1]["d"]=2
        result=self.score(4,mutate)
        self.assertEqual(result["comparison"],"agreed_unverified")
        self.assertFalse(result["strict_gold_pass"])

    def test_abstention_only_passes_negative(self):
        def mutate(v):
            v.update(q=False,c=False,d=[],r=[],a=[],g=None,
                     p=[{"role":"unknown","claims":[]} for _ in v["p"]])
        self.assertFalse(self.score(0,mutate)["strict_gold_pass"])
        self.assertTrue(self.score(4,mutate)["strict_gold_pass"])

    def test_transport_stops(self):
        for fault in ("quota","truncated","invalid_json","unknown_usage","over_output"):
            with self.subTest(fault=fault), tempfile.TemporaryDirectory() as tmp:
                result=run.rehearse(self.binary,Path(tmp)/"session",version=3,fault=fault)
                self.assertEqual((result["status"],result["attempts"],result["completed"]),("HOLD",1,0))

    def test_actual_v2_invalid_response_is_not_repaired(self):
        archive=run.HERE/"live-observation-48086622516"
        manifest=run.strict_json((archive/"manifest.json").read_bytes())
        self.assertEqual((manifest["generation_attempts"],manifest["known_total_tokens"]),(1,977))
        for name,digest in manifest["files"].items():
            self.assertEqual(run.sha((archive/name).read_bytes()),digest)
        response=run.strict_json((archive/"F01-binding.result.json").read_bytes())["response"]
        self.assertEqual(response["finish_reason"],"completed")
        value=run.strict_json(response["text"])
        self.assertEqual(set(value["l"]) & set(value["a"][0]["a"]),{1})
        self.assertEqual(set(value["a"][0]["g"]) & set(value["a"][0]["a"]),{1})
        for version in (2,3):
            result=run.invoke(self.binary,f"score-v{version}",
                              dict(self.rows[0]["case"],responses=[response["text"]]))
            self.assertEqual(result["stages"][0]["score"],"invalid")
            self.assertFalse(result["strict_gold_pass"])
