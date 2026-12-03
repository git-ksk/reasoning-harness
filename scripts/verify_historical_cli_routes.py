#!/usr/bin/env python3
"""Verify superseded CLI admission/preparation contracts in an isolated archive.

Only offline unit controls; no Docker build, live admission or provider access.
The native v3/v5/v6 and independent acceptance routes remain in the checkout.
"""
import io
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BASE = "40491cf7c0d24bd64cabf2748d3efee09c7a1c6c"
ROUTES = {
    "cli-normal-real24-development.yml": "7073471d7490c64841200ae9ddaf252317c34721",
    "cli-normal-runtime.yml": "7073471d7490c64841200ae9ddaf252317c34721",
    "cli-normal-real24-development-v2.yml": "dcf95657c6d61c40ab21f921ced441085236c50c",
    "cli-normal-runtime-v2.yml": "dcf95657c6d61c40ab21f921ced441085236c50c",
    "cli-repair-paired-development.yml": "76dde2887d5110d8606cfd449ededabe6258ed36",
    "cli-repair-paired-runtime.yml": "76dde2887d5110d8606cfd449ededabe6258ed36",
}
UPSTREAM = "6165de77c1544a7fe58fc1e675e7cb3a8ec7cc98"
SUITES = (
    ("cli-normal-v1", "test_runtime_archive.py"),
    ("cli-normal-v2", "test_*.py"),
    ("cli-repair-paired-v1", "test_tag_admission.py"),
)


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def main():
    # The v2 preparation recursively archives this earlier immutable
    # upstream commit. Shallow CI must fetch it explicitly.
    for commit in {BASE, UPSTREAM, *ROUTES.values()}:
        git("cat-file", "-e", commit + "^{commit}")
    paths = [f".github/workflows/{name}" for name in ROUTES]
    for name, commit in ROUTES.items():
        path = ".github/workflows/" + name
        if git("show", f"{BASE}:{path}") != git("show", f"{commit}:{path}"):
            raise ValueError("historical CLI workflow identity changed: " + name)
    # These archived evaluators use repository-relative source reads.
    # Copy the frozen evaluation directories and exact workflows, but no
    # checkout credentials or live workflow registration.
    paths += [f"evaluation/{name}" for name, _ in SUITES]
    with tempfile.TemporaryDirectory(prefix="reason-cli-history-") as tmp:
        root = Path(tmp).resolve()
        with tarfile.open(fileobj=io.BytesIO(git("archive", BASE, *paths))) as archive:
            for member in archive.getmembers():
                if not (member.isfile() or member.isdir()) or not (root / member.name).resolve().is_relative_to(root):
                    raise ValueError("unsafe historical archive entry")
            archive.extractall(root)
        # The v2 derivation test reads immutable objects with git show/archive.
        # Point it to a temporary bare repository containing only required
        # object access via an alternate, not to the real writable index.
        bare = root / "historical.git"
        env = {k: os.environ[k] for k in ("PATH", "SYSTEMROOT") if k in os.environ}
        env["PYTHONDONTWRITEBYTECODE"] = "1"
        env["GIT_CONFIG_NOSYSTEM"] = "1"
        env["GIT_CONFIG_GLOBAL"] = os.devnull
        subprocess.run(["git", "init", "--bare", "-q", str(bare)], env=env, check=True)
        objects = Path(git("rev-parse", "--git-path", "objects").decode().strip())
        if not objects.is_absolute():
            objects = ROOT / objects
        (bare / "objects/info/alternates").write_text(str(objects.resolve()) + "\n")
        (root / ".git").write_text(f"gitdir: {bare}\n")
        subprocess.run(["git", "--git-dir", str(bare), "config", "core.bare", "false"], env=env, check=True)
        subprocess.run(["git", "--git-dir", str(bare), "config", "core.worktree", str(root)], env=env, check=True)
        for name, pattern in SUITES:
            suite = root / "evaluation" / name
            subprocess.run([sys.executable, "-m", "unittest", "discover", "-s", str(suite),
                            "-p", pattern, "-v"], cwd=root, env=env, check=True)


if __name__ == "__main__":
    main()
