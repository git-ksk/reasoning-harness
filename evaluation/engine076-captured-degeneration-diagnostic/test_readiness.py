import unittest
from unittest.mock import patch

import readiness as m


class ReadinessTests(unittest.TestCase):
    def setUp(self):
        self.head = "a" * 40
        self.pr = dict(headRefOid=self.head, statusCheckRollup=[
            dict(status="COMPLETED", conclusion="SUCCESS", name="ci")])
        self.runs = [dict(databaseId=k, headSha=v[0], conclusion=v[1],
                          attempt=1, status="completed")
                     for k, v in m.diagnostic.history_ids().items()]

    def report(self, **kw):
        args = dict(head=self.head, branch=m.BRANCH, clean=True, remote=self.head,
                    pr=self.pr, runs=self.runs)
        args.update(kw)
        return m.summarize(**args)

    def test_ready_is_not_admission(self):
        r = self.report()
        self.assertEqual(r["status"], "PREFLIGHT_READY")
        self.assertFalse(r["live_authorized"])
        self.assertFalse(r["quota_verified_by_this_report"])
        self.assertEqual(r["provider_calls"], 0)

    def test_drift_and_unfinished_ci_hold(self):
        for kw in ({"clean": False}, {"remote": "b"*40}, {"branch": "main"},
                   {"runs": self.runs[:-1]}, {"runs": self.runs + [self.runs[0]]},
                   {"runs": [dict(self.runs[0], attempt=2)] + self.runs[1:]},
                   {"pr": dict(self.pr, statusCheckRollup=[])},
                   {"pr": dict(self.pr, statusCheckRollup=[dict(status="IN_PROGRESS")])},
                   {"pr": dict(self.pr, statusCheckRollup=[dict(status="COMPLETED", conclusion="FAILURE")])}):
            with self.subTest(kw=kw):
                self.assertEqual(self.report(**kw)["status"], "HOLD")

    def test_static_plan_checked_once(self):
        with patch.object(m.diagnostic.old, "plan", wraps=m.diagnostic.old.plan) as old_plan:
            m.diagnostic.plan()
            self.assertEqual(old_plan.call_count, 1)


if __name__ == "__main__":
    unittest.main()
