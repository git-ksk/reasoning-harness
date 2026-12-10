"""Bounded paired diagnostic using the existing reviewed single-exchange transport."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / 'scripts'))
from evaluation_checkpoint import need, strict_json
from evaluation_signed_numeric_live import exchange, write, key_matches
from evaluation_failure_policy import Failure, Usage, Action, action

MODEL = 'gemini-3.5-flash-lite'
REVISION = '3.5-flash-lite-07-2026'
REPO = 'git-ksk/reasoning-harness'
BRANCH = 'feat/engine-080-semantic-maturity'
WORKFLOW = '.github/workflows/google-quota-single-probe.yml'
TARGET = 'existing-sufficiency-080'
RUNTIME = 'ec1ee29f53ae4d9dcca6525cfde4ed68696355af'
PINS_SHA = '94c7c065178b2021dddb4b77f046105dceaf0eb2c45aaf1e6a1e024f6061e500'
WIRE_SHA = '07d2a304f6a4faae1d53c8b2615505984cf4c74a799657a36647a046e397cad3'
CASES_SHA = '51c41c88f346534fb12773d2241313d71b32ac7ae305716a08ba265cf0a81bd5'
PRIOR = {48438802823:'cc5588e25924c55355041138c6447bb4521f2387', 48086622516:'ce3272a6f7d90c8a4e19a7cd1e5c491cf1c14666',48078792748:'a6f28c20c826296055dd09abe0a069fbb30394a0'}
INTERVAL = 6
MAX_SECONDS = 1200
CAP = 192
MAX_SLOTS = 21
MAX_TOTAL = 140000

def sha(raw): return hashlib.sha256(raw).hexdigest()
def git(*args): return subprocess.check_output(['git',*args],cwd=ROOT,text=True).strip()
def pinned(wire):
    p=(HERE/'paired-pins.json').read_bytes(); w=(HERE/'wire-pins.json').read_bytes()
    need(sha(p)==PINS_SHA and sha(w)==WIRE_SHA and sha((HERE/'cases.json').read_bytes())==CASES_SHA,'pin_digest')
    plan=strict_json(p); body_pins=strict_json(w)
    need(body_pins['paired_pins_sha256']==PINS_SHA and plan['provider_model']==body_pins['model']==MODEL and plan['live_authorized'] is body_pins['live_authorized'] is False,'plan_identity')
    slots=plan['slots']; bodies=body_pins['slots']
    need(len(slots)==len(bodies)==MAX_SLOTS and len({s['slot'] for s in slots})==MAX_SLOTS and plan['max_provider_attempts']==22,'slot_count')
    need({p.name for p in wire.iterdir()}=={s['slot']+'.json' for s in slots},'wire_file_set')
    rows=[]
    for s,b in zip(slots,bodies):
        raw=(wire/(s['slot']+'.json')).read_bytes(); data=strict_json(raw)
        need(s['slot']==b['slot'] and sha(raw)==b['wire_sha256'] and len(raw)==b['wire_bytes'] and 0<len(raw)<=16000,'wire_pin')
        need(data['model']==MODEL and data['store'] is False and data['generation_config']['max_output_tokens']==s['max_output_tokens']==CAP and data['generation_config']['seed']==s['seed'],'wire_policy')
        rows.append((s,raw))
    return rows

def admit(env,head,history):
    ref='refs/heads/'+BRANCH
    need(all(env.get(k)==v for k,v in {'GITHUB_ACTIONS':'true','GITHUB_REPOSITORY':REPO,'GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_REF':ref,'GITHUB_RUN_ATTEMPT':'1','GITHUB_SHA':head,'GITHUB_WORKFLOW_SHA':head,'GITHUB_WORKFLOW_REF':f'{REPO}/{WORKFLOW}@{ref}','ENGINE080_TARGET':TARGET}.items()),'ci_identity')
    current=int(env['GITHUB_RUN_ID']); runs=history['workflow_runs']
    need(history['total_count']==len(runs)==len(PRIOR)+1 and len({r['id'] for r in runs})==len(runs),'dispatch_history')
    for r in runs:
        need(r['run_attempt']==1 and r['head_branch']==BRANCH and r['event']=='workflow_dispatch' and r['path'].split('@',1)[0]==WORKFLOW,'run_identity')
        if r['id']==current: need(r['head_sha']==head and r['status']=='in_progress','current_identity')
        else: need(PRIOR.get(r['id'])==r['head_sha'] and r['status']=='completed' and r['conclusion']=='failure','prior_identity')
    need(current not in PRIOR and any(r['id']==current for r in runs),'current_missing')
    return current

def parse_reply(data,stage):
    need(data.get('model')==MODEL,'model_identity')
    usage=data['usage']; i,o,t=(usage.get(k) for k in ('total_input_tokens','total_output_tokens','total_tokens'))
    need(all(type(v) is int and v>=0 for v in (i,o,t)) and i+o<=t and o<=CAP,'unknown_or_excess_usage')
    u=Usage(1,t,o)
    finish=data.get('status'); need(finish in ('completed','incomplete'),'unexpected_finish')
    if finish=='incomplete': return u,None,'incomplete'
    try:
        text=''.join(p['text'] for s in data['steps'] if s['type']=='model_output' for p in s['content'] if p['type']=='text')
        v=strict_json(text)
        if stage=='sufficiency': need(set(v)=={'decision'} and v['decision'] in ('sufficient','insufficient','mixed'),'invalid_sufficiency')
        elif stage=='binding': need(set(v)=={'target_binding','relation_binding'} and all(x in ('exact','different','unresolved') for x in v.values()),'invalid_binding')
        else:
            allowed={'identity_scope':('exact_target','distinct_target','target_absent','unresolved'),'relation_scope':('requested_relation','different_relation','relation_absent','unresolved'),'scope_risk':('none','identity_mapping','ownership_scope','context_gap','multiple')}
            need(isinstance(v,dict) and set(v)==set(allowed) and all(v[k] in choices for k,choices in allowed.items()),'invalid_qualification')
        return u,text,None
    except (ValueError,KeyError,TypeError): return u,None,'invalid_output'

def run(out,wire,scorer):
    rows=pinned(wire); head=git('rev-parse','HEAD')
    need(not git('status','--porcelain','--untracked-files=no'),'dirty_checkout')
    need(not git('diff',RUNTIME,head,'--','crates/reasoning-harness-core/src','crates/reasoning-harness-providers/src','crates/reasoning-harness-cli/src','Cargo.toml','Cargo.lock'),'runtime_drift')
    history=strict_json(subprocess.check_output(['gh','api',f'repos/{REPO}/actions/workflows/google-quota-single-probe.yml/runs?branch=feat%2Fengine-080-semantic-maturity&event=workflow_dispatch&per_page=100'],timeout=30))
    current=admit(os.environ,head,history)
    key=os.environ.pop('GEMINI_API_KEY',''); fingerprint=os.environ.pop('ENGINE620_GEMINI_KEY_SHA256','')
    need(key_matches(key,fingerprint),'credential_binding')
    out.mkdir(parents=True,exist_ok=False)
    write(out/'execution.json',{'run_id':current,'head':head,'model':MODEL,'revision':REVISION,'wire_sha256':WIRE_SHA,'plan_sha256':PINS_SHA,'credential_binding':True,'max_attempts':22,'no_retry_or_fallback':True})
    start=time.monotonic(); last=start; attempted=metadata=total=output=0; replies={}; terminal=[]; reason=None; pending=None
    def send(slot,method,path,body):
        raw,events=exchange(key,method,path,body,lambda e:write(out/(slot+'.http.jsonl'),e,append=True))
        need([e['event'] for e in events]==['attempt_start','http_headers','http_response'] and len({e['call_id'] for e in events})==1,'http_evidence')
        with (out/(slot+'.raw.json')).open('xb') as f: f.write(raw);f.flush();os.fsync(f.fileno())
        return strict_json(raw)
    try:
        metadata=1
        m=send('metadata','GET','/v1beta/models/'+MODEL,None)
        need(m['name']=='models/'+MODEL and m['version']==REVISION,'model_revision')
        for slot,body in rows:
            delay=max(0,INTERVAL-(time.monotonic()-last));time.sleep(delay)
            need(time.monotonic()-last>=INTERVAL and time.monotonic()-start+305<=MAX_SECONDS,'deadline_or_pacing')
            need(attempted<MAX_SLOTS and total+len(body)+2048<=MAX_TOTAL and output+CAP<=MAX_SLOTS*CAP,'prospective_budget')
            pending=slot['slot']; write(out/(pending+'.dispatch.json'),{'slot':slot,'wire_sha256':sha(body)})
            attempted+=1;last=time.monotonic()
            data=send(pending,'POST','/v1beta/interactions',body)
            u,text,problem=parse_reply(data,slot['stage']);total+=u.total_tokens;output+=u.output_tokens
            need(total<=MAX_TOTAL and output<=MAX_SLOTS*CAP,'observed_budget')
            if problem:
                need(action(Failure.MODEL_OUTPUT,u)==Action.CONTINUE,'failure_policy')
            else: replies[pending]=text
            item={'slot':pending,'state':'failed' if problem else 'parsed','reason':problem,'total_tokens':u.total_tokens,'input_tokens':data['usage']['total_input_tokens'],'output_tokens':u.output_tokens,'latency_ms':int((time.monotonic()-last)*1000)}
            write(out/(pending+'.terminal.json'),item);terminal.append(item);pending=None
            if slot['stage']=='qualification': time.sleep(3)
    except Exception as exc:
        reason=str(exc) if type(exc).__name__=='CheckpointError' and str(exc).replace('_','').isalnum() else type(exc).__name__
    if pending is not None:
        terminal.append({'slot':pending,'state':'failed','reason':'operational_or_accounting','usage_unknown':True})
    status='HOLD';scores=None
    try:
        scores=strict_json(subprocess.check_output([str(scorer)],input=json.dumps(replies).encode(),timeout=30))
        write(out/'scores.json',scores)
        complete=attempted==MAX_SLOTS and len(replies)==MAX_SLOTS and all(r['old_relevant'] is not None and r['new_eligible'] is not None and r['sufficiency'] is not None for r in scores['rows'])
        if complete and reason is None: status='COMPLETE_DIAGNOSTIC' if all(r['new_eligible']==r['expected_eligible'] and r['sufficiency']==r['expected'] for r in scores['rows']) else 'HOLD_QUALITY'
    except Exception: reason='scoring_failure'
    result={'status':status,'reason':reason,'metadata_attempts':metadata,'generation_attempts':attempted,'unattempted':MAX_SLOTS-attempted,'known_total_tokens':total,'known_output_tokens':output,'usage_may_be_incomplete':pending is not None,'slots':terminal,'scores':scores,'release_accepted':False}
    write(out/'summary.json',result);print(json.dumps(result));return int(status!='COMPLETE_DIAGNOSTIC')

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--wire',type=Path,required=True);p.add_argument('--out',type=Path,required=True);p.add_argument('--scorer',type=Path,required=True);a=p.parse_args()
    try: raise SystemExit(run(a.out,a.wire,a.scorer))
    except Exception: print('HOLD: exact CI admission failed; no retry');raise SystemExit(1)
