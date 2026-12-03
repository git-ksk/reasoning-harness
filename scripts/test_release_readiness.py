import json
import hashlib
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

    def test_exact_failed_job_never_hidden_by_successful_run_envelope(self):
        self.assertEqual(check([run()], [job(conclusion="failure")])["status"], "FAIL")
        self.assertEqual(check([run()], [job(conclusion="failure", head_sha="b"*40)])["status"], "HOLD")

    def test_success_from_previous_attempt_same_run_allowed(self):
        self.assertEqual(check([run(run_attempt=2)], [job()])["status"], "PASS")

    def test_hold_not_promoted_by_other_passes(self):
        self.assertEqual(readiness.overall([readiness.finding("PASS", "ok"),
                                            readiness.finding("HOLD", "external")]), "HOLD")
        self.assertEqual(readiness.overall([readiness.finding("HOLD", "external"),
                                            readiness.finding("FAIL", "bad")]), "FAIL")


class RemoteEvidenceTests(unittest.TestCase):
    def test_annotated_tag_uses_peeled_commit(self):
        refs = readiness.remote_ref_map(("b"*40 + "\trefs/tags/frozen\n" +
                                         SHA + "\trefs/tags/frozen^{}\n").encode())
        self.assertEqual(readiness.check_remote_pins(refs, {"frozen": SHA})["status"], "PASS")
        self.assertEqual(readiness.check_remote_pins(refs, {"frozen": "c"*40})["status"], "FAIL")
        self.assertEqual(readiness.check_remote_pins(refs, {"missing": SHA})["status"], "HOLD")

    def test_malformed_duplicate_remote_ref_rejected(self):
        line = SHA + "\trefs/heads/main\n"
        with self.assertRaises(ValueError):
            readiness.remote_ref_map((line * 2).encode())
        with self.assertRaises(ValueError):
            readiness.remote_ref_map(b"bad\trefs/heads/main\n")

    def test_missing_retirement_manifest_does_not_hide_other_findings(self):
        with patch.object(readiness, "git", return_value=b""), \
             patch.object(readiness, "check_remote_pins", return_value=readiness.finding("PASS", "ok")):
            self.assertEqual(readiness.historical_tag_checks(SHA)["reason"], "retirement_manifest_not_in_candidate")
        with patch.object(readiness, "git", return_value=b""), \
             patch.object(readiness, "check_remote_pins", return_value=readiness.finding("FAIL", "changed")):
            self.assertEqual(readiness.historical_tag_checks(SHA)["status"], "FAIL")

    def test_retired_replay_tags_are_checked_not_silently_ignored(self):
        explicit = {"baseline_commit": readiness.BASE, "retired": [
            {"disposition": "historical-fixed-checkout-replay",
             "trigger_tag": "eval-engine074-reference-v1", "trigger_commit": "b" * 40},
            {"disposition": "historical-realworld-frozen-replay",
             "trigger_tag": "engine07-realworld-development-v2-freeze", "trigger_commit": "c" * 40},
        ]}
        ledger = {"baseline_commit": readiness.BASE, "retired": []}

        def git(*args):
            if args[0] == "ls-tree":
                return b"present"
            if args[0] == "show":
                return json.dumps(explicit if "explicit-route" in args[1] else ledger).encode()
            if args[0] == "ls-remote":
                return b""
            raise AssertionError(args)

        with patch.object(readiness, "git", side_effect=git), \
             patch.object(readiness, "check_remote_pins", return_value=readiness.finding("PASS", "ok")) as check:
            readiness.historical_tag_checks(SHA)
            self.assertEqual(check.call_args.args[1]["eval-engine074-reference-v1"], "b" * 40)
            self.assertEqual(check.call_args.args[1]["engine07-realworld-development-v2-freeze"], "c" * 40)
        explicit["retired"][1]["trigger_tag"] = "unreviewed"
        with patch.object(readiness, "git", side_effect=git), self.assertRaises(ValueError):
            readiness.historical_tag_checks(SHA)

    def test_post_merge_requires_exact_current_remote_main(self):
        self.assertEqual(readiness.main_source_check({"refs/heads/main": SHA}, SHA)["status"], "PASS")
        self.assertEqual(readiness.main_source_check({"refs/heads/main": "b"*40}, SHA)["status"], "HOLD")
        self.assertEqual(readiness.main_source_check({}, SHA)["status"], "HOLD")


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

    def test_only_exact_reviewed_test_append_is_allowed(self):
        original = b"original test"
        appended = original + b"new test"
        def git(*args):
            if args[0] == "diff":
                if "--diff-filter=DMRTUXB" in args:
                    return b""
                return (readiness.RUNTIME + "\n" + readiness.MCP_TEST + "\n").encode()
            ref, path = args[1].split(":", 1)
            if path == readiness.RUNTIME:
                return b"exact-fix"
            if path == readiness.MCP_TEST:
                return original if ref == readiness.BASE else appended
            return b"unchanged"
        with patch.object(readiness, "git", side_effect=git), patch.object(
                readiness, "MCP_TEST_SHA256", hashlib.sha256(appended).hexdigest()):
            self.assertEqual(readiness.source_checks(SHA)["runtime_scope"]["status"], "PASS")
        with patch.object(readiness, "git", side_effect=git):
            self.assertEqual(readiness.source_checks(SHA)["runtime_scope"]["status"], "FAIL")

    def test_only_exact_cli_version_expectation_update_is_allowed(self):
        original = b"prefix " + readiness.CLI_OLD + b" suffix"
        updated = original.replace(readiness.CLI_OLD, readiness.CLI_NEW)
        def git(*args):
            if args[0] == "diff":
                if "--diff-filter=DMRTUXB" in args:
                    return b""
                return (readiness.RUNTIME + "\n" + readiness.CLI_TEST + "\n").encode()
            ref, path = args[1].split(":", 1)
            if path == readiness.RUNTIME:
                return b"exact-fix"
            if path == readiness.CLI_TEST:
                return original if ref == readiness.BASE else updated
            return b"unchanged"
        with patch.object(readiness, "git", side_effect=git):
            self.assertEqual(readiness.source_checks(SHA)["runtime_scope"]["status"], "PASS")
            updated += b"additional modification"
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
