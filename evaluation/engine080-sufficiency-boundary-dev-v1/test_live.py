import copy
import json
import unittest
from live import admit, parse_reply, PRIOR, REPO, BRANCH, WORKFLOW, TARGET, MODEL

class LiveTests(unittest.TestCase):
    def test_identity_and_history_deny(self):
        head='a'*40; ref='refs/heads/'+BRANCH; current=90000000000
        env={'GITHUB_ACTIONS':'true','GITHUB_REPOSITORY':REPO,'GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_REF':ref,'GITHUB_RUN_ATTEMPT':'1','GITHUB_SHA':head,'GITHUB_WORKFLOW_SHA':head,'GITHUB_WORKFLOW_REF':f'{REPO}/{WORKFLOW}@{ref}','ENGINE080_TARGET':TARGET,'GITHUB_RUN_ID':str(current)}
        def row(id,sha,status,conclusion): return {'id':id,'head_sha':sha,'status':status,'conclusion':conclusion,'run_attempt':1,'head_branch':BRANCH,'event':'workflow_dispatch','path':WORKFLOW}
        history={'total_count':4,'workflow_runs':[row(current,head,'in_progress',None)]+[row(i,s,'completed','failure') for i,s in PRIOR.items()]}
        self.assertEqual(admit(env,head,history),current)
        for k in ('GITHUB_RUN_ATTEMPT','GITHUB_WORKFLOW_SHA','ENGINE080_TARGET','GITHUB_REF'):
            with self.assertRaises(ValueError): admit(dict(env,**{k:'wrong'}),head,history)
        for mutation in ('duplicate','incomplete','prior'):
            h=copy.deepcopy(history)
            if mutation=='duplicate':h['workflow_runs'].append(h['workflow_runs'][0]);h['total_count']+=1
            if mutation=='incomplete':h['total_count']+=1
            if mutation=='prior':h['workflow_runs'][1]['status']='in_progress'
            with self.assertRaises(ValueError): admit(env,head,h)

    def test_strict_output_and_accounting(self):
        def response(text,status='completed'):
            return {'model':MODEL,'status':status,'usage':{'total_input_tokens':100,'total_output_tokens':20,'total_tokens':120},'steps':[{'type':'model_output','content':[{'type':'text','text':text}]}]}
        d=response('{"decision":"sufficient"}');u,t,p=parse_reply(d,'sufficiency');self.assertEqual(u.total_tokens,120);self.assertIsNone(p);self.assertEqual(json.loads(t),{'decision':'sufficient'})
        for text in ('{"decision":"sufficient"} junk','{"decision":"sufficient","decision":"mixed"}','{"decision":"sufficient","extra":1}','{"decision":"unknown"}'):
            self.assertEqual(parse_reply(response(text),'sufficiency')[2],'invalid_output')
        self.assertEqual(parse_reply(response('{}','incomplete'),'sufficiency')[2],'incomplete')
        self.assertEqual(parse_reply(response('{"identity_scope":"wrong","relation_scope":"requested_relation","scope_risk":"none"}'),'qualification')[2],'invalid_output')
        for mutate in ({'model':'other'},{'usage':{}},{'usage':{'total_input_tokens':100,'total_output_tokens':193,'total_tokens':293}}):
            with self.assertRaises(ValueError):parse_reply(dict(d,**mutate),'sufficiency')
