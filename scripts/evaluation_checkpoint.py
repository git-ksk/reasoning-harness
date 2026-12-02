"""Offline, fail-closed stage checkpoint validation; never dispatches requests.

Callers must supply a trusted, prospectively pinned plan and verified archive.
This module does not authorize live work, acquire credentials, write journals,
or replace the provider-specific admission/pacing and scoring contracts.
"""
from dataclasses import dataclass
import datetime as dt
import hashlib
import json


class CheckpointError(ValueError):
    pass


def need(ok, reason):
    if not ok:
        raise CheckpointError(reason)


def integer(value):
    return type(value) is int and value >= 0


def strict_json(value):
    def unique(pairs):
        result = {}
        for key, item in pairs:
            need(key not in result, "duplicate_json_key")
            result[key] = item
        return result
    try:
        return json.loads(value, object_pairs_hook=unique,
                          parse_constant=lambda _: need(False, "nonfinite_json"))
    except (ValueError, TypeError) as exc:
        raise CheckpointError("invalid_json") from exc


def read_journal(path, expected_sha256):
    """Missing, changed or torn archives are not empty journals."""
    try:
        data = path.read_bytes()
    except OSError as exc:
        raise CheckpointError("missing_journal") from exc
    need(hashlib.sha256(data).hexdigest() == expected_sha256, "journal_digest")
    need(not data or data.endswith(b"\n"), "interrupted_write")
    return [strict_json(line) for line in data.splitlines()]


def request_identity(record):
    keys = ("stage", "request", "request_sha256", "request_bytes")
    need(isinstance(record, dict) and all(k in record for k in keys), "missing_request_identity")
    result = {k: record[k] for k in keys}
    need(isinstance(result["stage"], str) and bool(result["stage"].strip()), "stage_identity")
    need(isinstance(result["request_sha256"], str) and len(result["request_sha256"]) == 64
         and all(c in "0123456789abcdef" for c in result["request_sha256"])
         and integer(result["request_bytes"]) and result["request_bytes"] > 0, "request_identity")
    req = result["request"]
    need(isinstance(req, dict) and integer(req.get("max_tokens")) and req["max_tokens"] > 0, "request_limit")
    schema = req.get("output_format", {})
    need(isinstance(schema, dict) and schema.get("type") == "json_schema", "native_schema_required")
    schema = schema.get("schema", {})
    need(isinstance(schema, dict) and set(schema) == {"type", "required", "properties", "additionalProperties"}
         and schema.get("type") == "object" and schema.get("additionalProperties") is False
         and isinstance(schema.get("properties"), dict) and isinstance(schema.get("required"), list)
         and bool(schema["required"]) and all(isinstance(k, str) for k in schema["required"])
         and len(set(schema["required"])) == len(schema["required"])
         and set(schema["required"]) == set(schema["properties"]), "schema_contract")
    for prop in schema["properties"].values():
        check_schema(prop)
    return result


def check_schema(schema):
    """Reject unsupported or malformed schemas even for undispatched stages."""
    need(isinstance(schema, dict), "unsupported_schema")
    if schema.get("type") == "string":
        need(set(schema) <= {"type", "enum"}, "unsupported_schema")
        if "enum" in schema:
            values = schema["enum"]
            need(isinstance(values, list) and bool(values)
                 and all(isinstance(v, str) for v in values)
                 and len(set(values)) == len(values), "schema_enum")
    elif schema.get("type") == "array":
        need(set(schema) == {"type", "items", "minItems", "maxItems"}
             and integer(schema["minItems"]) and integer(schema["maxItems"])
             and schema["minItems"] <= schema["maxItems"], "schema_array")
        check_schema(schema["items"])
    else:
        raise CheckpointError("unsupported_schema")


def check_value(value, schema):
    """Only the reference-client's closed string/array schema subset.
    Unsupported keywords/types are rejected, not silently ignored.
    """
    kind = schema.get("type")
    if kind == "string":
        need(set(schema) <= {"type", "enum"} and isinstance(value, str), "response_schema")
        if "enum" in schema:
            need(value in schema["enum"], "response_enum")
    elif kind == "array":
        need(set(schema) == {"type", "items", "minItems", "maxItems"} and isinstance(value, list)
             and schema["minItems"] <= len(value) <= schema["maxItems"], "response_array")
        for item in value:
            check_value(item, schema["items"])
    else:
        raise CheckpointError("unsupported_schema")


