"""Bounded cross-provider diagnostic on the original ten frozen requests."""
import argparse
import http.client
import json
import os
from pathlib import Path
import signal
import ssl
import subprocess
import time
from uuid import uuid4
import live
from live import need, strict_json, write, sha

MODEL='openai/gpt-oss-120b'
TARGET=live.CAUSAL+'-groq120b-strict'
CAP=1024
FIRST_MANIFEST='8954ef288a7d3b693e28274174a3f5b7c820c78f754326c38c754f5e4fbfb634'
FLASH36_RUN=48582348673
FLASH36_HEAD='438bee0f7c3028925d986c2eef7ed473e68c5b1b'
RATE_KEYS=('x-ratelimit-limit-requests','x-ratelimit-limit-tokens','x-ratelimit-remaining-requests','x-ratelimit-remaining-tokens')

def body_for(raw):
    w=strict_json(raw);c=w['generation_config'];f=w['response_format'];need(w['model']==live.MODEL and c=={'max_output_tokens':192,'seed':74001,'temperature':1.0} and w['store'] is False and f['mime_type']=='application/json','source')
    original=f['schema'];label=original['$defs']['EvidenceSufficiencyLabel'];need(original['required']==['decision'] and original['additionalProperties'] is False and original['properties']=={'decision':{'$ref':'#/$defs/EvidenceSufficiencyLabel'}} and label['enum']==['sufficient','insufficient','mixed'],'schema_contract')
    schema={'type':'object','properties':{'decision':{'type':'string','enum':label['enum'],'description':label['description']}},'required':['decision'],'additionalProperties':False}
    return json.dumps({'model':MODEL,'messages':[{'role':'system','content':w['system_instruction']},{'role':'user','content':w['input']}],'response_format':{'type':'json_schema','json_schema':{'name':'EvidenceSufficiencyModelOutput','strict':True,'schema':schema}},'max_completion_tokens':CAP,'temperature':1.0,'seed':74001,'stream':False,'include_reasoning':False,'reasoning_effort':'medium'},ensure_ascii=False,separators=(',',':')).encode()

def prepare(wire):
    rows=live.revised_pinned(wire,causal=True);live.archived_scores(causal=True);live.flash36_rows(rows)
    arc=live.HERE/'live-observation-48590498414';raw=(arc/'manifest.json').read_bytes();need(sha(raw)==FIRST_MANIFEST,'first_manifest');m=strict_json(raw);need(m['run_id']==48590498414 and m['head']=='93c5cf75b14af4b832b53e26bbdf8e8c279091f4' and {x.name for x in arc.iterdir()}==set(m['files'])|{'manifest.json'},'first_identity')
    for n,h in m['files'].items():need(sha((arc/n).read_bytes())==h,'first_drift')
    pins=(live.HERE/'causal-groq120b-strict-pins-v1.json').read_bytes();need(sha(pins)==PINS_SHA,'pins');p=strict_json(pins);need(p['model']==MODEL and p['source_pins_sha256']==live.CAUSAL_PINS_SHA and len(p['slots'])==len(rows)==10,'plan')
    result=[]
    for (slot,raw),pin in zip(rows,p['slots']):
        b=body_for(raw);need(pin=={'slot':slot['slot'],'source_wire_sha256':sha(raw),'wire_sha256':sha(b),'wire_bytes':len(b)},'wire_pin');result.append((pin,b))
    return result

def exchange(key,body,journal):
    conn=http.client.HTTPSConnection('api.groq.com',443,timeout=60,context=ssl.create_default_context());start=time.monotonic();cid=uuid4().hex
    def event(kind,**kw):write(journal,dict(event=kind,call_id=cid,model=MODEL,attempt=1,elapsed_ms=int((time.monotonic()-start)*1000),**kw),append=True)
    def alarm(*_):raise TimeoutError('deadline')
    old=signal.signal(signal.SIGALRM,alarm);signal.alarm(65)
    try:
        event('attempt_start');conn.request('POST','/openai/v1/chat/completions',body=body,headers={'Authorization':'Bearer '+key,'Content-Type':'application/json','Accept':'application/json'});r=conn.getresponse();h={k:r.getheader(k) for k in RATE_KEYS};event('http_headers',status_code=r.status,rate_headers=h);raw=r.read(1048577);event('http_response',status_code=r.status,body_bytes=len(raw));need(len(raw)<=1048576,'size');return r.status,raw,h,int((time.monotonic()-start)*1000)
    finally:signal.alarm(0);signal.signal(signal.SIGALRM,old);conn.close()

def free_limits(h):
    return h.get(RATE_KEYS[0])=='1000' and h.get(RATE_KEYS[1])=='8000' and all(isinstance(h.get(k),str) and h[k].isascii() and h[k].isdigit() for k in RATE_KEYS[2:])

