import json
import unittest
import groq_strict_compare as g

class GroqStrictCompareTests(unittest.TestCase):
    def test_strict_schema_and_budget(self):
        label={'type':'string','enum':['sufficient','insufficient','mixed'],'description':'diagnostic only'}
        schema={'$defs':{'EvidenceSufficiencyLabel':label},'properties':{'decision':{'$ref':'#/$defs/EvidenceSufficiencyLabel'}},'required':['decision'],'additionalProperties':False,'type':'object'}
        raw={'model':g.live.MODEL,'store':False,'input':'question','system_instruction':'system','generation_config':{'max_output_tokens':192,'seed':74001,'temperature':1.0},'response_format':{'mime_type':'application/json','schema':schema}}
        r=json.loads(g.body_for(json.dumps(raw).encode()));self.assertEqual(r['messages'],[{'role':'system','content':'system'},{'role':'user','content':'question'}]);self.assertTrue(r['response_format']['json_schema']['strict']);self.assertEqual(r['response_format']['json_schema']['schema']['properties']['decision'],label);self.assertEqual(r['max_completion_tokens'],1024);self.assertEqual(r['reasoning_effort'],'medium')
        schema['required']=[]
        with self.assertRaises(ValueError):g.body_for(json.dumps(raw).encode())
    def test_error_category_and_usage(self):
        self.assertEqual(g.classify(400,b'{"error":{"code":"json_validate_failed","message":"private text"}}')['error_category'],'json_validation');self.assertNotIn('private text',json.dumps(g.classify(400,b'{"error":{"message":"private text"}}')))
        d={'model':g.MODEL,'usage':{'prompt_tokens':100,'completion_tokens':400,'total_tokens':500},'choices':[{'finish_reason':'stop','message':{'content':'{"decision":"insufficient"}'}}]};self.assertEqual(g.classify(200,json.dumps(d).encode())['decision'],'insufficient')
        d['usage']['completion_tokens']=1025;d['usage']['total_tokens']=1125
        with self.assertRaises(ValueError):g.classify(200,json.dumps(d).encode())