def completed_usage(record, model):
    response = record.get("response")
    need(isinstance(response, dict), "response_identity")
    need(response.get("model") == model and response.get("finish_reason") == "completed"
         and type(response.get("provider_attempts")) is int and response["provider_attempts"] == 1,
         "response_identity")
    usage = response.get("usage")
    need(isinstance(usage, dict) and all(integer(usage.get(k)) for k in ("input_tokens", "output_tokens", "total_tokens")),
         "unknown_usage")
    need(usage["total_tokens"] >= usage["input_tokens"] + usage["output_tokens"]
         and usage["output_tokens"] <= record["request"]["max_tokens"], "usage_bounds")
    need(integer(record.get("elapsed_ms")), "elapsed_missing")
    schema = record["request"]["output_format"]["schema"]
    need(set(schema) == {"type", "required", "properties", "additionalProperties"}, "unsupported_schema")
    value = strict_json(response.get("text"))
    need(isinstance(value, dict) and set(value) == set(schema["required"]), "response_schema")
    for key, prop in schema["properties"].items():
        check_value(value[key], prop)
    return usage["total_tokens"], usage["output_tokens"], record["elapsed_ms"]


@dataclass(frozen=True)
class Checkpoint:
    completed: tuple
    interrupted: str | None
    undispatched: tuple
    attempts: int
    known_tokens: int
    output_tokens: int
    elapsed_ms: int
    unknown_attempts: int
    stop_reason: str | None
    undispatched_output_limits: tuple


def inspect_checkpoint(expected, journal, http, *, model):
    """Inspect a single physical first-attempt journal. No retry/replay events.

    Expected request identities must be independently pinned by the caller.
    Missing HTTP evidence is never treated as proof of non-dispatch.
    """
    need(isinstance(journal, list), "missing_stage_journal")
    expected = [request_identity(r) for r in expected]
    need(len({r["stage"] for r in expected}) == len(expected), "duplicate_stage")
    completed = []
    pending = None
    terminal = None
    stop_reason = None
    attempts = tokens = output = elapsed = unknown = 0
    for event in journal:
        need(terminal is None and isinstance(event, dict)
             and set(event) == {"event", "record"}, "journal_sequence")
        record = event["record"]
        kind = event["event"]
        index = len(completed)
        need(index < len(expected) and request_identity(record) == expected[index], "request_mismatch")
        if kind == "dispatch":
            need(pending is None and record == expected[index], "duplicate_dispatch")
            pending = expected[index]
            attempts += 1
        elif kind in {"response", "failure"}:
            need(pending is not None, "response_without_dispatch")
            if kind == "response":
                need(set(record) == set(pending) | {"response", "elapsed_ms"}, "response_fields")
                t, o, e = completed_usage(record, model)
                tokens += t
                output += o
                elapsed += e
                completed.append(record)
            else:
                need(set(record) == set(pending) | {"failure"}
                     and isinstance(record["failure"], str) and bool(record["failure"]), "failure_fields")
                terminal = pending["stage"]
                stop_reason = record["failure"]
                unknown += 1
            pending = None
        else:
            raise CheckpointError("unsupported_journal_event")
    if pending is not None:
        terminal = pending["stage"]
        stop_reason = "dispatch_without_terminal_record"
        unknown += 1
    # Require complete attempt evidence for completed calls; an interrupted
    # dispatch may lack headers/response (or start), but may never be resent.
    need(isinstance(http, list), "missing_http")
    groups = []
    for event in http:
        need(isinstance(event, dict) and event.get("model") == model
             and type(event.get("attempt")) is int and event["attempt"] == 1, "http_identity")
        if event.get("event") == "attempt_start":
            need(isinstance(event.get("call_id"), str)
                 and all(g[0]["call_id"] != event["call_id"] for g in groups), "duplicate_http_attempt")
            groups.append([event])
        else:
            need(bool(groups) and event.get("call_id") == groups[-1][0]["call_id"], "http_sequence")
            groups[-1].append(event)
    need(len(completed) <= len(groups) <= attempts, "http_count")
    order = ["attempt_start", "http_headers", "http_response"]
    for i, group in enumerate(groups):
        need([g["event"] for g in group] == order[:len(group)] and len(group) <= 3, "http_sequence")
        if i < len(completed):
            need(len(group) == 3 and all(g.get("status_code") == 200 and not g.get("error_class")
                                         for g in group[1:]), "http_response")
    return Checkpoint(tuple(completed), terminal,
                      tuple(r["stage"] for r in expected[attempts:]),
                      attempts, tokens, output, elapsed, unknown, stop_reason,
                      tuple(r["request"]["max_tokens"] for r in expected[attempts:]))


