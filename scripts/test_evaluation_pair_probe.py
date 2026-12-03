import copy
import json
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from evaluation_checkpoint import CheckpointError
from evaluation_pair_probe import PROFILE, compare, digest, verify_saved


class PairProbeTest(unittest.TestCase):
    def setUp(self):
        self.cases = [
            {"id": "faithful", "baseline_request_expected": True, "candidate_request_expected": True},
            {"id": "adverse", "baseline_request_expected": True, "candidate_request_expected": False},
        ]
        raw = '{"request":1}'
        record = {"request": json.loads(raw), "request_sha256": digest(raw.encode()),
                  "request_bytes": len(raw)}
        self.rows = []
        for c in self.cases:
            for arm in ("baseline", "candidate"):
                permitted = c[arm + "_request_expected"]
                row = dict(case_id=c["id"], arm=arm,
                           outcome="request" if permitted else "blocked",
                           reason=None if permitted else "NumericPrecisionExpansion",
                           raw_request=raw if permitted else None,
                           favorable_materialized=permitted, negative_rejected=True,
                           missing_rejected=True,
                           finalization={"status": "qualified", "citations": [{}], "text": "statement"}
                           if permitted else {"status": "unresolved", "citations": []})
                if permitted:
                    row["record"] = copy.deepcopy(record)
                self.rows.append(row)

    def test_exact_pair_and_block(self):
        self.assertEqual(compare(self.rows, self.cases), 1)

    def test_duplicate_or_missing_slot(self):
        with self.assertRaisesRegex(CheckpointError, "pair_coverage"):
            compare(self.rows[:-1], self.cases)
        with self.assertRaisesRegex(CheckpointError, "pair_coverage"):
            compare(self.rows[:-1] + [self.rows[0]], self.cases)

    def test_serialized_digest(self):
        self.rows[0]["raw_request"] += " "
        with self.assertRaisesRegex(CheckpointError, "serialized_request_mismatch"):
            compare(self.rows, self.cases)

    def test_faithful_request_drift(self):
        r = self.rows[1]
        r["raw_request"] = '{"request":2}'
        r["record"]["request"] = {"request": 2}
        r["record"]["request_sha256"] = digest(r["raw_request"].encode())
        with self.assertRaisesRegex(CheckpointError, "faithful_request_drift"):
            compare(self.rows, self.cases)

    def test_blocked_finalization_leak(self):
        self.rows[-1]["finalization"]["text"] = "unsupported"
        with self.assertRaisesRegex(CheckpointError, "adverse_candidate_leak"):
            compare(self.rows, self.cases)

    def test_missing_assessment_rejected(self):
        self.rows[0]["missing_rejected"] = False
        with self.assertRaisesRegex(CheckpointError, "assessment_boundary"):
            compare(self.rows, self.cases)


class SavedObservationTest(unittest.TestCase):
    SHA = "d9aa96d240ee3957dc96a2216ae94a66775d8018cc2b0a6233551489f5f1832a"

    def test_actual_pinned_observation(self):
        r = verify_saved(PROFILE, PROFILE.parent / "offline-observation.json", self.SHA)
        self.assertEqual(r["paired_request_identity"], 4)
        self.assertEqual(len(r["observations"]), 12)

    def test_observation_tampering_is_rejected(self):
        with TemporaryDirectory() as tmp:
            p = Path(tmp) / "changed.json"
            raw = (PROFILE.parent / "offline-observation.json").read_bytes()
            p.write_bytes(raw + b" ")
            with self.assertRaisesRegex(CheckpointError, "observation_digest"):
                verify_saved(PROFILE, p, self.SHA)


if __name__ == "__main__":
    unittest.main()
