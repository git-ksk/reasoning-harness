import copy
import json
import unittest
from live import admit, parse_reply, PRIOR, REPO, BRANCH, WORKFLOW, TARGET, MODEL, CONTINUATION, FIRST_RUN, FIRST_HEAD, HERE, first_observation, WIRE_SHA

class LiveTests(unittest.TestCase):
    def test_identity_and_history_deny(self):
        head='a'*40; ref='refs/heads/'+BRANCH; current=90000000000
        env={'GITHUB_ACTIONS':'true','GITHUB_REPOSITORY':REPO,'GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_REF':ref,'GITHUB_RUN_ATTEMPT':'1','GITHUB_SHA':head,'GITHUB_WORKFLOW_SHA':head,'GITHUB_WORKFLOW_REF':f'{REPO}/{WORKFLOW}@{ref}','ENGINE080_TARGET':TARGET,'GITHUB_RUN_ID':str(current)}
        def row(id,sha,status,conclusion): return {'id':id,'head_sha':sha,'status':status,'conclusion':conclusion,'run_attempt':1,'head_branch':BRANCH,'event':'workflow_dispatch','path':WORKFLOW}
        history={'total_count':4,'workflow_runs':[row(current,head,'in_progress',None)]+[row(i,s,'completed','failure') for i,s in PRIOR.items()]}
        self.assertEqual(admit(env,head,history),current)
        successor=copy.deepcopy(history)
        successor['workflow_runs'].append(row(FIRST_RUN,FIRST_HEAD,'completed','failure'))
        successor['total_count']+=1
        self.assertEqual(admit(dict(env,ENGINE080_TARGET=CONTINUATION),head,successor,continuation=True),current)
        with self.assertRaises(ValueError): admit(env,head,successor)
        with self.assertRaises(ValueError): admit(dict(env,ENGINE080_TARGET=CONTINUATION),head,history,continuation=True)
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

    def test_first_archive_immutable_and_remainder_scope(self):
        import hashlib
        from pathlib import Path
        archive=HERE/f'live-observation-{FIRST_RUN}'
        manifest=json.loads((archive/'manifest.json').read_text())
        self.assertEqual(len(manifest['files']),47)
        self.assertEqual({p.name for p in archive.iterdir()},set(manifest['files'])|{'manifest.json'})
        for name,digest in manifest['files'].items():
            self.assertEqual(hashlib.sha256((archive/name).read_bytes()).hexdigest(),digest)
        pins=json.loads((HERE/'paired-pins.json').read_text())['slots']
        summary=json.loads((archive/'summary.json').read_text())
        self.assertEqual([s['slot'] for s in summary['slots']],[s['slot'] for s in pins[:11]])
        self.assertEqual(summary['slots'][-1]['slot'],'S06-binding')
        self.assertEqual(pins[11]['slot'],'S06-qualification')
        self.assertEqual(len(pins[11:]),10)
        self.assertFalse(any((archive/(s['slot']+'.dispatch.json')).exists() for s in pins[11:]))

    def test_revised_scope_and_partial_scoring(self):
        from live import REVISED, REMAINDER_RUN, REMAINDER_HEAD, archived_scores, score_revised
        head='a'*40; ref='refs/heads/'+BRANCH; current=90000000001
        env={'GITHUB_ACTIONS':'true','GITHUB_REPOSITORY':REPO,'GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_REF':ref,'GITHUB_RUN_ATTEMPT':'1','GITHUB_SHA':head,'GITHUB_WORKFLOW_SHA':head,'GITHUB_WORKFLOW_REF':f'{REPO}/{WORKFLOW}@{ref}','ENGINE080_TARGET':REVISED,'GITHUB_RUN_ID':str(current)}
        def row(id,sha,status,conclusion): return {'id':id,'head_sha':sha,'status':status,'conclusion':conclusion,'run_attempt':1,'head_branch':BRANCH,'event':'workflow_dispatch','path':WORKFLOW}
        prior=dict(PRIOR);prior[FIRST_RUN]=FIRST_HEAD;prior[REMAINDER_RUN]=REMAINDER_HEAD
        h={'total_count':len(prior)+1,'workflow_runs':[row(current,head,'in_progress',None)]+[row(i,s,'completed','failure') for i,s in prior.items()]}
        self.assertEqual(admit(env,head,h,revised=True),current)
        with self.assertRaises(ValueError): admit(env,head,h,continuation=True,revised=True)
        with self.assertRaises(ValueError): admit(env,head,dict(h,total_count=1),revised=True)
        rows=score_revised({'S02-sufficiency':'{"decision":"insufficient"}'},archived_scores())['rows']
        self.assertEqual(len(rows),12)
        self.assertEqual(sum(r['previously_measured'] for r in rows),7)
        self.assertEqual(sum(r['decision'] is not None for r in rows),1)
        s02=next(r for r in rows if r['id']=='S02')
        self.assertEqual(s02['previous_decision'],'sufficient')
        self.assertTrue(s02['label_correct'])
        self.assertFalse(s02['eligibility_with_archived_qualification'])

    def test_expanded_scope_and_partial_scoring(self):
        from live import EXPANDED, V2_RUN, V2_HEAD, REMAINDER_RUN, REMAINDER_HEAD, archived_scores, score_revised
        head='b'*40; ref='refs/heads/'+BRANCH; current=90000000002
        env={'GITHUB_ACTIONS':'true','GITHUB_REPOSITORY':REPO,'GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_REF':ref,'GITHUB_RUN_ATTEMPT':'1','GITHUB_SHA':head,'GITHUB_WORKFLOW_SHA':head,'GITHUB_WORKFLOW_REF':f'{REPO}/{WORKFLOW}@{ref}','ENGINE080_TARGET':EXPANDED,'GITHUB_RUN_ID':str(current)}
        def row(id,sha,status,conclusion): return {'id':id,'head_sha':sha,'status':status,'conclusion':conclusion,'run_attempt':1,'head_branch':BRANCH,'event':'workflow_dispatch','path':WORKFLOW}
        prior=dict(PRIOR);prior.update({FIRST_RUN:FIRST_HEAD,REMAINDER_RUN:REMAINDER_HEAD,V2_RUN:V2_HEAD})
        h={'total_count':len(prior)+1,'workflow_runs':[row(current,head,'in_progress',None)]+[row(i,s,'completed','failure') for i,s in prior.items()]}
        self.assertEqual(admit(env,head,h,expanded=True),current)
        with self.assertRaises(ValueError): admit(env,head,h,revised=True,expanded=True)
        with self.assertRaises(ValueError): admit(env,head,dict(h,total_count=1),expanded=True)
        rows=score_revised({'X01-sufficiency':'{"decision":"insufficient"}'},archived_scores(expanded=True),expanded=True)['rows']
        self.assertEqual(len(rows),12)
        self.assertEqual(sum(r['previously_measured'] for r in rows),0)
        self.assertEqual(sum(r['decision'] is not None for r in rows),1)
        self.assertTrue(rows[0]['label_correct'])

    def test_complex_scope_and_partial_scoring(self):
        from live import COMPLEX, V2_RUN, V2_HEAD, EXPANDED_RUN, EXPANDED_HEAD, REMAINDER_RUN, REMAINDER_HEAD, archived_scores, score_revised
        head='c'*40; ref='refs/heads/'+BRANCH; current=90000000003
        env={'GITHUB_ACTIONS':'true','GITHUB_REPOSITORY':REPO,'GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_REF':ref,'GITHUB_RUN_ATTEMPT':'1','GITHUB_SHA':head,'GITHUB_WORKFLOW_SHA':head,'GITHUB_WORKFLOW_REF':f'{REPO}/{WORKFLOW}@{ref}','ENGINE080_TARGET':COMPLEX,'GITHUB_RUN_ID':str(current)}
        def row(id,sha,status,conclusion): return {'id':id,'head_sha':sha,'status':status,'conclusion':conclusion,'run_attempt':1,'head_branch':BRANCH,'event':'workflow_dispatch','path':WORKFLOW}
        prior=dict(PRIOR);prior.update({FIRST_RUN:FIRST_HEAD,REMAINDER_RUN:REMAINDER_HEAD,V2_RUN:V2_HEAD,EXPANDED_RUN:EXPANDED_HEAD})
        h={'total_count':len(prior)+1,'workflow_runs':[row(current,head,'in_progress',None)]+[row(i,s,'completed','success' if i==EXPANDED_RUN else 'failure') for i,s in prior.items()]}
        self.assertEqual(admit(env,head,h,complex=True),current)
        with self.assertRaises(ValueError): admit(env,head,h,complex=True,expanded=True)
        with self.assertRaises(ValueError): admit(env,head,dict(h,total_count=1),complex=True)
        rows=score_revised({'Y01-sufficiency':'{"decision":"sufficient"}'},archived_scores(complex=True),complex=True)['rows']
        self.assertEqual(len(rows),24)
        self.assertEqual(sum(r['previously_measured'] for r in rows),0)
        self.assertEqual(sum(r['decision'] is not None for r in rows),1)
        self.assertTrue(rows[0]['label_correct'])

    def test_audited_scope_and_partial_scoring(self):
        from live import AUDITED, V2_RUN, V2_HEAD, EXPANDED_RUN, EXPANDED_HEAD, COMPLEX_RUN, COMPLEX_HEAD, REMAINDER_RUN, REMAINDER_HEAD, archived_scores, score_revised
        head='d'*40; ref='refs/heads/'+BRANCH; current=90000000004
        env={'GITHUB_ACTIONS':'true','GITHUB_REPOSITORY':REPO,'GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_REF':ref,'GITHUB_RUN_ATTEMPT':'1','GITHUB_SHA':head,'GITHUB_WORKFLOW_SHA':head,'GITHUB_WORKFLOW_REF':f'{REPO}/{WORKFLOW}@{ref}','ENGINE080_TARGET':AUDITED,'GITHUB_RUN_ID':str(current)}
        def row(id,sha,status,conclusion): return {'id':id,'head_sha':sha,'status':status,'conclusion':conclusion,'run_attempt':1,'head_branch':BRANCH,'event':'workflow_dispatch','path':WORKFLOW}
        prior=dict(PRIOR);prior.update({FIRST_RUN:FIRST_HEAD,REMAINDER_RUN:REMAINDER_HEAD,V2_RUN:V2_HEAD,EXPANDED_RUN:EXPANDED_HEAD,COMPLEX_RUN:COMPLEX_HEAD})
        h={'total_count':len(prior)+1,'workflow_runs':[row(current,head,'in_progress',None)]+[row(i,s,'completed','success' if i==EXPANDED_RUN else 'failure') for i,s in prior.items()]}
        self.assertEqual(admit(env,head,h,audited=True),current)
        with self.assertRaises(ValueError): admit(env,head,h,audited=True,complex=True)
        with self.assertRaises(ValueError): admit(env,head,dict(h,total_count=1),audited=True)
        rows=score_revised({'A-S01-sufficiency':'{"decision":"sufficient"}'},archived_scores(audited=True),audited=True)['rows']
        self.assertEqual(len(rows),48)
        self.assertEqual(sum(r['previously_measured'] for r in rows),0)
        self.assertEqual(sum(r['decision'] is not None for r in rows),1)
        self.assertTrue(rows[0]['label_correct'])

    def test_audited_remainder_admission_and_immutable_slots(self):
        from live import AUDITED, AUDITED_REMAINDER, AUDITED_RUN, AUDITED_HEAD, V2_RUN, V2_HEAD, EXPANDED_RUN, EXPANDED_HEAD, COMPLEX_RUN, COMPLEX_HEAD, REMAINDER_RUN, REMAINDER_HEAD, audited_first_observation, score_revised
        import hashlib
        import tempfile
        from pathlib import Path
        head='e'*40; ref='refs/heads/'+BRANCH; current=90000000005
        env={'GITHUB_ACTIONS':'true','GITHUB_REPOSITORY':REPO,'GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_REF':ref,'GITHUB_RUN_ATTEMPT':'1','GITHUB_SHA':head,'GITHUB_WORKFLOW_SHA':head,'GITHUB_WORKFLOW_REF':f'{REPO}/{WORKFLOW}@{ref}','ENGINE080_TARGET':AUDITED_REMAINDER,'GITHUB_RUN_ID':str(current)}
        def row(id,sha,status,conclusion): return {'id':id,'head_sha':sha,'status':status,'conclusion':conclusion,'run_attempt':1,'head_branch':BRANCH,'event':'workflow_dispatch','path':WORKFLOW}
        prior=dict(PRIOR);prior.update({FIRST_RUN:FIRST_HEAD,REMAINDER_RUN:REMAINDER_HEAD,V2_RUN:V2_HEAD,EXPANDED_RUN:EXPANDED_HEAD,COMPLEX_RUN:COMPLEX_HEAD,AUDITED_RUN:AUDITED_HEAD})
        h={'total_count':len(prior)+1,'workflow_runs':[row(current,head,'in_progress',None)]+[row(i,s,'completed','success' if i==EXPANDED_RUN else 'failure') for i,s in prior.items()]}
        self.assertEqual(admit(env,head,h,audited=True,audited_remainder=True),current)
        with self.assertRaises(ValueError): admit(env,head,h,audited_remainder=True)
        with self.assertRaises(ValueError): admit(dict(env,ENGINE080_TARGET=AUDITED),head,h,audited=True)
        with self.assertRaises(ValueError): admit(env,head,dict(h,total_count=1),audited=True,audited_remainder=True)
        archive=HERE/f'live-observation-{AUDITED_RUN}'
        pins=json.loads((HERE/'audited-pins-v1.json').read_text())['slots']
        manifest=json.loads((archive/'manifest.json').read_text())
        self.assertEqual(len(manifest['files']),67)
        self.assertEqual({p.name for p in archive.iterdir()},set(manifest['files'])|{'manifest.json'})
        for name,digest in manifest['files'].items(): self.assertEqual(hashlib.sha256((archive/name).read_bytes()).hexdigest(),digest)
        summary=json.loads((archive/'summary.json').read_text())
        self.assertEqual([x['slot'] for x in summary['slots']],[x['slot'] for x in pins[:16]])
        self.assertEqual(pins[15]['slot'],'A-X04-sufficiency')
        self.assertEqual(pins[16]['slot'],'A-X05-sufficiency')
        self.assertEqual(len(pins[16:]),32)
        self.assertFalse(any((archive/(x['slot']+'.dispatch.json')).exists() for x in pins[16:]))
        with tempfile.TemporaryDirectory() as d:
            p=Path(d); (p/'manifest.json').write_text('{}')
            with self.assertRaises(ValueError): audited_first_observation([],p)
        rows=score_revised({'A-S01-sufficiency':'{"decision":"sufficient"}','A-X05-sufficiency':'{"decision":"insufficient"}'},[],audited=True)['rows']
        self.assertEqual(len(rows),48)
        self.assertEqual(sum(r['decision'] is not None for r in rows),2)
        self.assertIsNone(next(r for r in rows if r['id']=='A-X04')['decision'])

    def test_audited_recovery_exact_pending_and_admission(self):
        from live import AUDITED_RECOVERY, AUDITED_RUN, AUDITED_HEAD, AUDITED_REMAINDER_RUN, AUDITED_REMAINDER_HEAD, V2_RUN, V2_HEAD, EXPANDED_RUN, EXPANDED_HEAD, COMPLEX_RUN, COMPLEX_HEAD, REMAINDER_RUN, REMAINDER_HEAD, audited_recovery_observations
        import tempfile
        from pathlib import Path
        head='f'*40; ref='refs/heads/'+BRANCH; current=90000000006
        env={'GITHUB_ACTIONS':'true','GITHUB_REPOSITORY':REPO,'GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_REF':ref,'GITHUB_RUN_ATTEMPT':'1','GITHUB_SHA':head,'GITHUB_WORKFLOW_SHA':head,'GITHUB_WORKFLOW_REF':f'{REPO}/{WORKFLOW}@{ref}','ENGINE080_TARGET':AUDITED_RECOVERY,'GITHUB_RUN_ID':str(current)}
        def row(id,sha,status,conclusion): return {'id':id,'head_sha':sha,'status':status,'conclusion':conclusion,'run_attempt':1,'head_branch':BRANCH,'event':'workflow_dispatch','path':WORKFLOW}
        prior=dict(PRIOR);prior.update({FIRST_RUN:FIRST_HEAD,REMAINDER_RUN:REMAINDER_HEAD,V2_RUN:V2_HEAD,EXPANDED_RUN:EXPANDED_HEAD,COMPLEX_RUN:COMPLEX_HEAD,AUDITED_RUN:AUDITED_HEAD,AUDITED_REMAINDER_RUN:AUDITED_REMAINDER_HEAD})
        h={'total_count':len(prior)+1,'workflow_runs':[row(current,head,'in_progress',None)]+[row(i,s,'completed','success' if i==EXPANDED_RUN else 'failure') for i,s in prior.items()]}
        self.assertEqual(admit(env,head,h,audited=True,audited_recovery=True),current)
        with self.assertRaises(ValueError): admit(env,head,h,audited=True,audited_recovery=True,audited_remainder=True)
        with self.assertRaises(ValueError): admit(env,head,h,audited=True,audited_remainder=True)
        with self.assertRaises(ValueError): admit(env,head,dict(h,total_count=1),audited=True,audited_recovery=True)
        pins=json.loads((HERE/'audited-pins-v1.json').read_text())['slots']
        a=HERE/f'live-observation-{AUDITED_REMAINDER_RUN}'
        s=json.loads((a/'summary.json').read_text())
        self.assertEqual([x['slot'] for x in s['slots']],[x['slot'] for x in pins[16:22]])
        self.assertEqual(pins[21]['slot'],'A-X10-sufficiency')
        self.assertEqual(len([pins[15],pins[21],*pins[22:]]),28)
        self.assertFalse(any((a/(x['slot']+'.dispatch.json')).exists() for x in pins[22:]))
        self.assertEqual(sum(r['label_correct'] is True for r in s['scores']['rows']),19)

    def test_causal_contrasts_and_admission(self):
        from live import CAUSAL, CAUSAL_CASES_SHA, AUDITED_RUN, AUDITED_HEAD, AUDITED_REMAINDER_RUN, AUDITED_REMAINDER_HEAD, AUDITED_RECOVERY_RUN, AUDITED_RECOVERY_HEAD, V2_RUN, V2_HEAD, EXPANDED_RUN, EXPANDED_HEAD, COMPLEX_RUN, COMPLEX_HEAD, REMAINDER_RUN, REMAINDER_HEAD, archived_scores, score_revised, sha
        head='a'*40; ref='refs/heads/'+BRANCH; current=90000000007
        env={'GITHUB_ACTIONS':'true','GITHUB_REPOSITORY':REPO,'GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_REF':ref,'GITHUB_RUN_ATTEMPT':'1','GITHUB_SHA':head,'GITHUB_WORKFLOW_SHA':head,'GITHUB_WORKFLOW_REF':f'{REPO}/{WORKFLOW}@{ref}','ENGINE080_TARGET':CAUSAL,'GITHUB_RUN_ID':str(current)}
        def row(id,sha,status,conclusion): return {'id':id,'head_sha':sha,'status':status,'conclusion':conclusion,'run_attempt':1,'head_branch':BRANCH,'event':'workflow_dispatch','path':WORKFLOW}
        prior=dict(PRIOR);prior.update({FIRST_RUN:FIRST_HEAD,REMAINDER_RUN:REMAINDER_HEAD,V2_RUN:V2_HEAD,EXPANDED_RUN:EXPANDED_HEAD,COMPLEX_RUN:COMPLEX_HEAD,AUDITED_RUN:AUDITED_HEAD,AUDITED_REMAINDER_RUN:AUDITED_REMAINDER_HEAD,AUDITED_RECOVERY_RUN:AUDITED_RECOVERY_HEAD})
        h={'total_count':len(prior)+1,'workflow_runs':[row(current,head,'in_progress',None)]+[row(i,s,'completed','success' if i==EXPANDED_RUN else 'failure') for i,s in prior.items()]}
        self.assertEqual(admit(env,head,h,causal=True),current)
        with self.assertRaises(ValueError): admit(env,head,h,causal=True,audited=True)
        with self.assertRaises(ValueError): admit(env,head,dict(h,total_count=1),causal=True)
        c=json.loads((HERE/'causal-cases-v1.json').read_text());p=json.loads((HERE/'causal-cases-v1-plan.json').read_text());self.assertEqual(sha((HERE/'causal-cases-v1.json').read_bytes()),CAUSAL_CASES_SHA);self.assertEqual(p['cases_sha256'],CAUSAL_CASES_SHA)
        self.assertEqual(len(c),10);self.assertEqual([x['expected'] for x in c],['sufficient','sufficient','insufficient','sufficient','insufficient','insufficient','insufficient','sufficient','sufficient','sufficient'])
        rows=score_revised({'C01-sufficiency':'{"decision":"sufficient"}'},archived_scores(causal=True),causal=True)['rows']
        self.assertEqual(len(rows),10);self.assertEqual(sum(r['decision'] is not None for r in rows),1);self.assertTrue(rows[0]['label_correct'])

    def test_hydrogen_admission_and_pins(self):
        from live import HYDROGEN, HYDROGEN_MODEL, HYDROGEN_PINS_SHA, CAUSAL_RUN, CAUSAL_HEAD, CAUSAL_PINS_SHA, AUDITED_RUN, AUDITED_HEAD, AUDITED_REMAINDER_RUN, AUDITED_REMAINDER_HEAD, AUDITED_RECOVERY_RUN, AUDITED_RECOVERY_HEAD, V2_RUN, V2_HEAD, EXPANDED_RUN, EXPANDED_HEAD, COMPLEX_RUN, COMPLEX_HEAD, REMAINDER_RUN, REMAINDER_HEAD, sha, parse_reply
        head='b'*40; ref='refs/heads/'+BRANCH; current=90000000008
        env={'GITHUB_ACTIONS':'true','GITHUB_REPOSITORY':REPO,'GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_REF':ref,'GITHUB_RUN_ATTEMPT':'1','GITHUB_SHA':head,'GITHUB_WORKFLOW_SHA':head,'GITHUB_WORKFLOW_REF':f'{REPO}/{WORKFLOW}@{ref}','ENGINE080_TARGET':HYDROGEN,'GITHUB_RUN_ID':str(current)}
        def row(id,sha,status,conclusion): return {'id':id,'head_sha':sha,'status':status,'conclusion':conclusion,'run_attempt':1,'head_branch':BRANCH,'event':'workflow_dispatch','path':WORKFLOW}
        prior=dict(PRIOR);prior.update({FIRST_RUN:FIRST_HEAD,REMAINDER_RUN:REMAINDER_HEAD,V2_RUN:V2_HEAD,EXPANDED_RUN:EXPANDED_HEAD,COMPLEX_RUN:COMPLEX_HEAD,AUDITED_RUN:AUDITED_HEAD,AUDITED_REMAINDER_RUN:AUDITED_REMAINDER_HEAD,AUDITED_RECOVERY_RUN:AUDITED_RECOVERY_HEAD,CAUSAL_RUN:CAUSAL_HEAD})
        h={'total_count':len(prior)+1,'workflow_runs':[row(current,head,'in_progress',None)]+[row(i,s,'completed','success' if i==EXPANDED_RUN else 'failure') for i,s in prior.items()]}
        self.assertEqual(admit(env,head,h,causal=True,hydrogen=True),current)
        with self.assertRaises(ValueError): admit(env,head,h,hydrogen=True)
        with self.assertRaises(ValueError): admit(env,head,h,causal=True)
        raw=(HERE/'causal-hydrogen-pins-v1.json').read_bytes();self.assertEqual(sha(raw),HYDROGEN_PINS_SHA);p=json.loads(raw);self.assertEqual(p['model'],HYDROGEN_MODEL);self.assertEqual(p['source_pins_sha256'],CAUSAL_PINS_SHA);self.assertEqual(len(p['slots']),10)
        old=json.loads((HERE/'causal-pins-v1.json').read_text())['slots']
        self.assertEqual([x['base_wire_sha256'] for x in p['slots']],[x['wire_sha256'] for x in old]);self.assertEqual([x['slot'] for x in p['slots']],[x['slot'] for x in old])
        d={'model':HYDROGEN_MODEL,'usage':{'total_input_tokens':10,'total_output_tokens':4,'total_tokens':14},'status':'completed','steps':[{'type':'model_output','content':[{'type':'text','text':'{"decision":"sufficient"}'}]}]}
        self.assertIsNone(parse_reply(d,'sufficiency',model=HYDROGEN_MODEL)[2])
        with self.assertRaises(ValueError): parse_reply(d,'sufficiency')

    def test_flash38_admission_and_pins(self):
        from live import FLASH38, FLASH38_MODEL, FLASH38_PINS_SHA, HYDROGEN_RUN, HYDROGEN_HEAD, CAUSAL_RUN, CAUSAL_HEAD, CAUSAL_PINS_SHA, AUDITED_RUN, AUDITED_HEAD, AUDITED_REMAINDER_RUN, AUDITED_REMAINDER_HEAD, AUDITED_RECOVERY_RUN, AUDITED_RECOVERY_HEAD, V2_RUN, V2_HEAD, EXPANDED_RUN, EXPANDED_HEAD, COMPLEX_RUN, COMPLEX_HEAD, REMAINDER_RUN, REMAINDER_HEAD, sha, parse_reply
        head='b'*40; ref='refs/heads/'+BRANCH; current=90000000009
        env={'GITHUB_ACTIONS':'true','GITHUB_REPOSITORY':REPO,'GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_REF':ref,'GITHUB_RUN_ATTEMPT':'1','GITHUB_SHA':head,'GITHUB_WORKFLOW_SHA':head,'GITHUB_WORKFLOW_REF':f'{REPO}/{WORKFLOW}@{ref}','ENGINE080_TARGET':FLASH38,'GITHUB_RUN_ID':str(current)}
        def row(id,sha,status,conclusion): return {'id':id,'head_sha':sha,'status':status,'conclusion':conclusion,'run_attempt':1,'head_branch':BRANCH,'event':'workflow_dispatch','path':WORKFLOW}
        prior=dict(PRIOR);prior.update({FIRST_RUN:FIRST_HEAD,REMAINDER_RUN:REMAINDER_HEAD,V2_RUN:V2_HEAD,EXPANDED_RUN:EXPANDED_HEAD,COMPLEX_RUN:COMPLEX_HEAD,AUDITED_RUN:AUDITED_HEAD,AUDITED_REMAINDER_RUN:AUDITED_REMAINDER_HEAD,AUDITED_RECOVERY_RUN:AUDITED_RECOVERY_HEAD,CAUSAL_RUN:CAUSAL_HEAD,HYDROGEN_RUN:HYDROGEN_HEAD})
        h={'total_count':len(prior)+1,'workflow_runs':[row(current,head,'in_progress',None)]+[row(i,s,'completed','success' if i==EXPANDED_RUN else 'failure') for i,s in prior.items()]}
        self.assertEqual(admit(env,head,h,causal=True,flash38=True),current)
        with self.assertRaises(ValueError): admit(env,head,h,flash38=True)
        with self.assertRaises(ValueError): admit(env,head,h,causal=True)
        raw=(HERE/'causal-flash38-pins-v1.json').read_bytes();self.assertEqual(sha(raw),FLASH38_PINS_SHA);p=json.loads(raw);self.assertEqual(p['model'],FLASH38_MODEL);self.assertEqual(p['source_pins_sha256'],CAUSAL_PINS_SHA);self.assertEqual(len(p['slots']),10)
        old=json.loads((HERE/'causal-pins-v1.json').read_text())['slots']
        self.assertEqual([x['base_wire_sha256'] for x in p['slots']],[x['wire_sha256'] for x in old]);self.assertEqual([x['slot'] for x in p['slots']],[x['slot'] for x in old])
        d={'model':FLASH38_MODEL,'usage':{'total_input_tokens':10,'total_output_tokens':4,'total_tokens':14},'status':'completed','steps':[{'type':'model_output','content':[{'type':'text','text':'{"decision":"sufficient"}'}]}]}
        self.assertIsNone(parse_reply(d,'sufficiency',model=FLASH38_MODEL)[2])
        with self.assertRaises(ValueError): parse_reply(d,'sufficiency')

    def test_generate_probe_admission_and_pins(self):
        from live import GENERATE_PROBE, FLASH38_RUN, FLASH38_HEAD, FLASH38_MODEL, FLASH38_PINS_SHA, HYDROGEN_RUN, HYDROGEN_HEAD, CAUSAL_RUN, CAUSAL_HEAD, CAUSAL_PINS_SHA, AUDITED_RUN, AUDITED_HEAD, AUDITED_REMAINDER_RUN, AUDITED_REMAINDER_HEAD, AUDITED_RECOVERY_RUN, AUDITED_RECOVERY_HEAD, V2_RUN, V2_HEAD, EXPANDED_RUN, EXPANDED_HEAD, COMPLEX_RUN, COMPLEX_HEAD, REMAINDER_RUN, REMAINDER_HEAD, sha, parse_reply
        head='b'*40; ref='refs/heads/'+BRANCH; current=90000000010
        env={'GITHUB_ACTIONS':'true','GITHUB_REPOSITORY':REPO,'GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_REF':ref,'GITHUB_RUN_ATTEMPT':'1','GITHUB_SHA':head,'GITHUB_WORKFLOW_SHA':head,'GITHUB_WORKFLOW_REF':f'{REPO}/{WORKFLOW}@{ref}','ENGINE080_TARGET':GENERATE_PROBE,'GITHUB_RUN_ID':str(current)}
        def row(id,sha,status,conclusion): return {'id':id,'head_sha':sha,'status':status,'conclusion':conclusion,'run_attempt':1,'head_branch':BRANCH,'event':'workflow_dispatch','path':WORKFLOW}
        prior=dict(PRIOR);prior.update({FIRST_RUN:FIRST_HEAD,REMAINDER_RUN:REMAINDER_HEAD,V2_RUN:V2_HEAD,EXPANDED_RUN:EXPANDED_HEAD,COMPLEX_RUN:COMPLEX_HEAD,AUDITED_RUN:AUDITED_HEAD,AUDITED_REMAINDER_RUN:AUDITED_REMAINDER_HEAD,AUDITED_RECOVERY_RUN:AUDITED_RECOVERY_HEAD,CAUSAL_RUN:CAUSAL_HEAD,HYDROGEN_RUN:HYDROGEN_HEAD,FLASH38_RUN:FLASH38_HEAD})
        h={'total_count':len(prior)+1,'workflow_runs':[row(current,head,'in_progress',None)]+[row(i,s,'completed','success' if i==EXPANDED_RUN else 'failure') for i,s in prior.items()]}
        self.assertEqual(admit(env,head,h,causal=True,flash38=True,generate_probe=True),current)
        with self.assertRaises(ValueError): admit(env,head,h,flash38=True)
        with self.assertRaises(ValueError): admit(env,head,h,causal=True)
        raw=(HERE/'causal-flash38-pins-v1.json').read_bytes();self.assertEqual(sha(raw),FLASH38_PINS_SHA);p=json.loads(raw);self.assertEqual(p['model'],FLASH38_MODEL);self.assertEqual(p['source_pins_sha256'],CAUSAL_PINS_SHA);self.assertEqual(len(p['slots']),10)
        old=json.loads((HERE/'causal-pins-v1.json').read_text())['slots']
        self.assertEqual([x['base_wire_sha256'] for x in p['slots']],[x['wire_sha256'] for x in old]);self.assertEqual([x['slot'] for x in p['slots']],[x['slot'] for x in old])
        d={'model':FLASH38_MODEL,'usage':{'total_input_tokens':10,'total_output_tokens':4,'total_tokens':14},'status':'completed','steps':[{'type':'model_output','content':[{'type':'text','text':'{"decision":"sufficient"}'}]}]}
        self.assertIsNone(parse_reply(d,'sufficiency',model=FLASH38_MODEL)[2])
        with self.assertRaises(ValueError): parse_reply(d,'sufficiency')

    def test_flash36_admission_and_pins(self):
        from live import FLASH36, GENERATE_RUN, GENERATE_HEAD, FLASH38_RUN, FLASH38_HEAD, FLASH36_MODEL, FLASH36_PINS_SHA, HYDROGEN_RUN, HYDROGEN_HEAD, CAUSAL_RUN, CAUSAL_HEAD, CAUSAL_PINS_SHA, AUDITED_RUN, AUDITED_HEAD, AUDITED_REMAINDER_RUN, AUDITED_REMAINDER_HEAD, AUDITED_RECOVERY_RUN, AUDITED_RECOVERY_HEAD, V2_RUN, V2_HEAD, EXPANDED_RUN, EXPANDED_HEAD, COMPLEX_RUN, COMPLEX_HEAD, REMAINDER_RUN, REMAINDER_HEAD, sha, parse_reply
        head='b'*40; ref='refs/heads/'+BRANCH; current=90000000011
        env={'GITHUB_ACTIONS':'true','GITHUB_REPOSITORY':REPO,'GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_REF':ref,'GITHUB_RUN_ATTEMPT':'1','GITHUB_SHA':head,'GITHUB_WORKFLOW_SHA':head,'GITHUB_WORKFLOW_REF':f'{REPO}/{WORKFLOW}@{ref}','ENGINE080_TARGET':FLASH36,'GITHUB_RUN_ID':str(current)}
        def row(id,sha,status,conclusion): return {'id':id,'head_sha':sha,'status':status,'conclusion':conclusion,'run_attempt':1,'head_branch':BRANCH,'event':'workflow_dispatch','path':WORKFLOW}
        prior=dict(PRIOR);prior.update({FIRST_RUN:FIRST_HEAD,REMAINDER_RUN:REMAINDER_HEAD,V2_RUN:V2_HEAD,EXPANDED_RUN:EXPANDED_HEAD,COMPLEX_RUN:COMPLEX_HEAD,AUDITED_RUN:AUDITED_HEAD,AUDITED_REMAINDER_RUN:AUDITED_REMAINDER_HEAD,AUDITED_RECOVERY_RUN:AUDITED_RECOVERY_HEAD,CAUSAL_RUN:CAUSAL_HEAD,HYDROGEN_RUN:HYDROGEN_HEAD,FLASH38_RUN:FLASH38_HEAD,GENERATE_RUN:GENERATE_HEAD})
        h={'total_count':len(prior)+1,'workflow_runs':[row(current,head,'in_progress',None)]+[row(i,s,'completed','success' if i==EXPANDED_RUN else 'failure') for i,s in prior.items()]}
        self.assertEqual(admit(env,head,h,causal=True,flash38=True,generate_probe=True,flash36=True),current)
        with self.assertRaises(ValueError): admit(env,head,h,flash38=True)
        with self.assertRaises(ValueError): admit(env,head,h,causal=True)
        raw=(HERE/'causal-flash36-pins-v1.json').read_bytes();self.assertEqual(sha(raw),FLASH36_PINS_SHA);p=json.loads(raw);self.assertEqual(p['model'],FLASH36_MODEL);self.assertEqual(p['source_pins_sha256'],CAUSAL_PINS_SHA);self.assertEqual(len(p['slots']),10)
        old=json.loads((HERE/'causal-pins-v1.json').read_text())['slots']
        self.assertEqual([x['base_wire_sha256'] for x in p['slots']],[x['wire_sha256'] for x in old]);self.assertEqual([x['slot'] for x in p['slots']],[x['slot'] for x in old])
        d={'model':FLASH36_MODEL,'usage':{'total_input_tokens':10,'total_output_tokens':4,'total_tokens':14},'status':'completed','steps':[{'type':'model_output','content':[{'type':'text','text':'{"decision":"sufficient"}'}]}]}
        self.assertIsNone(parse_reply(d,'sufficiency',model=FLASH36_MODEL)[2])
        with self.assertRaises(ValueError): parse_reply(d,'sufficiency')
