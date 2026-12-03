"""Exact-body HTTP exchange for the signed-numeric assessment.

Only loopback is enabled here. A real HTTPS endpoint must be bound by a
separately reviewed CI-only admission path. No credential lookup, redirect,
retry, fallback or arbitrary endpoint. The caller's journal is authoritative.
"""
import http.client
import time
from uuid import uuid4

from evaluation_checkpoint import need, strict_json
from evaluation_transport_gate import MODEL

MAX_RESPONSE_BYTES = 1_000_000


def decode(raw):
    data = strict_json(raw)
    need(isinstance(data, dict) and data.get("model") == MODEL
         and data.get("status") == "completed", "response_model_or_status")
    steps = data.get("steps")
    need(isinstance(steps, list), "response_steps")
    parts = []
    for step in steps:
        need(isinstance(step, dict), "response_step")
        if step.get("type") == "model_output":
            for part in step.get("content", []):
                if part.get("type") == "text":
                    need(isinstance(part.get("text"), str), "response_text")
                    parts.append(part["text"])
    need(bool(parts) and bool("".join(parts).strip()), "empty_response")
    usage = data.get("usage", {})
    need(isinstance(usage, dict), "response_usage")
    return {"model":data["model"],"finish_reason":data["status"],"provider_attempts":1,
            "text":"".join(parts),"usage":{
                "input_tokens":usage.get("total_input_tokens"),
                "output_tokens":usage.get("total_output_tokens"),
                "total_tokens":usage.get("total_tokens")}}


def loopback_exchange(port, body, slot):
    """One actual HTTP exchange to a literal localhost address, dummy key."""
    need(type(port) is int and 1 <= port <= 65535, "loopback_port")
    need(isinstance(body, bytes) and 1 <= len(body) <= 16000, "body_bound")
    call = uuid4().hex
    events = []
    start = time.monotonic()
    def record(event, **fields):
        events.append({"event":event,"call_id":call,"model":MODEL,"attempt":1,
                       "elapsed_ms":int((time.monotonic()-start)*1000),**fields})
    connection = http.client.HTTPConnection("127.0.0.1",port,timeout=10)
    try:
        record("attempt_start")
        connection.request("POST","/v1beta/interactions",body=body,
                           headers={"Content-Type":"application/json",
                                    "x-goog-api-key":"offline-loopback-fixture"})
        reply = connection.getresponse()
        record("http_headers",status_code=reply.status)
        raw = reply.read(MAX_RESPONSE_BYTES+1)
        record("http_response",status_code=reply.status)
        need(reply.status == 200 and len(raw) <= MAX_RESPONSE_BYTES, "http_status_or_size")
        return decode(raw),events
    except Exception:
        # The caller must persist the observed prefix and stop; never
        # recreate events based on the expected success path.
        return {},events
    finally:
        connection.close()
