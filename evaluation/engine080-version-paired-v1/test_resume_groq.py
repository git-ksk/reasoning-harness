import unittest
import resume_groq as r

class RecoveryTests(unittest.TestCase):
    def headers(self,remaining=6638,requests=985,reset='9.5s'):
        return dict(zip((*r.run.groq.RATE_KEYS,r.RESET),('1000','8000',str(requests),str(remaining),reset)))
    def test_prior_exact(self):
        replies,s=r.prior_observation();self.assertEqual(len(replies),15);self.assertEqual(s['known_provider_tokens'],21983);self.assertNotIn('baseline/L3-080-P04/1-qualification',replies)
    def test_second_checkpoint(self):
        replies,summary,sources,failed=r.recovery_observation();self.assertEqual(len(replies),21);self.assertEqual(sum(n['usage']['total_tokens'] for d,n in replies.values()),30984);self.assertEqual(summary['physical_generation_attempts'],22);self.assertEqual(list(sources.values()).count(r.PRIOR_RUN),15);self.assertEqual(list(sources.values()).count(r.RECOVERY_RUN),6);self.assertEqual(failed['body_sha256'],r.RECOVERY_WIRE);self.assertNotIn(r.RECOVERY_SLOT,replies)
    def test_exact_recovery_boundary_and_unknown_budget(self):
        from pathlib import Path
        from tempfile import TemporaryDirectory
        from unittest.mock import patch
        replies,summary,sources,failed=r.recovery_observation()
        with TemporaryDirectory() as tmp:
            out=Path(tmp);p=out/r.RECOVERY_SLOT;p.mkdir(parents=True)
            d=r.ResumeDriver(None,out,{},summary,check=True,sources=sources,failed=failed)
            with patch.object(r,'exchange') as send:
                with self.assertRaisesRegex(ValueError,'check_only_undispatched'):d.call(failed['record'],p)
                send.assert_not_called()
            self.assertEqual(d.calls,0);self.assertEqual(d.historical_unknown_reserve,6618);self.assertTrue(d.recovery_pending)
            self.assertEqual(r.strict_json((p/'recovery_boundary.json').read_bytes())['prior_http_status'],400)
        with TemporaryDirectory() as tmp:
            out=Path(tmp);p=out/'wrong-slot';p.mkdir()
            d=r.ResumeDriver(None,out,{},summary,check=False,failed=failed)
            with patch.object(r,'exchange') as send:
                with self.assertRaisesRegex(ValueError,'recovery_exact_failed_slot'):d.call(failed['record'],p)
                send.assert_not_called()
        with TemporaryDirectory() as tmp:
            out=Path(tmp);p=out/r.RECOVERY_SLOT;p.mkdir(parents=True)
            prior=dict(summary,known_provider_tokens=r.run.MAX_TOKENS-r.RECOVERY_RESERVE)
            d=r.ResumeDriver(None,out,{},prior,check=False,failed=failed)
            with patch.object(r,'exchange') as send:
                with self.assertRaisesRegex(ValueError,'combined_budget'):d.call(failed['record'],p)
                send.assert_not_called()
    def test_recovery_requires_exact_green_ci(self):
        head='a'*40;row={'head_sha':head,'head_branch':r.run.live.BRANCH,'event':'pull_request','path':'.github/workflows/ci.yml','status':'completed','conclusion':'success'}
        r.require_recovery_ci(head,{'workflow_runs':[row]})
        for changes in ({'status':'in_progress'},{'conclusion':'failure'},{'head_sha':'b'*40},{'event':'workflow_dispatch'},{'path':'.github/workflows/google-quota-single-probe.yml'},{'head_branch':'main'}):
            with self.assertRaisesRegex(ValueError,'recovery_requires_green_exact_ci'):r.require_recovery_ci(head,{'workflow_runs':[dict(row,**changes)]})
        with self.assertRaises(ValueError):r.require_recovery_ci(head,{'workflow_runs':[]})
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
