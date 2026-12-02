import copy
import datetime as dt
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

import abstention_diagnostics as archive
import engine074_checkpoint_replay as replay
from evaluation_checkpoint import (
    CheckpointError, attestation_current, bounded_candidates, inspect_checkpoint,
    read_journal, request_identity,
)


class Checkpoints(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        root = archive.ROOT
        folder = root / archive.TRANSFORM / "prior-resume"
        stem = folder / "L3-06-candidate"
        cls.expected = [request_identity(s) for s in archive.load(
            root / archive.SUCCESSOR / "offline/L3-06.json")["stages"]]
        cls.journal = [json.loads(line) for line in stem.with_suffix(".stages.jsonl").read_text().splitlines()]
        cls.http = [json.loads(line) for line in stem.with_suffix(".http.jsonl").read_text().splitlines()]
        cls.model = "gemini-3.5-flash-lite"

    def inspect(self, expected=None, journal=None, http=None):
        return inspect_checkpoint(self.expected if expected is None else expected,
                                  self.journal if journal is None else journal,
                                  self.http if http is None else http, model=self.model)

    def candidates(self, cp, **overrides):
        return bounded_candidates(cp, **{
            "allowed": {"assessment"}, "max_attempts": 4, "max_tokens": 32192,
            "max_elapsed_ms": 2700000, "max_output_tokens": 4096, "new_token_reserve": 7000,
            "new_elapsed_reserve_ms": 360000, "unknown_token_reserve": 7397,
            "unknown_elapsed_reserve_ms": 360000, "unknown_output_reserve": 1024, **overrides})

    def test_historical_replay(self):
        result = replay.replay()
        self.assertEqual(result["historical_candidate_count"], 2)
        for c in result["controls"]:
            self.assertEqual(c["completed_prefix"], ["binding", "qualification", "translation"])
            self.assertEqual(c["historically_undispatched"], ["assessment"])
            self.assertEqual(c["current_remaining_in_archived_successor"], [])
        self.assertEqual(result["historical_503"]["unknown_attempts"], 1)
        self.assertFalse(result["historical_503"]["resend_allowed"])
        self.assertFalse(result["live_authorized"])
        self.assertEqual(result["live_dispatches"], 0)

    def test_exact_completed_prefix(self):
        cp = self.inspect()
        self.assertEqual(len(cp.completed), 3)
        self.assertEqual(cp.attempts, 3)
        self.assertEqual(cp.unknown_attempts, 0)
        self.assertEqual(self.candidates(cp), ("assessment",))
        self.assertEqual(self.candidates(cp, allowed=set()), ())

    def test_duplicate_dispatch(self):
        with self.assertRaises(CheckpointError):
            self.inspect(journal=[self.journal[0], *self.journal])

    def test_duplicate_response(self):
        with self.assertRaises(CheckpointError):
            self.inspect(journal=[*self.journal[:2], self.journal[1], *self.journal[2:]])

    def test_changed_request_and_model(self):
        for mutate in ("request", "request_sha256", "request_bytes"):
            expected = copy.deepcopy(self.expected)
            expected[0][mutate] = {"request": {}, "request_sha256": "a"*64,
                                    "request_bytes": 999}[mutate]
            with self.assertRaises(CheckpointError):
                self.inspect(expected=expected)
        with self.assertRaises(CheckpointError):
            inspect_checkpoint(self.expected, self.journal, self.http, model="different")

    def test_changed_schema_and_invalid_response(self):
        expected = copy.deepcopy(self.expected)
        expected[0]["request"]["output_format"]["schema"]["required"] = []
        with self.assertRaises(CheckpointError):
            self.inspect(expected=expected)
        for invalid in ("{}", '{"target_binding":"unknown","relation_binding":"exact"}',
                        '{"target_binding":"exact","target_binding":"different","relation_binding":"exact"}'):
            journal = copy.deepcopy(self.journal)
            journal[1]["record"]["response"]["text"] = invalid
            with self.assertRaises(CheckpointError):
                self.inspect(journal=journal)

    def test_interrupted_dispatch_is_never_resent(self):
        cp = self.inspect(journal=self.journal[:3], http=self.http[:3])
        self.assertEqual(cp.interrupted, "qualification")
        self.assertEqual(cp.unknown_attempts, 1)
        self.assertEqual(cp.stop_reason, "dispatch_without_terminal_record")
        self.assertEqual(cp.undispatched, ("translation", "assessment"))
        with self.assertRaisesRegex(CheckpointError, "ambiguous_dispatch_hold"):
            self.candidates(cp, allowed={"translation", "assessment"})

    def test_undispatched_unsupported_schema(self):
        expected = copy.deepcopy(self.expected)
        expected[-1]["request"]["output_format"]["schema"]["properties"]["support"]["pattern"] = ".*"
        with self.assertRaisesRegex(CheckpointError, "unsupported_schema"):
            self.inspect(expected=expected)

    def test_missing_stage_journal(self):
        with self.assertRaisesRegex(CheckpointError, "missing_stage_journal"):
            inspect_checkpoint(self.expected, None, self.http, model=self.model)

    def test_http_missing_and_duplicate(self):
        for http in ([], self.http[:-1], self.http + self.http[:3]):
            with self.assertRaises(CheckpointError):
                self.inspect(http=http)

    def test_missing_usage_not_zero(self):
        journal = copy.deepcopy(self.journal)
        journal[1]["record"]["response"]["usage"]["total_tokens"] = None
        with self.assertRaisesRegex(CheckpointError, "unknown_usage"):
            self.inspect(journal=journal)

    def test_budget_exhaustion_and_unknown_reserve(self):
        cp = self.inspect()
        for kw in ({"max_attempts": 3}, {"max_tokens": 7000},
                   {"max_elapsed_ms": 360000}, {"max_output_tokens": 1024},
                   {"historical_unknown": 1, "historical_attempts": 1, "historical_output_tokens": 0, "unknown_output_reserve": 0},
                   {"historical_unknown": 1, "unknown_token_reserve": 0},
                   {"historical_attempts": 1}, {"historical_tokens": 31000},
                   {"historical_elapsed_ms": 2600000}):
            with self.assertRaises(CheckpointError):
                self.candidates(cp, **kw)
        with self.assertRaises(CheckpointError):
            self.candidates(cp, historical_unknown=1, historical_attempts=1, historical_output_tokens=0,
                            max_attempts=5, max_tokens=9000)

    def test_budget_reservation_and_scope(self):
        cp = self.inspect()
        with self.assertRaisesRegex(CheckpointError, "historical_output_missing"):
            self.candidates(cp, historical_attempts=1, max_attempts=5)
        with self.assertRaisesRegex(CheckpointError, "new_token_reserve_below_output_limit"):
            self.candidates(cp, new_token_reserve=1)
        with self.assertRaisesRegex(CheckpointError, "authorization_scope"):
            self.candidates(cp, allowed="assessment")
        self.assertEqual(self.candidates(cp, historical_attempts=1, historical_unknown=1,
                                         historical_output_tokens=0, max_attempts=5), ("assessment",))

    def test_stale_or_paid_attestation(self):
        att = {"checked_utc": "2026-01-01T00:00:00+00:00",
               "expires_utc": "2026-01-01T01:00:00+00:00",
               "billing_enabled": False, "pages_complete": True}
        now = dt.datetime(2026, 1, 1, 0, 30, tzinfo=dt.timezone.utc)
        self.assertTrue(attestation_current(att, now))
        self.assertFalse(attestation_current(att, now + dt.timedelta(hours=1)))
        self.assertFalse(attestation_current({**att, "billing_enabled": True}, now))
        self.assertFalse(attestation_current({**att, "pages_complete": False}, now))

    def test_missing_torn_tampered_journal(self):
        with tempfile.TemporaryDirectory() as directory:
            p = Path(directory) / "journal"
            data = b'{"event":"dispatch"}'
            sha = hashlib.sha256(data).hexdigest()
            with self.assertRaises(CheckpointError):
                read_journal(p, sha)
            p.write_bytes(data)
            with self.assertRaisesRegex(CheckpointError, "interrupted_write"):
                read_journal(p, sha)
            p.write_bytes(data + b"\n")
            with self.assertRaisesRegex(CheckpointError, "journal_digest"):
                read_journal(p, sha)

    def test_no_mutation(self):
        snapshot = copy.deepcopy((self.expected, self.journal, self.http))
        self.inspect()
        self.assertEqual((self.expected, self.journal, self.http), snapshot)


if __name__ == "__main__":
    unittest.main()
