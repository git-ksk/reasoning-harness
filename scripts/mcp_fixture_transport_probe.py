#!/usr/bin/env python3
"""Provider-free OS fixture probe; observations are not MCP acceptance."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import errno
import json
import os
from pathlib import Path
import platform
import subprocess
import tempfile

BODY = b"#!/bin/sh\nIFS= read -r request || exit 3\nprintf '%s\\n' \"$request\"\n"
PAYLOAD = b"fixture-transport-probe\n"
ENV = {"PATH": "/usr/bin:/bin", "LC_ALL": "C"}
MODES = ("direct_fresh", "direct_precreated", "interpreter_fresh")


def observe(path, interpreter=False):
    argv = ["/bin/sh", str(path)] if interpreter else [str(path)]
    try:
        child = subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                 stderr=subprocess.PIPE, close_fds=True, env=ENV)
    except OSError as exc:
        return {"stage": "spawn", "errno": exc.errno,
                "errno_name": errno.errorcode.get(exc.errno, "UNKNOWN")}
    try:
        stdout, stderr = child.communicate(PAYLOAD, timeout=3)
    except subprocess.TimeoutExpired:
        child.kill()
        child.communicate()
        return {"stage": "exchange_timeout"}
    except OSError as exc:
        child.kill()
        child.wait()
        return {"stage": "exchange_io", "errno": exc.errno,
                "errno_name": errno.errorcode.get(exc.errno, "UNKNOWN")}
    if child.returncode:
        return {"stage": "exit", "returncode": child.returncode, "stderr_bytes": len(stderr)}
    if stdout != PAYLOAD:
        return {"stage": "unexpected_output", "stdout_bytes": len(stdout)}
    return {"stage": "ok"}


def create(path):
    # Unique exclusive creation, no shared paths, close before any normal spawn.
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o700)
    with os.fdopen(fd, "wb") as stream:
        stream.write(BODY)
    return path


def summarize(rows):
    return {"observations": len(rows),
            "stages": dict(sorted(Counter(row["stage"] for row in rows).items())),
            "spawn_errno": dict(sorted(Counter(row["errno_name"] for row in rows
                                               if row["stage"] == "spawn").items())),
            "non_success": [row for row in rows if row["stage"] != "ok"]}


def probe(workers=8, iterations=4):
    if not (1 <= workers <= 16 and 1 <= iterations <= 16):
        raise ValueError("bounded worker/iteration count required")
    if os.name != "posix":
        raise ValueError("POSIX fixture diagnostic only")
    with tempfile.TemporaryDirectory(prefix="reason-mcp-os-probe-") as tmp:
        root = Path(tmp)
        results = {}
        for mode in MODES:
            paths = [root / f"{mode}-{i}.sh" for i in range(workers * iterations)]
            if mode == "direct_precreated":
                for p in paths:
                    create(p)

            def run(p):
                if mode != "direct_precreated":
                    create(p)
                return observe(p, interpreter=mode == "interpreter_fresh")

            with ThreadPoolExecutor(max_workers=workers) as pool:
                rows = list(pool.map(run, paths))
            results[mode] = summarize(rows)

        # Independent positive/negative controls, not a retry of any failed trial.
        held = create(root / "held-open.sh")
        fd = os.open(held, os.O_WRONLY)
        try:
            held_direct = observe(held)
            held_interpreter = observe(held, interpreter=True)
        finally:
            os.close(fd)
        closed = observe(create(root / "closed-control.sh"))
    return {"schema": "reason-mcp-fixture-os-probe-v1",
            "platform": platform.system(), "workers": workers, "iterations": iterations,
            "modes": results, "controls": {"held_writable_direct": held_direct,
                                          "held_writable_interpreter": held_interpreter,
                                          "independent_closed_direct": closed},
            "limitations": ["OS/Python process probe, not the Rust adapter",
                            "communicate may combine stdin/stdout errors",
                            "no causal attribution of historical Transport errors",
                            "non-success observations are retained; no retries"],
            "provider_calls": 0, "mcp_acceptance": False}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--workers", type=int, default=8)
    parser.add_argument("--iterations", type=int, default=4)
    args = parser.parse_args()
    print(json.dumps(probe(args.workers, args.iterations), indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
