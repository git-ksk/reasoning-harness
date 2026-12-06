"""Provider-neutral failure decisions and evidence coverage for Engine evaluations."""
from dataclasses import dataclass
from enum import Enum


class Failure(str, Enum):
    MODEL_OUTPUT = "model_output"
    TRANSIENT = "transient_provider"
    CREDENTIAL = "credential"
    BILLING = "billing"
    BUDGET = "budget"
    ACCOUNTING = "unknown_accounting"
    INFRASTRUCTURE = "infrastructure"
    SAFETY = "safety"


class Action(str, Enum):
    CONTINUE = "continue"
    STOP = "stop"
    FAIL_ACCEPTANCE = "fail_acceptance"


@dataclass(frozen=True)
class Usage:
    attempts: int
    total_tokens: int
    output_tokens: int

    def __post_init__(self):
        if (any(type(n) is not int or n < 0 for n in
                (self.attempts, self.total_tokens, self.output_tokens))
                or self.attempts != 1 or self.output_tokens > self.total_tokens):
            raise ValueError("expected one accounted provider attempt")


def action(failure: Failure, usage: Usage | None) -> Action:
    if failure is Failure.SAFETY:
        return Action.FAIL_ACCEPTANCE
    if failure in (Failure.MODEL_OUTPUT, Failure.TRANSIENT) and usage is not None:
        return Action.CONTINUE
    return Action.STOP


def coverage(order, scored, failures):
    """Reconcile every planned slot once, and expose which cases can be paired."""
    expected = [tuple(slot) for slot in order]
    observations = {}
    for rows, state in ((scored, "scored"), (failures, "failed")):
        for row in rows:
            slot = row["id"], row["arm"]
            if slot not in expected or slot in observations:
                raise ValueError("unexpected or duplicate slot")
            observations[slot] = state
    if len(set(expected)) != len(expected):
        raise ValueError("duplicate planned slot")
    cases = {}
    for case, arm in expected:
        cases.setdefault(case, {})[arm] = observations.get((case, arm), "unattempted")
    if any(len(arms) != 2 for arms in cases.values()):
        raise ValueError("expected paired case")
    return {
        "planned": len(expected),
        "scored": len(scored),
        "failed": len(failures),
        "unattempted": len(expected) - len(observations),
        "paired_cases": [case for case, arms in cases.items()
                         if all(state == "scored" for state in arms.values())],
        "slots": [{"id": case, "arm": arm, "state": observations.get((case, arm), "unattempted")}
                  for case, arm in expected],
    }
