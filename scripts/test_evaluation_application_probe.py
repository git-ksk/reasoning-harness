"""Regression checks of the pinned, offline Core application observation."""
import copy
import unittest

import evaluation_application_probe as app
from evaluation_checkpoint import CheckpointError, strict_json


class ApplicationEvidence(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.saved, cls.cases, cls.plans = app.inputs()
        raw = app.PROBE.with_name("observation.json").read_bytes()
        cls.digest = app.digest(raw)
        cls.evidence = strict_json(raw)
        cls.rows = cls.evidence["rows"]

    def check(self, rows):
        return app.verify_application(self.cases, self.plans, rows)

    def test_exact_archive_and_application_contract(self):
        self.assertEqual(self.digest, "14639e36f6e30f08b044c9c2078fd95d80c22178f566feb2f7544985c889f575")
        self.assertEqual(self.evidence["schema"], "engine075-offline-application-v1")
        self.assertEqual(self.evidence["baseline"], self.saved["baseline"])
        self.assertEqual(self.evidence["candidate"], self.saved["candidate"])
        self.assertEqual(self.evidence["wire_sha256"], app.WIRE_SHA)
        self.assertEqual(self.evidence["probe_sha256"], app.digest(app.PROBE.read_bytes()))
        self.assertEqual(self.check(self.rows), self.evidence["summary"])
        self.assertEqual(self.evidence["summary"], {"slots":12,"application_trials":60,
            "decoded_materialized":8,"adverse_candidate_trials_blocked":10,
            "provider_calls":0,"live_authorized":False})

    def test_duplicate_and_missing_trials_fail(self):
        for rows in (self.rows[:-1], [*self.rows[:-1], self.rows[0]]):
            with self.assertRaises(CheckpointError):
                self.check(rows)

    def test_request_drift_fails(self):
        rows = copy.deepcopy(self.rows)
        rows[0]["request"] = "{}"
        with self.assertRaises(CheckpointError):
            self.check(rows)

    def test_adverse_candidate_admission_fails(self):
        rows = copy.deepcopy(self.rows)
        row = next(r for r in rows if r["arm"] == "candidate" and r["case_id"] == "SIGN-04" and r["mode"] == "favorable")
        row["materialized"] = True
        with self.assertRaises(CheckpointError):
            self.check(rows)

    def test_withheld_text_or_citation_leak_fails(self):
        for key, value in (("text","unsupported"),("citations",[{"binding_id":"b1"}])):
            rows = copy.deepcopy(self.rows)
            row = next(r for r in rows if r["mode"] == "missing")
            row["finalization"][key] = value
            with self.assertRaises(CheckpointError):
                self.check(rows)

    def test_normal_output_and_citation_drift_fail(self):
        for key, value in (("text","unrelated"),("citations",[])):
            rows = copy.deepcopy(self.rows)
            row = next(r for r in rows if r["materialized"])
            row["finalization"][key] = value
            with self.assertRaises(CheckpointError):
                self.check(rows)


if __name__ == "__main__":
    unittest.main()
