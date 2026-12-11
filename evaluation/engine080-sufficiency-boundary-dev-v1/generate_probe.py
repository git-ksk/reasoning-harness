"""Two explicit independent GenerateContent probes, not a runtime fallback."""
import argparse
import http.client
import json
import os
import signal
import ssl
import subprocess
import time
from pathlib import Path
from uuid import uuid4
import live
from live import need, strict_json, write, sha
from evaluation_provider_evidence import preserve_http, preserve_success, preserve_model_problem

MODELS=(live.FLASH38_MODEL,live.HYDROGEN_MODEL)

def build_body(wire):
    w=strict_json(wire); c=w['generation_config']; f=w['response_format']
    need(w['model']==live.MODEL and w['store'] is False and f['mime_type']=='application/json','source_request')
    need(set(c)=={'max_output_tokens','seed','temperature'} and c['max_output_tokens']==192,'source_config')
    return json.dumps({'systemInstruction':{'parts':[{'text':w['system_instruction']}]},'contents':[{'role':'user','parts':[{'text':w['input']}]}],'generationConfig':{'temperature':c['temperature'],'seed':c['seed'],'maxOutputTokens':c['max_output_tokens'],'responseMimeType':f['mime_type'],'responseJsonSchema':f['schema']}},ensure_ascii=False,separators=(',',':')).encode()

def prepare(wire):
    rows=live.revised_pinned(wire,causal=True);live.archived_scores(causal=True);live.flash38_rows(rows)
    a=live.HERE/f'live-observation-{live.FLASH38_RUN}';raw=(a/'manifest.json').read_bytes();need(sha(raw)==live.FLASH38_MANIFEST,'flash38_manifest');m=strict_json(raw)
    need(m['run_id']==live.FLASH38_RUN and m['head']==live.FLASH38_HEAD and {p.name for p in a.iterdir()}==set(m['files'])|{'manifest.json'},'flash38_archive')
    for n,d in m['files'].items():need(sha((a/n).read_bytes())==d,'archive_drift')
    slot,b=rows[0];need(slot['case_id']=='C01','slot');body=build_body(b);need(sha(body)==BODY_SHA,'body_pin');return body

def exchange(key,model,body,journal):
    need(model in MODELS and sha(body)==BODY_SHA,'request_pin');path='/v1beta/models/'+model+':generateContent';conn=http.client.HTTPSConnection('generativelanguage.googleapis.com',443,timeout=60,context=ssl.create_default_context());start=time.monotonic();call=uuid4().hex
    def event(kind,**fields):write(journal,dict(event=kind,model=model,call_id=call,attempt=1,elapsed_ms=int((time.monotonic()-start)*1000),**fields),append=True)
    def timeout(*_):raise TimeoutError('deadline')
    old=signal.signal(signal.SIGALRM,timeout);signal.alarm(65)
    try:
        event('attempt_start');conn.request('POST',path,body=body,headers={'x-goog-api-key':key,'Content-Type':'application/json','Accept':'application/json'});r=conn.getresponse();event('http_headers',status_code=r.status);raw=r.read(1048577);event('http_response',status_code=r.status,body_bytes=len(raw));preserve_http(journal,r.status,raw);need(len(raw)<=1048576,'response_size');return r.status,raw
    finally:signal.alarm(0);signal.signal(signal.SIGALRM,old);conn.close()

