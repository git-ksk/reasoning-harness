import shutil
import tempfile
import unittest
from pathlib import Path

from verify_offline_observation import ARCHIVE, verify


class ArchiveTests(unittest.TestCase):
    def test_recheck_all_slots(self):
        self.assertEqual(verify(), {"status":"OFFLINE_PASS_ONLY","files":42,"slots":8,
                                    "identical_paired_prefixes":12,"provider_calls":0})

    def test_tamper_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            dest = Path(tmp) / "archive"
            shutil.copytree(ARCHIVE, dest)
            p = dest / "F01-candidate" / "result.json"
            p.write_bytes(p.read_bytes() + b" ")
            with self.assertRaisesRegex(ValueError, "hash mismatch"):
                verify(dest)

    def test_missing_file_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            dest = Path(tmp) / "archive"
            shutil.copytree(ARCHIVE, dest)
            (dest / "F04-baseline" / "result.trace.json").unlink()
            with self.assertRaisesRegex(ValueError, "hash mismatch"):
                verify(dest)
