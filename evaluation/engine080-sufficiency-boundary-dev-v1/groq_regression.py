"""Frozen 48-case regression; reuse the successful strict Groq transport."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import time
import live
import groq_strict_compare as g
from live import need, strict_json, write, sha
from evaluation_provider_evidence import preserve_success, preserve_model_problem

RUN=48594625909
HEAD='3a33b9df2bff94fa0318455fb4c5a98876a825b9'
MANIFEST='a4d2bdf97728c90206bf31757bafdf33f17a55a2cb97648cbfcab676dad220b2'
MAX_TOKENS=110000
PINS_SHA='d77de74c9d6fb3420615ac3e63d37613b051e674f7335bcef75825949d1c0da8'

def prepare(wire):
    rows=live.revised_pinned(wire,audited=True);live.archived_scores(causal=True)
    archive=live.HERE/f'live-observation-{RUN}';raw=(archive/'manifest.json').read_bytes();need(sha(raw)==MANIFEST,'prior_manifest');m=strict_json(raw);need(m['run_id']==RUN and m['head']==HEAD and {p.name for p in archive.iterdir()}==set(m['files'])|{'manifest.json'},'prior_identity')
    for n,h in m['files'].items():need(sha((archive/n).read_bytes())==h,'prior_drift')
    previous=strict_json((archive/'summary.json').read_bytes());need(previous['generation_attempts']==10 and previous['known_total_tokens']==10353 and all(x['label_correct'] is True for x in previous['scores']['rows']),'prior_success')
    raw=(live.HERE/'audited-groq120b-pins-v1.json').read_bytes();need(sha(raw)==PINS_SHA,'pins');p=strict_json(raw);need(p['model']==g.MODEL and p['source_pins_sha256']==live.AUDITED_PINS_SHA and len(p['slots'])==len(rows)==48,'plan')
    result=[]
    for (slot,b),pin in zip(rows,p['slots']):
        body=g.body_for(b);need(pin=={'slot':slot['slot'],'source_wire_sha256':sha(b),'wire_sha256':sha(body),'wire_bytes':len(body)},'wire_pin');result.append((pin,body))
    return result

def run(wire,out):
    rows=prepare(wire);head=live.git('rev-parse','HEAD');need(not live.git('status','--porcelain','--untracked-files=no'),'dirty');need(not live.git('diff',live.RUNTIME,head,'--','crates/reasoning-harness-core/src','crates/reasoning-harness-providers/src','crates/reasoning-harness-cli/src','Cargo.toml','Cargo.lock'),'runtime_drift')
    history=strict_json(subprocess.check_output(['gh','api',f'repos/{live.REPO}/actions/workflows/google-quota-single-probe.yml/runs?branch=feat%2Fengine-080-semantic-maturity&event=workflow_dispatch&per_page=100'],timeout=30));runid=live.admit(os.environ,head,history,causal=True,flash38=True,generate_probe=True,flash36=True,groq=True,groq_strict=True,groq_regression=True)
    key=os.environ.pop('GROQ_API_KEY','');need(bool(key),'credential');out.mkdir(parents=True,exist_ok=False);write(out/'execution.json',{'run_id':runid,'head':head,'model':g.MODEL,'pins_sha256':PINS_SHA,'completion_cap':g.CAP,'strict_schema':True,'max_generation_attempts':48,'max_observed_tokens':MAX_TOKENS,'no_retry_or_fallback':True,'credential_source':'existing_GROQ_API_KEY_secret','free_plan_current_billing_verified':False,'daily_token_headroom_verified':False,'comparison_only':True})
    results=[];replies={};total=0;reason=None;last=0
    for pin,body in rows:
        conservative=len(body)+g.CAP
        if total+conservative>MAX_TOKENS:reason='prospective_session_token_guard';break
        if results:
            time.sleep(max(0,15-(time.monotonic()-last)))
            h=results[-1]['rate_headers']
            if int(h[g.RATE_KEYS[3]])<conservative or int(h[g.RATE_KEYS[2]])<1:reason='observed_remaining_limit_guard';break
        last=time.monotonic();slot=pin['slot'];write(out/(slot+'.dispatch.json'),pin)
        try:
            status,raw,h,ms=g.exchange(key,body,out/(slot+'.http.jsonl'))
            if status==200:preserve_success(out/(slot+'.raw.json'),raw)
            r=g.classify(status,raw);r.update(rate_headers=h,latency_ms=ms)
            if status==200 and r.get('decision') is None:preserve_model_problem(out/(slot+'.http.jsonl'),raw,'invalid_model_output')
        except Exception as exc:r={'decision':None,'usage_unknown':True,'reason':type(exc).__name__}
        r['slot']=slot;results.append(r);write(out/(slot+'.result.json'),r);total+=r.get('total_tokens',0)
        if r.get('http_status')!=200 or not g.free_limits(r.get('rate_headers',{})):reason='http_or_free_limit_guard';break
        if r['decision'] is not None:replies[slot]=json.dumps({'decision':r['decision']})
        if len(results)==1 and r['decision'] is None:reason='first_probe_not_parseable';break
        if total>MAX_TOKENS:reason='observed_session_token_guard';break
    scores=live.score_revised(replies,[],audited=True);complete=len(replies)==48;correct=sum(x['label_correct'] is True for x in scores['rows']);summary={'status':'COMPLETE_DIAGNOSTIC' if complete and correct==48 else 'HOLD_QUALITY' if complete else 'HOLD_INCOMPLETE','reason':reason,'generation_attempts':len(results),'unattempted':48-len(results),'known_total_tokens':total,'slots':results,'scores':scores,'release_accepted':False};write(out/'summary.json',summary);print(json.dumps(summary));return int(not complete or correct!=48)

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--wire',type=Path,required=True);p.add_argument('--out',type=Path,required=True);a=p.parse_args()
    try:raise SystemExit(run(a.wire,a.out))
    except Exception:print('HOLD: admission failed');raise SystemExit(1)
