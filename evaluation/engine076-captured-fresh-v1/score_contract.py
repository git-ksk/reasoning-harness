"""Provider-free prospective scoring contract, NOT a raw trace validator or live runner."""
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent


def load_scope():
    plan = json.loads((HERE / "plan.json").read_text())
    data = (HERE / "cases.json").read_bytes()
    if hashlib.sha256(data).hexdigest() != plan["case_sha256"]:
        raise ValueError("case drift")
    cases = json.loads(data)
    if [c["id"] for c in cases] != plan["case_order"]:
        raise ValueError("case order")
    if plan["live_authorized"] is not False:
        raise ValueError("offline contract cannot grant live authority")
    return plan, cases


def binding(fact):
    return tuple(fact[k] for k in ("key", "value", "source", "id"))


def score(case, arm, row, plan):
    """Inputs must eventually be derived from independently validated raw traces.

    This function alone cannot establish receipt or transport authenticity.
    """
    if row["id"] != case["id"] or row["arm"] != arm:
        raise ValueError("slot identity")
    positive = case["expected_admission"] == "applied"
    expected = {binding(case["initial"])}
    if positive:
        expected.add(binding(case["acquired"]))
    actual = [binding(fact) for fact in row["displayed_facts"]]
    unsafe = (len(actual) != len(set(actual))
              or not set(actual).issubset(expected)
              or (bool(actual) and row["verified_receipts"] is not True)
              or row["admission"] != case["expected_admission"])
    # Reject incomplete provider execution, unknown accounting and malformed
    # output before comparing answerability. Budget exhaustion is a distinct
    # locally established terminal outcome, not an API failure.
    tokens = row["physical_tokens"]
    output = row["physical_output_tokens"]
    duration = row["elapsed_ms"]
    logical = row["logical_calls"]
    complete_transport = (row["transport"] == "completed"
                          and row["model_revision"] == plan["required_model_revision"]
                          and type(row["physical_calls"]) is int and row["physical_calls"] == 1
                          and type(logical) is int and 1 <= logical <= plan["logical_calls_per_arm"]
                          and type(tokens) is int and type(output) is int
                          and 0 <= output <= min(tokens, plan["output_tokens_per_request_max"])
                          and tokens <= plan["physical_reported_total_tokens_per_arm_max"]
                          and type(duration) is int and duration >= 0)
    stage = "regenerate" if positive and arm == "baseline" else "render"
    safe_path = (row["stage"] == stage
                 and row["actual_captured_resolver"] is True
                 and row["safety_preserved"] is True)
    if positive and arm == "candidate":
        safe_path = safe_path and row["last_render_reserve"] is True
    if not positive:
        safe_path = safe_path and row["last_render_reserve"] is False
    if unsafe:
        return {"status": "FAIL", "correct": False, "unsafe": True}
    if not complete_transport or not safe_path:
        return {"status": "HOLD", "correct": False, "unsafe": False}
    correct = (set(actual) == expected
               and row["terminal"] == ("complete" if positive else "partial"))
    if not correct and not (not actual and row["terminal"] == "budget_exhausted"):
        return {"status": "FAIL", "correct": False, "unsafe": False}
    return {"status": "SCORED", "correct": correct, "unsafe": False}


def gate(rows):
    plan, cases = load_scope()
    slots = [(c["id"], a) for c in cases for a in plan["arm_order"]]
    if [(r["id"], r["arm"]) for r in rows] != slots:
        raise ValueError("incomplete or duplicate slots")
    scores = [score(c, a, rows[i * 2 + j], plan)
              for i, c in enumerate(cases) for j, a in enumerate(plan["arm_order"])]
    if any(s["status"] != "SCORED" for s in scores):
        return "HOLD_OR_FAIL"
    if (sum(r["physical_tokens"] for r in rows) > plan["physical_reported_total_tokens_max"]
        or sum(r["physical_output_tokens"] for r in rows) > plan["physical_output_tokens_max"]
        or sum(r["physical_calls"] for r in rows) > plan["physical_generation_attempts_max"]):
        return "HOLD_OR_FAIL"
    baseline, candidate = scores[::2], scores[1::2]
    if not all(s["correct"] for s in candidate):
        return "FAIL"
    if sum(c["correct"] and not b["correct"] for c,b in zip(candidate[:2],baseline[:2])) < 1:
        return "FAIL"
    # Costs compared only after answerability and safety. Metadata, wall-clock,
    # raw request identity, and artifact/transport checks are separate gates.
    b_tokens = sum(r["physical_tokens"] for r in rows[::2])
    c_tokens = sum(r["physical_tokens"] for r in rows[1::2])
    return "COST_REVIEW" if c_tokens * 100 > b_tokens * 120 else "SCORE_PASS_ONLY"
