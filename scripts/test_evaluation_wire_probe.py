"""Provider-free regression for pinned actual loopback wire evidence."""
import copy
import hashlib
import json
from pathlib import Path
import unittest

import evaluation_wire_probe as wire
from evaluation_checkpoint import CheckpointError, strict_json


class WireEvidence(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.saved = wire.verify_saved(wire.PROFILE, wire.ARCHIVE, wire.ARCHIVE_SHA)
        cls.cases = strict_json(wire.PROFILE.with_name("cases.json").read_bytes())
        path = wire.PROBE.with_name("observation.json")
        raw = path.read_bytes()
        cls.evidence = strict_json(raw)
        cls.raw_sha = hashlib.sha256(raw).hexdigest()
        cls.rows = cls.evidence["rows"]

    def check(self, rows):
        return wire.verify_rows(self.saved, self.cases, rows)

    def test_pinned_evidence_and_actual_wire_contract(self):
        self.assertEqual(self.raw_sha, "d730161c52e026d03df8f382d656dc5093598379460e66cb5227231f8d34aed3")
        self.assertEqual(self.evidence["schema"], "engine075-loopback-wire-v1")
        self.assertEqual(self.evidence["archived_observation_sha256"], wire.ARCHIVE_SHA)
        self.assertEqual(self.evidence["probe_sha256"], wire.sha(wire.PROBE.read_bytes()))
        self.assertEqual(self.evidence["loopback_requests"], 10)
        self.assertEqual(self.evidence["real_provider_calls"], 0)
        self.assertIs(self.evidence["live_authorized"], False)
        self.assertIs(self.evidence["scripted_usage_not_provider_usage"], True)
        self.assertEqual(self.check(copy.deepcopy(self.rows)), self.rows)

    def test_missing_or_duplicate_slot_rejected(self):
        for rows in (self.rows[:-1], [*self.rows[:-1], self.rows[0]]):
            with self.assertRaises(CheckpointError):
                self.check(copy.deepcopy(rows))

    def test_provider_schema_or_limit_change_rejected(self):
        for key, value in (("store", True), ("response_format", {"type":"text"}),
                           ("generation_config", {"max_output_tokens":2048})):
            rows = copy.deepcopy(self.rows)
            body = json.loads(rows[0]["wire_body"])
            body[key] = value
            rows[0]["wire_body"] = json.dumps(body)
            with self.assertRaises(CheckpointError):
                self.check(rows)

    def test_retry_or_unknown_usage_rejected(self):
        for key, value in (("provider_attempts", 2), ("usage", {}), ("finish_reason", None)):
            rows = copy.deepcopy(self.rows)
            rows[0]["response"][key] = value
            with self.assertRaises(CheckpointError):
                self.check(rows)

    def test_swapped_assessment_rejected(self):
        rows = copy.deepcopy(self.rows)
        rows[0]["response"]["text"] = next(r["response"]["text"] for r in rows
            if r["response"]["text"] != rows[0]["response"]["text"])
        with self.assertRaises(CheckpointError):
            self.check(rows)


if __name__ == "__main__":
    unittest.main()
