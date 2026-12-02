# Offline checkpoint validation and bounded resume (#633)

This maintenance component extracts the minimal read-only checkpoint checks shared by
the reference-client evaluation successors. It is not a new evaluator, scorer,
provider adapter, execution receipt, live dispatcher, or replacement for the
historical runners.

## Reproduce (no credentials or network)

```sh
PYTHONDONTWRITEBYTECODE=1 python3 scripts/engine074_checkpoint_replay.py
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s scripts -p test_evaluation_checkpoint.py -v
```

## Scope and reuse

The 0.7.4 runners already provide durable append-and-sync journals, create-only
result artifacts, immutable plan and request pins, provider-attempt telemetry,
stage replay, billing-disabled credential admission, quota/pacing and one-shot CI
controls. The operational retry and parallel-runner-policy helpers separately
cover bounded case retry and provider-specific pacing. Preserve them, including
all historical run outcomes. Do not automatically apply case retry to stage
dispatches whose outcome is uncertain.

The shared `evaluation_checkpoint.py` checks the ordered request identity
(stage, complete request including model settings and schema, pinned serialized
request digest and byte length), journal transitions and HTTP-attempt evidence,
response shape and usage. It deliberately does not reserialize Rust requests to
pretend to reproduce their byte digest. The caller must supply independently
pinned request identities, trusted plan/fixture/runtime/client identifiers and
archive digests. The reference adapter binds those inputs to the original
manifest and policy SHA-256 pins and verifies the archived artifacts; it never
uses an unverified journal as the source of a prospective plan.

The response check only accepts the closed string/array schema subset used in the
reference client. Unknown schema keywords/types fail closed. No general-purpose
JSON Schema validator or parallel reasoning/quality judgment is introduced.

An interrupted or failed dispatch remains terminal and is not a candidate for
automatic resend. A missing or damaged journal is not an empty journal.
The planner selects only a contiguous, explicitly allowed undispatched suffix;
completed responses stay unchanged. The caller must account for previously
consumed time, calls, total and output tokens and reserve unknown consumption.
Output ceilings for prospective stages are taken from the pinned requests, and
prior physical attempts require explicit known output accounting. The original
terminal reason is preserved; a torn dispatch receives a distinct local stop code. Provider-specific
admission and concurrency controls remain required in a separately approved
future live runner; this module alone cannot prevent concurrent external writers
or grant live authorization. It is a read-only validator, not a new journal writer.
A future integration must retain durable pre-dispatch journaling, atomic
single-writer/execution admission and exact runtime request regeneration.

## Historical L2 replay

- Run 46701549933: the L3-02 qualification HTTP 503 remains interrupted with one
  unknown-usage attempt, 729 known tokens in that arm and the original 7,397
  unknown-token reserve. No resend permission is inferred.
- Run 46761785316: both L3-06/07 have three valid completed stages (binding,
  qualification, translation); exactly the previously undispatched assessment
  per arm is identified against the archived prospective request digest.
- Run 46768998395: both completed prefixes match the archived successor
  byte-for-byte at the parsed-record level, except the original replay marker.
  Both new assessment journals reconcile with their saved results. No remaining
  stage in those successor arms is eligible for resume.
- Historical aggregate accounting (35 attempts, 29,230 known tokens and one
  unknown attempt before the successor) remains unchanged. The historical
  attestation is expired; no new authorization is produced.

The common component is shared by the replay adapter across both arms and the
failed arm; no historical runner or scores are rewritten. The benefit is a single
place for ordered checkpoint validation and bounded selection, not a reduction in
historical line count. Future live integration and actual setup-time savings are
not measured here. All new validation is L1/L2, with zero generation or metadata
requests; independent gates #531/#620 remain unchanged.