def classify(status,raw):
    d=strict_json(raw)
    if status!=200:
        err=d.get('error',{});code=err.get('code');st=err.get('status');allowed={'UNAVAILABLE','RESOURCE_EXHAUSTED','INVALID_ARGUMENT','PERMISSION_DENIED','UNAUTHENTICATED','NOT_FOUND','INTERNAL','DEADLINE_EXCEEDED'}
        # Do not publish arbitrary error text or provider diagnostic details.
        return {'http_status':status,'error_code':code if type(code) is int else None,'error_status':st if st in allowed else None,'usage_unknown':True,'decision':None}
    c=d['candidates'];need(isinstance(c,list) and len(c)==1,'candidates');u=d.get('usageMetadata',{});total=u.get('totalTokenCount');inp=u.get('promptTokenCount');out=u.get('candidatesTokenCount',0);thought=u.get('thoughtsTokenCount',0)
    need(all(type(x) is int and x>=0 for x in (total,inp,out,thought)) and total>=inp+out+thought,'accounting')
    text=''.join(x['text'] for x in c[0].get('content',{}).get('parts',[]) if x.get('thought') is not True and isinstance(x.get('text'),str));decision=None
    if c[0].get('finishReason')=='STOP':
        try:
            v=strict_json(text);need(set(v)=={'decision'} and v['decision'] in ('sufficient','insufficient','mixed'),'label');decision=v['decision']
        except (ValueError,TypeError,KeyError):pass
    return {'http_status':200,'finish_reason':c[0].get('finishReason'),'decision':decision,'correct':decision=='sufficient' if decision is not None else None,'total_tokens':total,'input_tokens':inp,'output_tokens':out,'thinking_tokens':thought,'model_version':d.get('modelVersion'),'usage_unknown':False}

def run(wire,out):
    body=prepare(wire);head=live.git('rev-parse','HEAD');need(not live.git('status','--porcelain','--untracked-files=no'),'dirty');need(not live.git('diff',live.RUNTIME,head,'--','crates/reasoning-harness-core/src','crates/reasoning-harness-providers/src','crates/reasoning-harness-cli/src','Cargo.toml','Cargo.lock'),'runtime_drift')
    history=strict_json(subprocess.check_output(['gh','api',f'repos/{live.REPO}/actions/workflows/google-quota-single-probe.yml/runs?branch=feat%2Fengine-080-semantic-maturity&event=workflow_dispatch&per_page=100'],timeout=30));runid=live.admit(os.environ,head,history,causal=True,flash38=True,generate_probe=True)
    key=os.environ.pop('GEMINI_API_KEY','');fingerprint=os.environ.pop('ENGINE620_GEMINI_KEY_SHA256','');need(live.key_matches(key,fingerprint),'credential');out.mkdir(parents=True,exist_ok=False)
    write(out/'execution.json',{'run_id':runid,'head':head,'models':MODELS,'endpoint':'generateContent','case':'C01','body_sha256':BODY_SHA,'max_generation_attempts':2,'no_retry_or_fallback':True,'credential_binding':True,'comparison_only':True})
    results=[]
    for model in MODELS:
        if results:time.sleep(15)
        try:
            status,raw=exchange(key,model,body,out/(model+'.http.jsonl'))
            if status==200:preserve_success(out/(model+'.raw.json'),raw)
            r=classify(status,raw)
            if status==200 and r.get('decision') is None:preserve_model_problem(out/(model+'.http.jsonl'),raw,'invalid_model_output')
        except Exception as exc:r={'reason':type(exc).__name__,'usage_unknown':True,'decision':None}
        results.append(dict(model=model,**r));write(out/(model+'.result.json'),results[-1])
        # These are independently authorized probes; a failure on one does not
        # establish the other model's endpoint behavior. Stop both on auth/quota errors.
        if r.get('http_status') in (401,403,429) or r.get('http_status') is None:break
    summary={'results':results,'generation_attempts':len(results),'unattempted':2-len(results),'release_accepted':False,'quality_comparison':False};write(out/'summary.json',summary);print(json.dumps(summary));return int(not all(x.get('http_status')==200 and x.get('decision') is not None for x in results) or len(results)!=2)

BODY_SHA='26a5f5cd7837e2ae65195df5af88ec0cf8b5062371aa5dd2d52557e10087b1e5'
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--wire',type=Path,required=True);p.add_argument('--out',type=Path,required=True);a=p.parse_args()
    try:raise SystemExit(run(a.wire,a.out))
    except Exception:print('HOLD: probe admission failed');raise SystemExit(1)
