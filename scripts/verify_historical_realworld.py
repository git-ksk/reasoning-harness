#!/usr/bin/env python3
"""Verify exact frozen realworld inputs and scoring without any live provider."""
from contextlib import contextmanager
import hashlib
import io
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BASE = "40491cf7c0d24bd64cabf2748d3efee09c7a1c6c"
SUITES = {
    "v2": "107c05dc3f2ffe20ea2116db84a69e57e85a1389",
    "v3": "7432710f61d747595cb8498aa2dea9e44d2ff7fb",
}


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


@contextmanager
def frozen_suite(version):
    commit = SUITES[version]
    suite = f"evaluation/engine07-realworld-{version}"
    workflow = f".github/workflows/engine07-realworld-{version}.yml"
    if git("diff", "--name-only", BASE, "--", suite):
        raise ValueError("historical suite changed: " + suite)
    if git("diff", "--name-only", commit, BASE, "--", suite, workflow):
        raise ValueError("frozen suite identity mismatch: " + suite)
    with tempfile.TemporaryDirectory(prefix="realworld-archive-") as tmp:
        root = Path(tmp).resolve()
        archive = git("archive", commit, suite, workflow)
        with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
            for member in tar.getmembers():
                target = (root / member.name).resolve()
                if not target.is_relative_to(root) or not (member.isfile() or member.isdir()):
                    raise ValueError("unsafe archive entry")
            tar.extractall(root)
        directory = root / suite
        for line in (directory / "manifest.sha256").read_text().splitlines():
            digest, path = line.split("  ", 1)
            target = (directory / path).resolve()
            if not target.is_relative_to(root) or hashlib.sha256(target.read_bytes()).hexdigest() != digest:
                raise ValueError("historical checksum mismatch: " + path)
        yield directory


def verify():
    for version in SUITES:
        with frozen_suite(version) as directory:
            env = {k: os.environ[k] for k in ("PATH", "SYSTEMROOT") if k in os.environ}
            env["PYTHONDONTWRITEBYTECODE"] = "1"
            subprocess.run([sys.executable, str(directory / "run.py"), "--validate-only"],
                           cwd=directory, env=env, check=True)
            subprocess.run([sys.executable, "-m", "unittest", "discover", "-s", str(directory),
                            "-p", "test_*.py", "-v"], cwd=directory, env=env, check=True)


if __name__ == "__main__":
    verify()
