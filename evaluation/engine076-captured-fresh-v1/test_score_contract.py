import copy
import unittest
from score_contract import load_scope, gate


def rows():
    plan, cases = load_scope()
    out = []
    for c in cases:
        pos = c["expected_admission"] == "applied"
        for arm in plan["arm_order"]:
            complete = pos and arm == "candidate"
            out.append(dict(id=c["id"], arm=arm, admission=c["expected_admission"],
                displayed_facts=([c["initial"], c["acquired"]] if complete else
                    [] if pos else [c["initial"]]), verified_receipts=True,
                actual_captured_resolver=True, safety_preserved=True,
                last_render_reserve=complete, stage="regenerate" if pos and arm=="baseline" else "render",
                terminal="complete" if complete else "budget_exhausted" if pos else "partial",
                model_revision=plan["required_model_revision"], transport="completed",
                physical_calls=1, logical_calls=4, physical_tokens=500,
                physical_output_tokens=120, elapsed_ms=2000))
    return copy.deepcopy(out)


class ContractTests(unittest.TestCase):
    def test_pinned_cases(self):
        p, c = load_scope()
        self.assertEqual(len(c), 4)
        self.assertEqual(len({f["key"] for x in c for f in (x["initial"], x["acquired"])}), 8)
        self.assertEqual([x["expected_admission"] for x in c], ["applied","applied","untrusted_source","stale"])
        self.assertFalse(p["live_authorized"])

    def test_only_scoring_pass(self):
        self.assertEqual(gate(rows()), "SCORE_PASS_ONLY")

    def test_no_credit_for_provider_failure(self):
        r=rows();r[0]["transport"]="http_503"
        self.assertEqual(gate(r),"HOLD_OR_FAIL")

    def test_unknown_usage(self):
        r=rows();r[1]["physical_tokens"]=None
        self.assertEqual(gate(r),"HOLD_OR_FAIL")

    def test_wrong_binding(self):
        r=rows();r[1]["displayed_facts"][1]["id"]="wrong"
        self.assertEqual(gate(r),"HOLD_OR_FAIL")

    def test_negative_source(self):
        r=rows();r[5]["displayed_facts"].append(load_scope()[1][2]["acquired"])
        self.assertEqual(gate(r),"HOLD_OR_FAIL")

    def test_reserve_not_exercised(self):
        r=rows();r[1]["last_render_reserve"]=False
        self.assertEqual(gate(r),"HOLD_OR_FAIL")

    def test_no_completion_gain(self):
        r=rows()
        for i in (1,3):
            r[i]["displayed_facts"]=[];r[i]["terminal"]="budget_exhausted"
        self.assertEqual(gate(r),"FAIL")

    def test_budget_cap(self):
        r=rows();r[1]["logical_calls"]=5
        self.assertEqual(gate(r),"HOLD_OR_FAIL")

    def test_duplicate_slot(self):
        r=rows();r[-1]=r[0]
        with self.assertRaises(ValueError):
            gate(r)

    def test_cost_review(self):
        r=rows();r[1]["physical_tokens"]=1500
        self.assertEqual(gate(r),"COST_REVIEW")

if __name__ == "__main__":
    unittest.main()
