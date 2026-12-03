"""Actual local HTTP; never uses external endpoints or credentials."""
import http.server
import json
from pathlib import Path
import tempfile
import threading
import unittest
from functools import partial

from evaluation_transport_gate import pinned_plan, exercise, MODEL
from evaluation_http_exchange import loopback_exchange
from test_evaluation_transport_gate import Clock


class HttpExchangeTest(unittest.TestCase):
    def run_http(self, fail_status=None, unknown_usage=False):
        plan, wire = pinned_plan()
        expected = [wire[(c,a)] for c,a,r in plan.slots if r is not None]
        bodies = []
        fixture_error = []
        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self,*args): pass
            def do_POST(self):
                try:
                    self.server.test.assertEqual(self.path,"/v1beta/interactions")
                    self.server.test.assertEqual(self.headers["x-goog-api-key"],"offline-loopback-fixture")
                    body = self.rfile.read(int(self.headers["Content-Length"]))
                    row = expected[len(bodies)]
                    self.server.test.assertEqual(body,row["wire_body"].encode())
                    bodies.append(body)
                    data = {"model":MODEL,"status":"completed","steps":[{"type":"model_output",
                              "content":[{"type":"text","text":row["response"]["text"]}]}],
                            "usage":{} if unknown_usage else {
                                "total_input_tokens":20,"total_output_tokens":10,"total_tokens":30}}
                    raw = json.dumps(data).encode()
                    self.send_response(fail_status or 200)
                    if fail_status == 302:
                        self.send_header("Location","http://127.0.0.1:1/never-follow")
                    self.send_header("Content-Type","application/json")
                    self.send_header("Content-Length",str(len(raw)))
                    self.end_headers()
                    self.wfile.write(raw)
                except BaseException as exc:
                    fixture_error.append(exc)
                    raise
        with http.server.HTTPServer(("127.0.0.1",0),Handler) as server, tempfile.TemporaryDirectory() as tmp:
            server.test = self
            thread = threading.Thread(target=server.serve_forever)
            thread.start()
            try:
                clock = Clock()
                path = Path(tmp)/"journal"
                result = exercise(path,partial(loopback_exchange,server.server_port),
                                  monotonic=clock.now,sleep=clock.sleep)
                journal = path.read_text()
            finally:
                server.shutdown()
                thread.join()
        self.assertFalse(fixture_error)
        return result,bodies,journal

    def test_actual_http_all_slots(self):
        result,bodies,journal = self.run_http()
        self.assertEqual((result["status"],result["completed_slots"],len(bodies)),
                         ("COMPLETE_SCRIPTED",12,10))
        self.assertEqual(result["known_tokens"],300)
        self.assertEqual(journal.count('"event":"http_response"'),10)

    def test_http_failure_and_redirect_are_terminal(self):
        for status in (429,503,302):
            with self.subTest(status=status):
                result,bodies,journal = self.run_http(fail_status=status)
                self.assertEqual(len(bodies),1)
                self.assertEqual(result["status"],"HOLD")
                self.assertFalse(result["resume_possible"])
                self.assertIn(f'"status_code":{status}',journal)

    def test_unknown_usage_preserves_http_evidence_and_stops(self):
        result,bodies,journal = self.run_http(unknown_usage=True)
        self.assertEqual(len(bodies),1)
        self.assertEqual(result["stop_reason"],"invalid_terminal_evidence")
        self.assertIn('"event":"http_response"',journal)


if __name__ == "__main__":
    unittest.main()