def bounded_candidates(checkpoint, *, allowed, max_attempts, max_tokens,
                       max_elapsed_ms, max_output_tokens, new_token_reserve, new_elapsed_reserve_ms,
                       unknown_token_reserve, unknown_elapsed_reserve_ms,
                       historical_attempts=0, historical_tokens=0, historical_elapsed_ms=0,
                       historical_unknown=0, historical_output_tokens=None, unknown_output_reserve=0):
    """Conservative planning only. A terminal dispatch blocks this checkpoint."""
    need(isinstance(allowed, (set, frozenset)) and all(isinstance(x, str) for x in allowed),
         "authorization_scope")
    # Prior physical attempts must explicitly account for known output usage.
    if historical_output_tokens is None:
        need(historical_attempts == 0, "historical_output_missing")
        historical_output_tokens = 0
    values = (max_attempts, max_tokens, max_elapsed_ms, max_output_tokens, new_token_reserve,
              new_elapsed_reserve_ms, unknown_token_reserve, unknown_elapsed_reserve_ms,
              historical_attempts, historical_tokens, historical_elapsed_ms, historical_unknown,
              historical_output_tokens, unknown_output_reserve)
    need(all(integer(v) for v in values), "budget_invalid")
    need(new_token_reserve > 0 and new_elapsed_reserve_ms > 0, "new_reserve_missing")
    need(historical_unknown <= historical_attempts and historical_output_tokens <= historical_tokens,
         "historical_usage_inconsistent")
    unknown = checkpoint.unknown_attempts + historical_unknown
    need(not unknown or (unknown_token_reserve > 0 and unknown_elapsed_reserve_ms > 0
                         and unknown_output_reserve > 0), "unknown_reserve_missing")
    need(checkpoint.interrupted is None, "ambiguous_dispatch_hold")
    candidates = tuple(s for s in checkpoint.undispatched if s in allowed)
    need(candidates == checkpoint.undispatched[:len(candidates)], "noncontiguous_resume")
    need(all(new_token_reserve >= limit for limit in checkpoint.undispatched_output_limits[:len(candidates)]),
         "new_token_reserve_below_output_limit")
    need(historical_attempts + checkpoint.attempts + len(candidates) <= max_attempts, "attempt_budget")
    need(historical_tokens + checkpoint.known_tokens + unknown * unknown_token_reserve
         + len(candidates) * new_token_reserve <= max_tokens, "token_budget")
    need(historical_elapsed_ms + checkpoint.elapsed_ms + unknown * unknown_elapsed_reserve_ms
         + len(candidates) * new_elapsed_reserve_ms <= max_elapsed_ms, "time_budget")
    need(historical_output_tokens + checkpoint.output_tokens + unknown * unknown_output_reserve
         + sum(checkpoint.undispatched_output_limits[:len(candidates)]) <= max_output_tokens, "output_budget")
    return candidates


def attestation_current(attestation, now):
    """Freshness only; never substitutes for quota, credential or CI admission."""
    try:
        checked = dt.datetime.fromisoformat(attestation["checked_utc"])
        expires = dt.datetime.fromisoformat(attestation["expires_utc"])
        return (attestation["billing_enabled"] is False and attestation["pages_complete"] is True
                and checked <= now < expires)
    except (KeyError, TypeError, ValueError):
        return False
