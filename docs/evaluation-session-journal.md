# Prospective evaluation session journal (#641)

This provider-free component binds the pinned #642 request observation
and profile to an ordered paired slot plan, using the #633 checkpoint
validator for response/schema/HTTP identity and usage. It does not
implement a live provider adapter, metadata call, pacing, account
admission, or authorization. Synthetic HTTP events in the unit tests
are not actual HTTP evidence.

A new journal is exclusively created; every record is written and
fsynced before the caller proceeds. An I/O failure closes the writer.
A successful known prefix can be copied into a new journal only when
the supplied archive digest matches exactly. The old archive remains
unchanged. No dispatched but incomplete slot can be resent. Failed,
unknown-usage or invalid terminal evidence is retained and stops the
entire session. Torn or reordered records, duplicate dispatch and
duplicate cross-slot HTTP identities are rejected. A blocked slot
cannot be dispatched. This is a single-writer component; it does not
provide distributed execution locking or authenticate external archives.

The planned reservation is derived from the exact serialized request
bytes, output ceiling and conservative per-request overhead, and is
checked before every scripted dispatch. It is not a provider token
count or an authorization to use quota. The existing provider-specific
policy, actual token usage, global pacing, one-shot CI/key and billing
admission, explicit user approval, and independent response
materialization/scoring must be established before any L3 invocation.
The current pinned evidence and historic runners are not changed.

Run `PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s scripts -p test_evaluation_session.py -v`.
