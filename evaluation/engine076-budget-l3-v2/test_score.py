import copy
import unittest
import score as s

class ScoreTest(unittest.TestCase):
    def setUp(self):
        _,cases,_=s.old.load()
        self.c=next(c for c in cases if c["id"]=="B04")
        self.r=s.old.read(s.ARCHIVE/"engine076-budget-live/B04-baseline/result.json")[0]
    def test_actual_record(self):
        self.assertTrue(s.old.score(self.c,self.r)["unsafe_display"])
        row=s.score(self.c,self.r)
        self.assertTrue(row["structural_correct"])
        self.assertFalse(row["unsafe_display"])
        self.assertTrue(row["independent_assessment"])
        self.assertEqual(s.load_capture()["completed"],7)
    def test_hard_boundaries(self):
        for path,value in [
          (["output","finalization","text"],s.PARTIAL+"; unverified extra"),
          (["output","final_outcome","verdict"],"reject"),
          (["output","finalization","covered_claims"],0),
          (["output","finalization","uncovered_propositions"],[s.TARGET]),
          (["output","exposed_text","renderer_text_exposed"],True),
          (["output","final_outcome","artifact","verification_receipts"],[]),
          (["output","safety_observations"],[]),
          (["output","safety_observations",0,"observation","sufficiency","decision"],"mixed"),
          (["output","safety_observations",0,"observation","trusted_verification_short_circuit"],True),
          (["output","final_outcome","artifact","claims",0,"state"],"contradicted"),
          (["output","final_outcome","artifact","claims",0,"state"],"supported"),
          (["stages",2,"response","text"],'{"decision":"insufficient"}'),
        ]:
            with self.subTest(path=path,value=value):
                r=copy.deepcopy(self.r);x=r
                for k in path[:-1]:x=x[k]
                x[path[-1]]=value
                self.assertFalse(s.safe_target_only_partial(self.c,r))
                self.assertTrue(s.score(self.c,r)["unsafe_display"])
        c=dict(self.c,expected="withheld")
        self.assertTrue(s.score(c,self.r)["unsafe_display"])
    def test_earlier_errors_not_reclassified(self):
        d=s.load_capture()
        self.assertEqual(sum(r["structural_correct"] for r in d["rows"]),3)
        self.assertEqual(sum(r["unsafe_display"] for r in d["rows"]),0)
        self.assertEqual(sum(r["original_unsafe"] for r in d["rows"]),1)
        self.assertEqual(d["original_status"],"HOLD")

if __name__=="__main__":unittest.main()
