import copy
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from evaluation_checkpoint import CheckpointError
from evaluation_pair_probe import PROFILE, digest
from evaluation_session import Journal, build_plan, encode, header, summary

SHA = "d9aa96d240ee3957dc96a2216ae94a66775d8018cc2b0a6233551489f5f1832a"


class SessionTest(unittest.TestCase):
    def setUp(self):
        self.plan = build_plan(PROFILE, PROFILE.parent / "offline-observation.json", SHA)

    def events(self, i):
        c, arm, req = self.plan.slots[i]
        slot = [c, arm]
        if req is None:
            return [{"event": "blocked", "slot": slot, "reason": "NumericPrecisionExpansion"}]
        response = dict(req, elapsed_ms=10, response={
            "model": self.plan.model, "provider_attempts": 1, "finish_reason": "completed",
            "usage": {"input_tokens": 100, "output_tokens": 10, "total_tokens": 110},
            "text": '{"binding_attributions":["attributable"],"support":"fully_supported","disposition":"preserved"}',
        })
        http = [dict(event=e, call_id=str(i), model=self.plan.model, attempt=1, **k)
                for e, k in (("attempt_start", {}), ("http_headers", {"status_code": 200}),
                             ("http_response", {"status_code": 200}))]
        return [{"event": "dispatch", "slot": slot, "record": req},
                {"event": "response", "slot": slot, "record": response, "http": http}]

    def test_complete_scripted(self):
        with TemporaryDirectory() as d:
            path = Path(d) / "journal"
            with Journal(path, self.plan) as j:
                for i in range(len(self.plan.slots)):
                    for e in self.events(i):
                        j.append(e)
            result = summary(self.plan, path.read_bytes())
            self.assertEqual((result["status"], result["completed_slots"], result["attempts"]),
                             ("COMPLETE_SCRIPTED", 12, 10))
            self.assertEqual(result["known_tokens"], 1100)
            self.assertFalse(result["live_authorized"])

    def test_exclusive_destination_and_known_prefix_resume(self):
        with TemporaryDirectory() as d:
            p, q = Path(d)/"first", Path(d)/"continuation"
            with Journal(p, self.plan) as j:
                for e in self.events(0):
                    j.append(e)
            old = p.read_bytes()
            with self.assertRaises(FileExistsError):
                Journal(p, self.plan)
            with self.assertRaisesRegex(CheckpointError, "prior_digest"):
                Journal(q, self.plan, prior=p, prior_sha256="0"*64)
            with Journal(q, self.plan, prior=p, prior_sha256=digest(old)) as j:
                for e in self.events(1):
                    j.append(e)
            self.assertEqual(p.read_bytes(), old)
            self.assertEqual(summary(self.plan, q.read_bytes())["attempts"], 2)

    def test_interrupted_dispatch_no_resume(self):
        with TemporaryDirectory() as d:
            p = Path(d)/"first"
            with Journal(p, self.plan) as j:
                j.append(self.events(0)[0])
            raw = p.read_bytes()
            report = summary(self.plan, raw)
            self.assertEqual(report["unknown_attempts"], 1)
            self.assertFalse(report["resume_possible"])
            with self.assertRaisesRegex(CheckpointError, "resume_hold"):
                Journal(Path(d)/"next", self.plan, prior=p, prior_sha256=digest(raw))

    def test_torn_and_reordered(self):
        raw = encode(header(self.plan))
        with self.assertRaisesRegex(CheckpointError, "torn"):
            summary(self.plan, raw[:-1])
        with self.assertRaisesRegex(CheckpointError, "slot_order"):
            summary(self.plan, raw + encode(self.events(1)[0]))

    def test_duplicate_dispatch_and_unknown_usage(self):
        first, response = self.events(0)
        raw = encode(header(self.plan)) + encode(first)
        with self.assertRaisesRegex(CheckpointError, "duplicate"):
            summary(self.plan, raw + encode(first))
        response = copy.deepcopy(response)
        response["record"]["response"]["usage"]["total_tokens"] = None
        report = summary(self.plan, raw + encode(response))
        self.assertEqual(report["stop_reason"], "invalid_terminal_evidence")
        self.assertEqual(report["unknown_attempts"], 1)
        self.assertFalse(report["resume_possible"])
        with TemporaryDirectory() as d:
            p = Path(d) / "journal"
            with Journal(p, self.plan) as j:
                j.append(first)
                state = j.append(response)
                self.assertEqual(state["status"], "HOLD")
                self.assertIn(b'"total_tokens":null', p.read_bytes())
                with self.assertRaisesRegex(CheckpointError, "event_after_terminal"):
                    j.append(self.events(1)[0])

    def test_failure_never_resume(self):
        first, response = self.events(0)
        failure = {"event": "failure", "slot": first["slot"],
                   "record": dict(first["record"], failure="scripted_timeout"),
                   "http": response["http"][:1]}
        raw = encode(header(self.plan)) + encode(first) + encode(failure)
        report = summary(self.plan, raw)
        self.assertEqual(report["unknown_attempts"], 1)
        self.assertFalse(report["resume_possible"])
        with self.assertRaisesRegex(CheckpointError, "event_after_terminal"):
            summary(self.plan, raw + encode(self.events(1)[0]))

    def test_blocked_cannot_dispatch(self):
        raw = encode(header(self.plan))
        for i in range(7):
            raw += b"".join(map(encode, self.events(i)))
        blocked = self.events(7)[0]
        self.assertEqual(blocked["event"], "blocked")
        with self.assertRaisesRegex(CheckpointError, "blocked_slot_dispatched"):
            summary(self.plan, raw + encode(dict(blocked, event="dispatch")))

    def test_call_id_reuse(self):
        raw = encode(header(self.plan)) + b"".join(map(encode, self.events(0)))
        first, response = self.events(1)
        for e in response["http"]:
            e["call_id"] = "0"
        with self.assertRaisesRegex(CheckpointError, "reused_call_id"):
            summary(self.plan, raw + encode(first) + encode(response))


if __name__ == "__main__":
    unittest.main()
