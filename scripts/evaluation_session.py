"""Transport-independent checkpoint journal, exercised with scripted responses only.

No provider client, credential access, network, or live authorization. A future
admitted transport must independently establish real HTTP evidence and pacing.
"""
from dataclasses import dataclass
import hashlib
import json
import os
from pathlib import Path

from evaluation_checkpoint import (
    CheckpointError, inspect_checkpoint, integer, need, request_identity, strict_json,
)
from evaluation_pair_probe import verify_saved, digest


@dataclass(frozen=True)
class SessionPlan:
    identity: str
    model: str
    slots: tuple
    max_attempts: int
    max_tokens: int
    max_output_tokens: int
    max_elapsed_ms: int
    reserve_ms: int


def build_plan(profile, observation, expected_sha256):
    """Bind the exact offline evidence, not arbitrary generated requests."""
    profile = Path(profile)
    p = strict_json(profile.read_bytes())
    saved = verify_saved(profile, observation, expected_sha256)
    by_id = {(r["case_id"], r["arm"]): r for r in saved["observations"]}
    cases = strict_json((profile.parent / p["cases"]).read_bytes())
    slots = []
    for c in cases:
        for arm in ("baseline", "candidate"):
            row = by_id[(c["id"], arm)]
            request = request_identity(row["record"]) if row["outcome"] == "request" else None
            slots.append((c["id"], arm, request))
    requests = [r for _, _, r in slots if r is not None]
    need(len(requests) == p["max_generation_calls"], "attempt_budget")
    # These are synthetic session reserves, not provider quota guarantees.
    return SessionPlan(
        digest(profile.read_bytes() + bytes.fromhex(expected_sha256)), p["model"], tuple(slots),
        len(requests), sum(r["request_bytes"] + r["request"]["max_tokens"] + 1024 for r in requests),
        sum(r["request"]["max_tokens"] for r in requests), len(requests) * 360000, 360000)


def encode(event):
    return (json.dumps(event, ensure_ascii=False, sort_keys=True, separators=(",", ":"),
                       allow_nan=False) + "\n").encode("utf-8")


def header(plan):
    return {"event": "session", "mode": "scripted_only", "plan_identity": plan.identity}


def summary(plan, raw):
    """Recheck all events, retaining ambiguous dispatch as an explicit HOLD."""
    need(isinstance(raw, bytes) and raw.endswith(b"\n"), "torn_or_empty_session")
    lines = [strict_json(line) for line in raw.splitlines()]
    need(lines and lines[0] == header(plan), "session_identity")
    index = attempts = tokens = output = elapsed = 0
    pending = None
    call_ids = set()
    stopped = None
    for event in lines[1:]:
        need(stopped is None and index < len(plan.slots), "event_after_terminal_or_complete")
        case, arm, req = plan.slots[index]
        need(isinstance(event, dict) and event.get("slot") == [case, arm], "slot_order")
        kind = event.get("event")
        if req is None:
            need(event == {"event": "blocked", "slot": [case, arm],
                           "reason": "NumericPrecisionExpansion"} and pending is None,
                 "blocked_slot_dispatched")
            index += 1
            continue
        if kind == "dispatch":
            need(pending is None and event == {"event": "dispatch", "slot": [case, arm],
                                               "record": req}, "duplicate_or_changed_dispatch")
            need(attempts + 1 <= plan.max_attempts
                 and tokens + req["request_bytes"] + req["request"]["max_tokens"] + 1024 <= plan.max_tokens
                 and output + req["request"]["max_tokens"] <= plan.max_output_tokens
                 and elapsed + plan.reserve_ms <= plan.max_elapsed_ms, "prospective_budget")
            attempts += 1
            pending = req
            continue
        need(pending is not None and kind in ("response", "failure")
             and set(event) == {"event", "slot", "record", "http"}, "terminal_without_dispatch")
        # Bind one request to the existing checkpoint schema and verify HTTP
        # identities. Unknown/invalid terminal evidence is never a completion.
        try:
            cp = inspect_checkpoint([req], [{"event": "dispatch", "record": req},
                                            {"event": kind, "record": event["record"]}],
                                    event["http"], model=plan.model)
        except (CheckpointError, KeyError, TypeError):
            # Preserve terminal evidence even when usage/schema/HTTP is
            # invalid. A conservative HOLD blocks every subsequent slot.
            pending = None
            stopped = "invalid_terminal_evidence"
            continue
        for e in event["http"]:
            if e["event"] == "attempt_start":
                need(e["call_id"] not in call_ids, "reused_call_id")
                call_ids.add(e["call_id"])
        pending = None
        if cp.interrupted is not None:
            stopped = cp.stop_reason
            continue
        need(len(cp.completed) == 1, "terminal_not_complete")
        tokens += cp.known_tokens
        output += cp.output_tokens
        elapsed += cp.elapsed_ms
        need(tokens <= plan.max_tokens and output <= plan.max_output_tokens
             and elapsed <= plan.max_elapsed_ms, "observed_budget")
        index += 1
    if pending is not None:
        stopped = "dispatch_without_terminal_record"
    return {"completed_slots": index, "attempts": attempts, "known_tokens": tokens,
            "output_tokens": output, "elapsed_ms": elapsed,
            "unknown_attempts": int(stopped is not None), "stop_reason": stopped,
            "status": "HOLD" if stopped or index < len(plan.slots) else "COMPLETE_SCRIPTED",
            "resume_possible": stopped is None and index < len(plan.slots),
            "provider_calls": 0, "live_authorized": False}


class Journal:
    """One writer, exclusive destination. Never opens an old archive for writes."""

    def __init__(self, path, plan, *, prior=None, prior_sha256=None):
        self.plan = plan
        self.path = Path(path)
        if prior is None:
            need(prior_sha256 is None, "unexpected_prior_digest")
            self.raw = encode(header(plan))
        else:
            raw = Path(prior).read_bytes()
            need(isinstance(prior_sha256, str) and hashlib.sha256(raw).hexdigest() == prior_sha256,
                 "prior_digest")
            need(summary(plan, raw)["resume_possible"], "resume_hold")
            self.raw = raw
        self.file = self.path.open("xb")
        try:
            self.file.write(self.raw)
            self.file.flush()
            os.fsync(self.file.fileno())
            # Ensure the journal's directory entry survives a process crash.
            if os.name == "posix":
                fd = os.open(self.path.parent, os.O_RDONLY)
                try:
                    os.fsync(fd)
                finally:
                    os.close(fd)
        except BaseException:
            self.file.close()
            raise

    def append(self, event):
        need(not self.file.closed, "journal_closed")
        raw = self.raw + encode(event)
        state = summary(self.plan, raw)
        try:
            self.file.write(raw[len(self.raw):])
            self.file.flush()
            os.fsync(self.file.fileno())
        except BaseException:
            # A partial/failed write is not a retryable append.
            self.file.close()
            raise
        self.raw = raw
        return state

    def close(self):
        self.file.close()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()