def classify(status,raw):
    if status!=200:
        result={'http_status':status,'decision':None,'usage_unknown':True}
        try:
            e=strict_json(raw).get('error',{});message=str(e.get('message','')).lower();code=e.get('code');result['error_category']='json_validation' if code=='json_validate_failed' or 'json validation' in message else 'schema' if 'schema' in message else 'parameter' if 'parameter' in message else 'token_limit' if 'token' in message else 'other'
        except (ValueError,TypeError,AttributeError):pass
        return result
    d=strict_json(raw);need(d['model']==MODEL,'model');u=d['usage'];i,o,t=(u.get(k) for k in ('prompt_tokens','completion_tokens','total_tokens'));need(all(type(x) is int and x>=0 for x in (i,o,t)) and i+o==t and o<=CAP,'accounting');c=d['choices'];need(len(c)==1,'choice');decision=None
    if c[0]['finish_reason']=='stop':
        try:
            v=strict_json(c[0]['message']['content']);need(set(v)=={'decision'} and v['decision'] in ('sufficient','insufficient','mixed'),'label');decision=v['decision']
        except (ValueError,TypeError,KeyError):pass
    return {'http_status':200,'decision':decision,'finish_reason':c[0]['finish_reason'],'input_tokens':i,'output_tokens':o,'total_tokens':t,'usage_unknown':False}

def run(wire,out):
    rows=prepare(wire);head=live.git('rev-parse','HEAD');need(not live.git('status','--porcelain','--untracked-files=no'),'dirty');need(not live.git('diff',live.RUNTIME,head,'--','crates/reasoning-harness-core/src','crates/reasoning-harness-providers/src','crates/reasoning-harness-cli/src','Cargo.toml','Cargo.lock'),'runtime_drift')
    history=strict_json(subprocess.check_output(['gh','api',f'repos/{live.REPO}/actions/workflows/google-quota-single-probe.yml/runs?branch=feat%2Fengine-080-semantic-maturity&event=workflow_dispatch&per_page=100'],timeout=30));runid=live.admit(os.environ,head,history,causal=True,flash38=True,generate_probe=True,flash36=True,groq=True,groq_strict=True)
    key=os.environ.pop('GROQ_API_KEY','');need(bool(key),'credential');out.mkdir(parents=True,exist_ok=False);write(out/'execution.json',{'run_id':runid,'head':head,'model':MODEL,'pins_sha256':PINS_SHA,'completion_cap':CAP,'strict_schema':True,'max_generation_attempts':10,'no_retry_or_fallback':True,'credential_source':'existing_GROQ_API_KEY_secret','free_plan_current_billing_verified':False,'daily_token_headroom_verified':False,'comparison_only':True})
    results=[];replies={};total=0;reason=None;last=0
    for pin,body in rows:
        if results:
            time.sleep(max(0,15-(time.monotonic()-last)))
            h=results[-1]['rate_headers'];need_budget=int(h[RATE_KEYS[3]])>=len(body)+CAP and int(h[RATE_KEYS[2]])>=1
            if not need_budget:reason='observed_remaining_limit_guard';break
        last=time.monotonic();slot=pin['slot'];write(out/(slot+'.dispatch.json'),pin)
        try:
            status,raw,h,ms=exchange(key,body,out/(slot+'.http.jsonl'));r=classify(status,raw);r.update(rate_headers=h,latency_ms=ms)
            if status==200:(out/(slot+'.raw.json')).write_bytes(raw)
        except Exception as exc:r={'decision':None,'usage_unknown':True,'reason':type(exc).__name__}
        r['slot']=slot;results.append(r);write(out/(slot+'.result.json'),r)
        total+=r.get('total_tokens',0)
        if r.get('http_status')!=200 or not free_limits(r.get('rate_headers',{})):reason='http_or_free_limit_guard';break
        if r['decision'] is not None:replies[slot]=json.dumps({'decision':r['decision']})
        if len(results)==1 and r['decision'] is None:reason='first_probe_not_parseable';break
        if total>=20000:reason='session_token_guard';break
    scores=live.score_revised(replies,[],causal=True);complete=len(replies)==10;correct=sum(x['label_correct'] is True for x in scores['rows']);summary={'status':'COMPLETE_DIAGNOSTIC' if complete and correct==10 else 'HOLD_QUALITY' if complete else 'HOLD_INCOMPLETE','reason':reason,'generation_attempts':len(results),'unattempted':10-len(results),'known_total_tokens':total,'slots':results,'scores':scores,'release_accepted':False};write(out/'summary.json',summary);print(json.dumps(summary));return int(not complete or correct!=10)

PINS_SHA='92fbac3f62e81e5a2ec88c3a57fca5337853d30e22f9e22d4c4400270201fa43'
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--wire',type=Path,required=True);p.add_argument('--out',type=Path,required=True);a=p.parse_args()
    try:raise SystemExit(run(a.wire,a.out))
    except Exception:print('HOLD: admission failed');raise SystemExit(1)
