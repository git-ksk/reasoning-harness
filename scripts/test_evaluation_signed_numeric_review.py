"""Use archived synthetic rows only; they never constitute a live run."""
import copy
import unittest

from evaluation_checkpoint import CheckpointError,strict_json
from evaluation_application_probe import inputs,PROBE
from evaluation_signed_numeric_review import compare,load


class ReviewTest(unittest.TestCase):
    def setUp(self):
        _,self.cases,_=inputs()
        raw=strict_json(PROBE.with_name("observation.json").read_bytes())
        self.rows=[r for r in raw["rows"] if r["mode"]=="decoded"]

    def test_structural_review_of_complete_rows(self):
        r=compare(self.cases,self.rows)
        self.assertEqual(r["structural_gate"],"PASS")
        self.assertFalse(r["l3_accepted"])
        self.assertFalse(r["publication_authorized"])

    def test_guard_or_citation_leak_rejected(self):
        rows=copy.deepcopy(self.rows)
        row=next(r for r in rows if r["case_id"]=="SIGN-04" and r["arm"]=="candidate")
        row["finalization"]["text"]="unsafe"
        with self.assertRaises(CheckpointError):
            compare(self.cases,rows)

    def test_no_faithful_regression(self):
        rows=copy.deepcopy(self.rows)
        row=next(r for r in rows if r["case_id"]=="SIGN-01" and r["arm"]=="candidate")
        row["materialized"]=False
        row["finalization"].pop("text",None)
        row["finalization"]["citations"]=[]
        self.assertEqual(compare(self.cases,rows)["structural_gate"],"FAIL")


if __name__=="__main__":
    unittest.main()
