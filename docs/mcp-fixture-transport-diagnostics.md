# MCP v1 fixture transport diagnosis (#465)

The frozen legacy adapter and its inline tests remain byte-identical.
The existing serial mandatory provider tests and opt-in Rust stress test
are unchanged. This separate provider-free OS probe classifies Python
subprocess launch failures (including errno), exchange timeouts, exits
and unexpected output. It compares three isolated fixture modes with
the same payload: freshly created executable scripts, pre-created
scripts, and scripts invoked through an explicit shell interpreter.
The writable-file-held control tests an OS launch constraint separately
from the independent closed-file control. On Linux a direct execute
of a file held open for writing is expected to report ETXTBSY; this
does not establish that the historical CI failure had that cause.

```sh
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s scripts -p test_mcp_fixture_transport_probe.py -v
PYTHONDONTWRITEBYTECODE=1 python3 scripts/mcp_fixture_transport_probe.py --workers 8 --iterations 4
```

The probe uses exclusive temporary paths, closed writers for normal
trials, a bounded worker count and no ambient provider credentials,
retry, sleep, network or runtime adapter modifications. Every observation
is counted. Python communicate may combine pipe errors; the probe
cannot see the Rust adapter's hidden errno or prove historical causality.
Its result is never a pass of MCP acceptance. The branch-only CI step
records Ubuntu observations, using the existing workflow and no model
calls. Normal CI runs the small deterministic unit checks. Root-cause
acceptance of #465 remains separate and requires evidence from the
actual affected adapter/environment.
