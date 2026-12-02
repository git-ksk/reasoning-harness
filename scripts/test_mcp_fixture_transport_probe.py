import errno
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import mcp_fixture_transport_probe as probe


@unittest.skipUnless(os.name == "posix", "POSIX fixture probe")
class ProbeTests(unittest.TestCase):
    def test_unique_fixture_and_direct_exchange(self):
        with tempfile.TemporaryDirectory() as d:
            path = probe.create(Path(d) / "fixture.sh")
            with self.assertRaises(FileExistsError):
                probe.create(path)
            self.assertEqual(probe.observe(path), {"stage": "ok"})
            self.assertEqual(probe.observe(path, interpreter=True), {"stage": "ok"})

    def test_spawn_errno_retained_without_retry(self):
        with patch.object(probe.subprocess, "Popen",
                          side_effect=OSError(errno.ETXTBSY, "busy")) as spawn:
            self.assertEqual(probe.observe(Path("/not-used")),
                             {"stage": "spawn", "errno": errno.ETXTBSY,
                              "errno_name": "ETXTBSY"})
            self.assertEqual(spawn.call_count, 1)

    def test_nonzero_and_empty_output_are_distinct(self):
        with tempfile.TemporaryDirectory() as d:
            for name, body, stage in (("exit.sh", "#!/bin/sh\nexit 5\n", "exit"),
                                      ("empty.sh", "#!/bin/sh\nexit 0\n", "unexpected_output")):
                path = Path(d) / name
                path.write_text(body)
                path.chmod(0o700)
                self.assertEqual(probe.observe(path)["stage"], stage)

    def test_small_probe_preserves_each_observation_and_controls(self):
        r = probe.probe(2, 2)
        self.assertEqual(set(r["modes"]), set(probe.MODES))
        for v in r["modes"].values():
            self.assertEqual(v["observations"], 4)
            self.assertEqual(sum(v["stages"].values()), 4)
            self.assertEqual(len(v["non_success"]), 4 - v["stages"].get("ok", 0))
        self.assertEqual(r["controls"]["independent_closed_direct"]["stage"], "ok")
        self.assertEqual(r["controls"]["held_writable_interpreter"]["stage"], "ok")
        self.assertFalse(r["mcp_acceptance"])
        self.assertEqual(r["provider_calls"], 0)

    def test_linux_held_writable_control_is_diagnostic(self):
        if probe.platform.system() != "Linux":
            self.skipTest("Linux ETXTBSY control")
        with tempfile.TemporaryDirectory() as d:
            path = probe.create(Path(d) / "held.sh")
            fd = os.open(path, os.O_WRONLY)
            try:
                r = probe.observe(path)
                self.assertEqual((r["stage"], r["errno"]), ("spawn", errno.ETXTBSY))
                self.assertEqual(probe.observe(path, interpreter=True)["stage"], "ok")
            finally:
                os.close(fd)

    def test_invalid_budget_rejected(self):
        for args in ((0, 1), (1, 0), (17, 1), (1, 17)):
            with self.assertRaises(ValueError):
                probe.probe(*args)


if __name__ == "__main__":
    unittest.main()
