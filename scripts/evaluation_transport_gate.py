"""Narrow, provider-free admission and transport coordination for #642.

No CI credential binding, external network implementation or live authorization.
The existing Google adapter wire archive is the only accepted request set.
"""
import datetime as dt
import hashlib
import time
from pathlib import Path

from evaluation_checkpoint import need, strict_json
from evaluation_session import Journal, build_plan, summary
from evaluation_wire_probe import PROFILE, ARCHIVE, ARCHIVE_SHA, verify_rows, verify_saved

ROOT = Path(__file__).resolve().parents[1]
WIRE = ROOT / "evaluation/engine075-signed-numeric-wire-v1/observation.json"
WIRE_SHA = "d730161c52e026d03df8f382d656dc5093598379460e66cb5227231f8d34aed3"
MODEL = "gemini-3.5-flash-lite"
MAX_AGE_SECONDS = 900
RESERVE_REQUESTS = 100
MIN_INTERVAL = 30


def sha(data):
    return hashlib.sha256(data).hexdigest()


def pinned_plan():
    raw = WIRE.read_bytes()
    need(sha(raw) == WIRE_SHA, "wire_digest")
    saved = verify_saved(PROFILE, ARCHIVE, ARCHIVE_SHA)
    cases = strict_json(PROFILE.with_name("cases.json").read_bytes())
    evidence = strict_json(raw)
    need(evidence["live_authorized"] is False and evidence["real_provider_calls"] == 0,
         "offline_wire_required")
    rows = verify_rows(saved, cases, evidence["rows"])
    wire = {(r["case_id"], r["arm"]): r for r in rows}
    plan = build_plan(PROFILE, ARCHIVE, ARCHIVE_SHA)
    need(plan.model == MODEL and len(plan.slots) == 12 and plan.max_attempts == 10,
         "slot_count")
    for case, arm, request in plan.slots:
        slot = (case, arm)
        need((slot in wire) == (request is not None), "wire_slot")
        if request is not None:
            row = wire[slot]
            need(row["model_request_sha256"] == request["request_sha256"]
                 and sha(row["wire_body"].encode()) == row["wire_sha256"]
                 and row["wire_bytes"] <= 16000, "wire_pin")
    return plan, wire


def fresh_quota(attestation, now):
    """Validate the proposed attestation contract, not its authenticity."""
    need(now.tzinfo is not None, "utc_required")
    checked = dt.datetime.fromisoformat(attestation["checked_utc"])
    expires = dt.datetime.fromisoformat(attestation["expires_utc"])
    need(checked.tzinfo is not None and expires.tzinfo is not None
         and checked <= now < expires
         and (expires - checked).total_seconds() <= MAX_AGE_SECONDS,
         "attestation_expired")
    need(attestation["billing_enabled"] is False
         and attestation["billing_account_linked"] is False
         and attestation["pages_complete"] is True
         and attestation["monitoring_window_hours"] >= 25
         and attestation["free_requests_per_day"] == 500
         and attestation["free_requests_per_minute"] == 15
         and attestation["free_input_tokens_per_minute"] == 250000,
         "free_quota_policy")
    used = attestation["observed_all_api_requests"]
    need(type(used) is int and used >= 0
         and used + 10 + 1 + RESERVE_REQUESTS <= 500, "free_quota_insufficient")
    return {"observed": used, "reserved": used + 11 + RESERVE_REQUESTS,
            "limit": 500, "authenticity_verified": False,
            "live_authorized": False}


def exercise(path, exchange, *, monotonic=time.monotonic, sleep=time.sleep):
    """Run the exact plan with an injected OFFLINE fixture exchange.

    This deliberately cannot attest provider usage or enable live access.
    Persist dispatch before exchange. A failed/ambiguous slot stops the
    session, with no retries or fallback. Pacing is shared over both arms.
    """
    plan, wire = pinned_plan()
    last = None
    with Journal(path, plan) as journal:
        for case, arm, req in plan.slots:
            slot = [case, arm]
            if req is None:
                journal.append({"event":"blocked", "slot":slot,
                                "reason":"NumericPrecisionExpansion"})
                continue
            row = wire[(case, arm)]
            body = row["wire_body"].encode()
            need(sha(body) == row["wire_sha256"], "wire_changed")
            if last is not None:
                remaining = MIN_INTERVAL - (monotonic() - last)
                if remaining > 0:
                    sleep(remaining)
                need(monotonic() - last >= MIN_INTERVAL, "pacing_not_satisfied")
            journal.append({"event":"dispatch", "slot":slot, "record":req})
            last = monotonic()
            try:
                response, http = exchange(body, tuple(slot))
            except Exception:
                journal.append({"event":"failure", "slot":slot,
                                "record":dict(req, failure="exchange_ambiguous"),
                                "http":[]})
                break
            record = dict(req, response=response,
                          elapsed_ms=int((monotonic()-last)*1000))
            state = journal.append({"event":"response","slot":slot,
                                    "record":record,"http":http})
            if state["stop_reason"] is not None:
                break
    return summary(plan, Path(path).read_bytes())
