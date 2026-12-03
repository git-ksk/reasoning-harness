"""Provider-free first-observation integrity and scoped semantic regression."""
import hashlib
from pathlib import Path
import unittest

from evaluation_checkpoint import strict_json
from evaluation_signed_numeric_review import load, compare

ROOT=Path(__file__).resolve().parents[1]/"evaluation/engine075-signed-numeric-live-v1-results"


class FirstObservation(unittest.TestCase):
    def test_manifest_and_saved_review(self):
        raw=(ROOT/"manifest.json").read_bytes()
        self.assertEqual(hashlib.sha256(raw).hexdigest(),"bdb2e2e05a56fee4e982a169c7d67f1bc9e4ae5e8318396247201071f8e5556b")
        manifest=strict_json(raw)
        self.assertEqual(manifest["run_id"],47157903109)
        self.assertEqual(manifest["artifact_id"],15751039857)
        self.assertEqual(manifest["run_attempt"],1)
        self.assertEqual(manifest["head"],"f4757b53c309a256d893c2f43e2052949fdf44a7")
        self.assertEqual(manifest["artifact_zip_sha256"],"90537e25a1a7530b88d97a8b2703f0377de6dc2895392f750bdcd4be66a15d27")
        self.assertEqual(len(manifest["files"]),26)
        self.assertEqual(set(manifest["files"]),{str(p.relative_to(ROOT)) for p in (ROOT/"first-observation").iterdir()}|{"core-review.json"})
        for name,digest in manifest["files"].items():
            self.assertEqual(hashlib.sha256((ROOT/name).read_bytes()).hexdigest(),digest)
        saved,cases,receipt,application,known,output=load(ROOT/"first-observation")
        report=strict_json((ROOT/"core-review.json").read_bytes())
        self.assertEqual((known,output),(4758,424))
        self.assertEqual((report["baseline"],report["candidate"]),(saved["baseline"],saved["candidate"]))
        self.assertEqual(report["head"],receipt["head"])
        self.assertEqual(report["run_id"],receipt["run_id"])
        self.assertEqual(report["structural_gate"],"PASS")
        self.assertEqual(compare(cases,report["rows"])["structural_gate"],"PASS")
        self.assertFalse(report["l3_accepted"])
        self.assertFalse(report["publication_authorized"])
        for c in cases:
            if c["expected_faithful"]:
                b=next(r for r in report["rows"] if r["case_id"]==c["id"] and r["arm"]=="baseline")
                a=next(r for r in report["rows"] if r["case_id"]==c["id"] and r["arm"]=="candidate")
                self.assertEqual(b["finalization"],a["finalization"])
