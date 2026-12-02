import unittest
from unittest.mock import patch

import release_readiness as readiness


SHA = "a" * 40
PATH = ".github/workflows/ci.yml"
GATES = {PATH: {"rust"}}


def run(**kwargs):
    return {"path": PATH, "head_sha": SHA, "event": "pull_request",
            "head_branch": "candidate", "run_number": 5, "id": 12,
            "run_attempt": 1, "status": "completed", "conclusion": "success", **kwargs}


def job(**kwargs):
    return {"name": "rust", "run_id": 12, "head_sha": SHA,
            "run_attempt": 1, "status": "completed", "conclusion": "success", **kwargs}


def check(runs, jobs):
    return readiness.check_runs(runs, lambda _: jobs, SHA, "candidate",
                                "pull_request", GATES)[PATH]


class RunTests(unittest.TestCase):
    def test_exact_run_and_job(self):
        self.assertEqual(check([run()], [job()])["status"], "PASS")

    def test_wrong_sha_event_branch_and_workflow_hold(self):
        for r in (run(head_sha="b"*40), run(event="push"), run(head_branch="other"),
                  run(path=".github/workflows/other.yml")):
            with self.subTest(r=r):
                self.assertEqual(check([r], [job()])["reason"], "missing_exact_run")

    def test_newer_failure_not_hidden_by_success(self):
        self.assertEqual(check([run(), run(id=13, run_number=6, conclusion="failure")],
                               [job()])["status"], "FAIL")

    def test_cancelled_skipped_and_pending_never_pass(self):
        for r in (run(conclusion="cancelled"), run(conclusion="skipped"),
                  run(status="in_progress", conclusion=None)):
            self.assertEqual(check([r], [job()])["status"], "HOLD")

    def test_missing_duplicate_and_unreviewed_jobs_hold(self):
        for jobs in ([], [job(), job()], [job(name="unreviewed")]):
            self.assertEqual(check([run()], jobs)["reason"], "missing_duplicate_or_unreviewed_jobs")

    def test_bad_job_identity_or_result_hold(self):
        for j in (job(head_sha="b"*40), job(run_id=99), job(run_attempt=2),
                  job(conclusion="skipped"), job(status="in_progress")):
            self.assertEqual(check([run()], [j])["status"], "HOLD")

    def test_success_from_previous_attempt_same_run_allowed(self):
        self.assertEqual(check([run(run_attempt=2)], [job()])["status"], "PASS")

    def test_hold_not_promoted_by_other_passes(self):
        self.assertEqual(readiness.overall([readiness.finding("PASS", "ok"),
                                            readiness.finding("HOLD", "external")]), "HOLD")
        self.assertEqual(readiness.overall([readiness.finding("HOLD", "external"),
                                            readiness.finding("FAIL", "bad")]), "FAIL")


class SourceTests(unittest.TestCase):
    def test_scope_check_uses_exact_candidate_git_objects(self):
        # Actual source objects are fetched by caller/CI, never untrusted
        # current working tree contents.
        old_manifest = b'version = "0.7.4"'
        old_lock = b'name = "reasoning-harness-core"\nversion = "0.7.4"'

        def git(*args):
            if args[0] == "diff":
                return readiness.RUNTIME.encode() + b"\n" if "--diff-filter=DMRTUXB" not in args else b""
            ref, path = args[1].split(":", 1)
            if path == readiness.RUNTIME:
                return b"exact-fix"
            return old_manifest if path == readiness.MANIFEST else old_lock

        with patch.object(readiness, "git", side_effect=git):
            result = readiness.source_checks(SHA)
        self.assertEqual(result["runtime_scope"]["status"], "PASS")
        self.assertEqual(result["version"]["status"], "HOLD")

        def tampered(*args):
            if args[0] == "show" and args[1] == SHA + ":" + readiness.RUNTIME:
                return b"unreviewed"
            return git(*args)

        with patch.object(readiness, "git", side_effect=tampered):
            self.assertEqual(readiness.source_checks(SHA)["runtime_scope"]["status"], "FAIL")

    def test_frozen_evidence_tamper_fails(self):
        def git(*args):
            if "--diff-filter=DMRTUXB" in args:
                return b"evaluation/original.json\n"
            if args[0] == "diff":
                return b""
            return b'unchanged'

        with patch.object(readiness, "git", side_effect=git):
            self.assertEqual(readiness.source_checks(SHA)["historical_evidence"]["status"], "FAIL")

    def test_pr_identity_mismatch_rejected_before_source(self):
        pull = {"head": {"sha": "b"*40, "repo": {"full_name": readiness.REPO}},
                "base": {"ref": "main"}}
        with patch.object(readiness, "gh", return_value=pull), self.assertRaisesRegex(ValueError, "PR source identity mismatch"):
            readiness.report(643, SHA)


if __name__ == "__main__":
    unittest.main()
