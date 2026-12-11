import json
import unittest
import generate_probe as p

class GenerateProbeTests(unittest.TestCase):
    def test_error_only_sanitized(self):
        result=p.classify(503,b'{"error":{"code":503,"status":"UNAVAILABLE","message":"sensitive"}}');self.assertEqual(result['error_status'],'UNAVAILABLE');self.assertTrue(result['usage_unknown']);self.assertNotIn('sensitive',json.dumps(result));self.assertIsNone(result['decision'])
    def test_stop_and_accounting(self):
        d={'candidates':[{'finishReason':'STOP','content':{'parts':[{'text':'{"decision":"sufficient"}'}]}}],'usageMetadata':{'promptTokenCount':100,'candidatesTokenCount':8,'thoughtsTokenCount':20,'totalTokenCount':128}};r=p.classify(200,json.dumps(d).encode());self.assertTrue(r['correct']);self.assertEqual(r['total_tokens'],128);d['candidates'][0]['finishReason']='MAX_TOKENS';self.assertIsNone(p.classify(200,json.dumps(d).encode())['decision']);d['usageMetadata']['totalTokenCount']=1
        with self.assertRaises(ValueError):p.classify(200,json.dumps(d).encode())
    def test_exact_mapping(self):
        d={'model':p.live.MODEL,'store':False,'input':'test prompt','system_instruction':'system text','generation_config':{'temperature':1.0,'seed':74001,'max_output_tokens':192},'response_format':{'mime_type':'application/json','schema':{'type':'object'}}};r=json.loads(p.build_body(json.dumps(d).encode()));self.assertEqual(r['systemInstruction']['parts'][0]['text'],d['system_instruction']);self.assertEqual(r['contents'][0]['parts'][0]['text'],d['input']);self.assertEqual(r['generationConfig']['responseJsonSchema'],d['response_format']['schema']);self.assertEqual(r['generationConfig']['maxOutputTokens'],192)
