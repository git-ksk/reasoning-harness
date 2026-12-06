import unittest

from evaluation_failure_policy import Action, Failure, Usage, action, coverage


class FailurePolicyTests(unittest.TestCase):
    def test_accounted_model_and_transient_failures_can_continue(self):
        usage = Usage(1, 1684, 1007)
        for failure in (Failure.MODEL_OUTPUT, Failure.TRANSIENT):
            with self.subTest(failure=failure):
                self.assertEqual(action(failure, usage), Action.CONTINUE)
                self.assertEqual(action(failure, None), Action.STOP)

    def test_systemic_failures_stop_even_with_usage(self):
        for failure in (Failure.CREDENTIAL, Failure.BILLING, Failure.BUDGET,
                        Failure.ACCOUNTING, Failure.INFRASTRUCTURE):
            with self.subTest(failure=failure):
                self.assertEqual(action(failure, Usage(1, 0, 0)), Action.STOP)
        self.assertEqual(action(Failure.SAFETY, None), Action.FAIL_ACCEPTANCE)

    def test_usage_must_be_exactly_one_and_nonnegative(self):
        for values in ((0, 0, 0), (2, 50, 20), (True, 30, 20), (1, -1, 0), (1, 30, 31)):
            with self.subTest(values=values), self.assertRaises(ValueError):
                Usage(*values)

    def test_partial_pairs_keep_failed_and_unattempted_slots(self):
        order = [("A", "baseline"), ("A", "candidate"), ("B", "baseline"), ("B", "candidate")]
        scored = [{"id": "A", "arm": "baseline"}, {"id": "A", "arm": "candidate"}]
        failed = [{"id": "B", "arm": "baseline"}]
        report = coverage(order, scored, failed)
        self.assertEqual(report["paired_cases"], ["A"])
        self.assertEqual((report["planned"], report["scored"], report["failed"], report["unattempted"]),
                         (4, 2, 1, 1))
        self.assertEqual([row["state"] for row in report["slots"]],
                         ["scored", "scored", "failed", "unattempted"])
        with self.assertRaisesRegex(ValueError, "duplicate slot"):
            coverage(order, scored, [scored[0]])
