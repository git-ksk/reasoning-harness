import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
import sys

import evaluation_provider_evidence as ev
import evaluation_signed_numeric_live as google

ROOT=Path(__file__).resolve().parents[1]
sys.path[:0]=[str(ROOT/'evaluation/engine080-version-paired-v1'),str(ROOT/'evaluation/engine080-sufficiency-boundary-dev-v1')]
import resume_groq as resume
import groq_compare as old_groq
import groq_strict_compare as strict_groq
import generate_probe
import run

class Reply:
    def __init__(self,status,body,headers=None):self.status=status;self.body=body;self.headers=headers or {}
    def getheader(self,k):return self.headers.get(k)
    def read(self,n):return self.body[:n]

class EvidenceTests(unittest.TestCase):
    def test_error_classification_and_no_free_text(self):
        for status,code,message,category in [
            (400,'json_validate_failed','Failed to validate JSON. See failed_generation: SECRET','json_validation'),
            (400,'invalid_request_error','JSON schema invalid for private user text SECRET','schema'),
            (400,'invalid_request_error','max_completion_tokens invalid SECRET','token_limit'),
            (400,'invalid_request_error','unsupported parameter SECRET','parameter'),
            (429,'rate_limit_exceeded','tokens per day SECRET','daily_quota'),
            (429,'rate_limit_exceeded','tokens per minute SECRET','rate_limit_or_quota'),
            (401,'invalid_api_key','SECRET','credential'),(402,'insufficient_quota','SECRET','billing'),
            (503,'UNAVAILABLE','SECRET','provider_unavailable'),(400,'SECRET','SECRET','http_error')]:
            with self.subTest(status=status,category=category):
                raw=json.dumps({'error':{'code':code,'message':message,'failed_generation':'SECRET','details':{'api_key':'SECRET'}}}).encode()
                d=ev.diagnostic(status,raw);self.assertEqual(d['category'],category);self.assertNotIn('SECRET',json.dumps(d));self.assertTrue(d['usage_unknown']);self.assertEqual(d['body_bytes_captured'],len(raw));self.assertTrue(d['error']['failed_generation_present']);self.assertEqual(d['physical_attempts'],1)
    def test_non_json_oversize_and_usage(self):
        self.assertFalse(ev.diagnostic(400,b'<html>SECRET</html>')['json_valid'])
        d=ev.diagnostic(503,b'x'*(ev.MAX_BODY+1));self.assertTrue(d['body_truncated']);self.assertEqual(d['category'],'response_size')
        raw=b'{"error":{"code":"json_validate_failed"},"usage":{"prompt_tokens":4,"completion_tokens":5,"total_tokens":9}}'
        self.assertEqual(ev.diagnostic(400,raw)['usage']['total_tokens'],9);self.assertFalse(ev.diagnostic(400,raw)['usage_unknown'])
        self.assertIsNone(ev.known_usage({'usage':{'prompt_tokens':True,'completion_tokens':2,'total_tokens':3}}))
        self.assertIsNone(ev.known_usage({'usage':{'prompt_tokens':4,'completion_tokens':2,'total_tokens':3}}))
    def test_actual_transports_save_error_before_return_or_raise(self):
        raw=b'{"error":{"code":"json_validate_failed","message":"Failed to validate JSON","failed_generation":"SECRET"}}'
        for mod in (old_groq,strict_groq,resume,generate_probe,google):
            with self.subTest(module=mod.__name__),TemporaryDirectory() as tmp:
                p=Path(tmp)/'http.jsonl'
                with patch.object(ev.http.client,'HTTPSConnection') as connect:
                    c=connect.return_value;c.getresponse.return_value=Reply(400,raw)
                    if mod is google:
                        with self.assertRaises(ValueError):mod.exchange('dummy','POST','/v1beta/interactions',b'{}',lambda e:google.write(p,e,append=True),response_observer=lambda status,body:ev.preserve_http(p,status,body))
                    elif mod is generate_probe:
                        with patch.object(mod,'BODY_SHA',mod.sha(b'{}')):self.assertEqual(mod.exchange('dummy',mod.MODELS[0],b'{}',p)[0],400)
                    else:self.assertEqual(mod.exchange('dummy',b'{}',p)[0],400)
                    self.assertEqual(c.request.call_count,1);self.assertEqual(c.close.call_count,1)
                d=json.loads(ev.error_path(p).read_text());self.assertEqual(d['category'],'json_validation');self.assertEqual(d['http_status'],400);self.assertNotIn('SECRET',ev.error_path(p).read_text());self.assertEqual(ev.failure_record(Path(tmp),'http_status')['physical_attempts'],1)
    def test_transport_quota_oversize_and_timeout(self):
        for status,raw,category in [(429,b'{"error":{"message":"tokens per day"}}','daily_quota'),(503,b'bad gateway','provider_unavailable'),(200,b'x'*(ev.MAX_BODY+1),'response_size')]:
            with self.subTest(status=status),TemporaryDirectory() as tmp:
                p=Path(tmp)/'http.jsonl'
                with patch.object(ev.http.client,'HTTPSConnection') as connect:
                    c=connect.return_value;c.getresponse.return_value=Reply(status,raw)
                    if status==200:
                        with self.assertRaises(ValueError):ev.groq_exchange('dummy',b'{}',p)
                    else:self.assertEqual(ev.groq_exchange('dummy',b'{}',p)[0],status)
                    self.assertEqual(c.request.call_count,1)
                self.assertEqual(json.loads(ev.error_path(p).read_text())['category'],category)
        with TemporaryDirectory() as tmp:
            p=Path(tmp)/'http.jsonl'
            with patch.object(ev.http.client,'HTTPSConnection') as connect:
                connect.return_value.getresponse.side_effect=TimeoutError('SECRET')
                with self.assertRaises(TimeoutError):ev.groq_exchange('dummy',b'{}',p)
                self.assertEqual(connect.return_value.request.call_count,1)
            result=ev.failure_record(Path(tmp),'TimeoutError');self.assertTrue(result['usage_unknown']);self.assertEqual(result['physical_attempts'],1);self.assertIsNone(result['http_status']);self.assertNotIn('SECRET',p.read_text())
        with TemporaryDirectory() as tmp:
            p=Path(tmp)/'http.jsonl';ev.preserve_http(p,200,b'x'*101,max_body=100)
            self.assertTrue(json.loads(ev.error_path(p).read_text())['body_truncated'])
    def test_success_and_invalid_envelope(self):
        with TemporaryDirectory() as tmp:
            p=Path(tmp)/'x.raw.json';raw=b'{"model":"fixture","usage":{"total_tokens":9}}';ev.preserve_success(p,raw);self.assertEqual(p.read_bytes(),raw)
            with self.assertRaises(FileExistsError):ev.preserve_success(p,raw)
            p=Path(tmp)/'bad.raw.json'
            with self.assertRaises(ValueError):ev.preserve_success(p,b'<html>SECRET</html>')
            self.assertFalse(p.exists());d=json.loads((Path(tmp)/'bad.http.error.json').read_text());self.assertEqual(d['category'],'invalid_response_envelope');self.assertNotIn('SECRET',json.dumps(d))
    def test_attempted_vs_undispatched_and_known_accounting(self):
        with TemporaryDirectory() as tmp:
            p=Path(tmp);r=ev.failure_record(p,'observed_rate_guard');self.assertEqual(r['state'],'undispatched');self.assertEqual(r['physical_attempts'],0);self.assertFalse(r['usage_unknown'])
            google.write(p/'http.jsonl',{'event':'attempt_start'},append=True);r=ev.failure_record(p,'TimeoutError');self.assertEqual(r['physical_attempts'],1);self.assertTrue(r['usage_unknown'])
            google.write(p/'http.jsonl',{'event':'http_response','status_code':200},append=True);ev.preserve_success(p/'raw.json',b'{"usage":{"prompt_tokens":4,"completion_tokens":2,"total_tokens":6}}');r=ev.failure_record(p,'model');self.assertEqual(r['usage']['total_tokens'],6);self.assertFalse(r['usage_unknown']);self.assertEqual(r['http_status'],200)
    def test_paired_driver_retains_400_and_stops(self):
        # Drive the actual evaluation caller, with a mocked single HTTPS reply.
        with TemporaryDirectory() as tmp:
            p=Path(tmp);record=next(iter(resume.prior_observation()[0].values()))[0]['record'];d=run.Driver('groq','dummy',p)
            with patch.object(ev.http.client,'HTTPSConnection') as connect:
                connect.return_value.getresponse.return_value=Reply(400,b'{"error":{"message":"Failed to validate JSON","code":"json_validate_failed"}}')
                with self.assertRaisesRegex(ValueError,'http_status'):d.call(record,p)
                self.assertEqual(connect.return_value.request.call_count,1)
            self.assertEqual(json.loads((p/'http.error.json').read_text())['category'],'json_validation');self.assertEqual(d.calls,1);self.assertEqual(d.tokens,0)
    def test_latest_checkpoint_preserves_failure_and_replays(self):
        folder=ROOT/'evaluation/engine080-version-paired-v1/live-observation-48678319445-groq'
        raw=(folder/'manifest.json').read_bytes();self.assertEqual(run.sha(raw),'38edb54e897d67d7574baf2ccf7873e5e6df96e3832eef71917728da49d532e6')
        manifest=run.strict_json(raw);self.assertEqual({str(x.relative_to(folder)) for x in folder.rglob('*') if x.is_file()},set(manifest['files'])|{'manifest.json'})
        for name,digest in manifest['files'].items():self.assertEqual(run.sha((folder/name).read_bytes()),digest)
        summary=run.strict_json((folder/'summary.json').read_bytes());self.assertEqual((summary['physical_generation_attempts'],summary['reused_physical_responses'],summary['known_provider_tokens']),(22,15,30984))
        failed=folder/'candidate/L3-080-P06/1-qualification';events=[run.strict_json(x) for x in (failed/'http.jsonl').read_bytes().splitlines()];self.assertEqual(events[-1]['status_code'],400);self.assertEqual(events[-1]['body_bytes'],202);self.assertFalse((failed/'raw.json').exists());self.assertTrue(run.strict_json((failed/'failure.json').read_bytes())['usage_unknown'])
    def test_invalid_model_output_is_distinct_from_http_failure(self):
        with TemporaryDirectory() as tmp:
            p=Path(tmp);raw=b'{"usage":{"prompt_tokens":4,"completion_tokens":2,"total_tokens":6}}'
            run.record_model_problem(p,raw,{'finish_reason':'completed','text':'not JSON'})
            d=run.strict_json((p/'http.error.json').read_bytes());self.assertEqual(d['category'],'invalid_model_json');self.assertEqual(d['http_status'],200);self.assertEqual(d['usage']['total_tokens'],6)
            run.record_model_problem(p,raw,{'finish_reason':'length','text':'{}'});self.assertEqual(run.strict_json((p/'http.error.json').read_bytes()),d)
    def test_resume_driver_retains_400_and_stops(self):
        with TemporaryDirectory() as tmp:
            p=Path(tmp);record=next(iter(resume.prior_observation()[0].values()))[0]['record'];d=resume.ResumeDriver('dummy',p,{}, {'physical_generation_attempts':22,'known_provider_tokens':30984})
            with patch.object(ev.http.client,'HTTPSConnection') as connect:
                connect.return_value.getresponse.return_value=Reply(400,b'{"error":{"message":"Failed to validate JSON","code":"json_validate_failed"}}')
                with self.assertRaisesRegex(ValueError,'http_status'):d.call(record,p)
                self.assertEqual(connect.return_value.request.call_count,1)
            self.assertEqual(json.loads((p/'http.error.json').read_text())['category'],'json_validation');self.assertEqual(d.calls,1);self.assertEqual(d.tokens,0)

if __name__=='__main__':unittest.main()
