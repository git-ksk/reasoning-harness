import json
import unittest
import groq_compare as g

class GroqCompareTests(unittest.TestCase):
    def test_limits(self):
        h=dict(zip(g.RATE_KEYS,['1000','8000','999','7500']));self.assertTrue(g.free_limits(h));h[g.RATE_KEYS[0]]='10000';self.assertFalse(g.free_limits(h));self.assertFalse(g.free_limits({}))
    def test_usage_and_labels(self):
        d={'model':g.MODEL,'usage':{'prompt_tokens':100,'completion_tokens':8,'total_tokens':108},'choices':[{'finish_reason':'stop','message':{'content':'{"decision":"sufficient"}'}}]};self.assertEqual(g.classify(200,json.dumps(d).encode())['decision'],'sufficient');d['choices'][0]['finish_reason']='length';self.assertIsNone(g.classify(200,json.dumps(d).encode())['decision']);self.assertTrue(g.classify(429,b'{}')['usage_unknown'])
    def test_mapping(self):
        w={'model':g.live.MODEL,'store':False,'input':'question','system_instruction':'system','generation_config':{'max_output_tokens':192,'seed':74001,'temperature':1.0},'response_format':{'mime_type':'application/json','schema':{'type':'object'}}};r=json.loads(g.body_for(json.dumps(w).encode()));self.assertEqual(r['messages'][0]['content'],'system');self.assertEqual(r['messages'][1]['content'],'question');self.assertEqual(r['max_completion_tokens'],192);self.assertEqual(r['response_format']['json_schema']['schema'],w['response_format']['schema'])
