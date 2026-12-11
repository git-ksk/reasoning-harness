import unittest
import resume_groq as r

class RecoveryTests(unittest.TestCase):
    def headers(self,remaining=6638,requests=985,reset='9.5s'):
        return dict(zip((*r.run.groq.RATE_KEYS,r.RESET),('1000','8000',str(requests),str(remaining),reset)))
    def test_prior_exact(self):
        replies,s=r.prior_observation();self.assertEqual(len(replies),15);self.assertEqual(s['known_provider_tokens'],21983);self.assertNotIn('baseline/L3-080-P04/1-qualification',replies)
    def test_recovery(self):
        self.assertEqual(r.pacing(self.headers(),6666),(15,'token_window_recovery'));self.assertEqual(r.pacing(self.headers(reset='37.5s'),6666),(39.5,'token_window_recovery'));self.assertEqual(r.pacing(self.headers(reset=None),6666),(65,'token_window_recovery'));self.assertEqual(r.pacing(self.headers(),6638),(15,'available'));self.assertEqual(r.pacing(None,8000),(15,'initial_pace'))
    def test_daily_and_invalid(self):
        with self.assertRaises(ValueError):r.pacing(self.headers(requests=0),100)
        with self.assertRaises(ValueError):r.pacing(self.headers(),8001)
        h=self.headers();h[r.run.groq.RATE_KEYS[1]]='250000'
        with self.assertRaises(ValueError):r.pacing(h,100)
        self.assertEqual(r.reset_seconds('650ms'),.65);self.assertEqual(r.reset_seconds('1m0s'),60);self.assertIsNone(r.reset_seconds('1m1s'));self.assertIsNone(r.reset_seconds('NaNs'))
    def test_large_wire(self):
        d=r.ResumeDriver(None,None,{},{});self.assertEqual(d.reserve(b'x'*6000),(7024,'wire_bytes_plus_completion'))
        with self.assertRaises(ValueError):d.reserve(b'x'*8000)
        class Tokenizer:
            def encode_ordinary(self,value):return [0]*2000
        d.tokenizer=Tokenizer();self.assertEqual(d.reserve(b'x'*8000),(5536,'conservative_o200k_estimate'))
