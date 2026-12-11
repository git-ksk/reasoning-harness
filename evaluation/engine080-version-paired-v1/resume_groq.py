"""Continue the exact Groq version comparison without resending observed slots."""
import argparse
import http.client
import json
import os
from pathlib import Path
import re
import signal
import ssl
import subprocess
import time
from uuid import uuid4
import run
from run import need, strict_json, write, sha

PRIOR_RUN=48669245155
PRIOR_HEAD='cbe703cf69df899ac951c438bd3e1e8997e01903'
MANIFEST='268b715e1d317eb3676e7032c7425799da3bfaa9f3eb7745e14dc9791b38efb4'
ARCHIVE=run.HERE/'live-observation-48669245155-groq'
TARGET='engine080-version-paired-groq-resume'
RESET='x-ratelimit-reset-tokens'
TPM=8000


def prior_observation():
    raw=(ARCHIVE/'manifest.json').read_bytes();need(sha(raw)==MANIFEST,'prior_manifest');m=strict_json(raw)
    need(m['run_id']==PRIOR_RUN and m['head']==PRIOR_HEAD and {str(x.relative_to(ARCHIVE)) for x in ARCHIVE.rglob('*') if x.is_file()}==set(m['files'])|{'manifest.json'},'prior_identity')
    for n,h in m['files'].items():need(sha((ARCHIVE/n).read_bytes())==h,'prior_drift')
    e=strict_json((ARCHIVE/'execution.json').read_bytes());s=strict_json((ARCHIVE/'summary.json').read_bytes());need(e['run_id']==PRIOR_RUN and e['head']==PRIOR_HEAD and e['provider']=='groq' and e['baseline']==run.BASELINE and e['candidate_runtime']==run.CANDIDATE and e['cases_sha256']==run.CASES_SHA and e['no_retry_or_fallback'] and s['operational_hold']=='observed_rate_guard','prior_execution')
    replies={};ids=set();tokens=0
    for f in sorted(ARCHIVE.rglob('raw.json')):
        path=f.parent;d=strict_json((path/'dispatch.json').read_bytes());b=(path/'wire.json').read_bytes();r=d['record'];need(sha(b)==d['body_sha256'] and run.wire('groq',r['request'])==b and run.score.valid_request(r,r['stage']),'prior_dispatch')
        events=[strict_json(x) for x in (path/'http.jsonl').read_bytes().splitlines()];need([x['event'] for x in events]==['attempt_start','http_headers','http_response'] and len({x['call_id'] for x in events})==1 and events[0]['call_id'] not in ids and all(x['attempt']==1 and x['model']==run.groq.MODEL for x in events) and events[1]['status_code']==events[2]['status_code']==200 and run.groq.free_limits(events[1]['rate_headers']),'prior_http');ids.add(events[0]['call_id'])
        n=run.normalize('groq',strict_json(f.read_bytes()));need(n==strict_json((path/'normalized.json').read_bytes()) and n['finish_reason']=='completed','prior_reply');tokens+=n['usage']['total_tokens'];replies[str(path.relative_to(ARCHIVE))]=(d,n)
    failed=ARCHIVE/'baseline/L3-080-P04/1-qualification';need({x.name for x in failed.iterdir()}=={'failure.json'} and strict_json((failed/'failure.json').read_bytes())['reason']=='observed_rate_guard','prior_undispatched')
    need(len(ids)==15==s['physical_generation_attempts'] and tokens==21983==s['known_provider_tokens'],'prior_usage')
    return replies,s


def reset_seconds(value):
    # Provider reports a duration, not an absolute timestamp. Unknown formats
    # fall back to a whole minute plus safety margin, never an immediate call.
    if not isinstance(value,str):return None
    m=re.fullmatch(r'(?:([0-9]+)m)?([0-9]+(?:\.[0-9]+)?)s',value)
    if m:seconds=int(m[1] or 0)*60+float(m[2])
    elif re.fullmatch(r'[0-9]+(?:\.[0-9]+)?ms',value):seconds=float(value[:-2])/1000
    else:return None
    return seconds if 0<=seconds<=60 else None


def pacing(rate,reserve):
    need(0<reserve<=TPM,'single_request_bound')
    if rate is None:return 15,'initial_pace'
    need(run.groq.free_limits(rate) and int(rate[run.groq.RATE_KEYS[2]])>=1,'daily_request_or_limit_guard')
    if int(rate[run.groq.RATE_KEYS[3]])>=reserve:return 15,'available'
    reset=reset_seconds(rate.get(RESET))
    # Full reset plus margin. Missing/invalid reset means conservatively let
    # the entire minute roll over. There is no retry on actual HTTP failure.
    return max(15,reset+2) if reset is not None else 65,'token_window_recovery'


def exchange(key,body,journal):
    conn=http.client.HTTPSConnection('api.groq.com',443,timeout=60,context=ssl.create_default_context());start=time.monotonic();cid=uuid4().hex
    def event(kind,**kw):write(journal,dict(event=kind,call_id=cid,model=run.groq.MODEL,attempt=1,elapsed_ms=int((time.monotonic()-start)*1000),**kw),append=True)
    def alarm(*_):raise TimeoutError('deadline')
    old=signal.signal(signal.SIGALRM,alarm);signal.alarm(65)
    try:
        event('attempt_start');conn.request('POST','/openai/v1/chat/completions',body=body,headers={'Authorization':'Bearer '+key,'Content-Type':'application/json','Accept':'application/json'});r=conn.getresponse();h={k:r.getheader(k) for k in (*run.groq.RATE_KEYS,RESET)};event('http_headers',status_code=r.status,rate_headers=h);raw=r.read(1048577);event('http_response',status_code=r.status,body_bytes=len(raw));need(len(raw)<=1048576,'size');return r.status,raw,h,int((time.monotonic()-start)*1000)
    finally:signal.alarm(0);signal.signal(signal.SIGALRM,old);conn.close()


class ResumeDriver:
    def __init__(self,key,out,replies,prior,*,check=False,tokenizer=None):
        self.key=key;self.out=out;self.replies=dict(replies);self.prior=prior;self.check=check;self.tokenizer=tokenizer;self.calls=0;self.tokens=0;self.replayed=0;self.replayed_tokens=0;self.latency=0;self.last=0;self.last_response=0;self.rate=None;self.stop=None
    def reserve(self,b):
        bound=len(b)+1024
        if bound<=TPM:return bound,'wire_bytes_plus_completion'
        # Only oversized byte bounds use the GPT-OSS base tokenizer. Double
        # the token count of the entire JSON request and reserve 512 extra
        # tokens for provider framing, in addition to the output ceiling.
        # This is a conservative estimate, not exact server tokenization.
        need(self.tokenizer is not None,'oversized_wire_without_tokenizer')
        return 2*len(self.tokenizer.encode_ordinary(b.decode('utf-8')))+512+1024,'conservative_o200k_estimate'
    def call(self,record,path):
        name=str(path.relative_to(self.out));b=run.wire('groq',record['request']);need(len(b)<=16000,'wire_size')
        if name in self.replies:
            d,n=self.replies.pop(name);need(record==d['record'] and sha(b)==d['body_sha256'],'replay_pin');self.replayed+=1;self.replayed_tokens+=n['usage']['total_tokens'];write(path/'replay.json',{'source_run':PRIOR_RUN,'source_slot':name,'body_sha256':sha(b),'physical_attempts':0});write(path/'normalized.json',n);return n
        need(not self.replies,'replay_prefix_not_consumed');need(not self.check,'check_only_undispatched');reserve,method=self.reserve(b);need(self.prior['physical_generation_attempts']+self.calls<run.MAX_CALLS and self.prior['known_provider_tokens']+self.tokens+reserve<=run.MAX_TOKENS,'combined_budget');delay,why=pacing(self.rate,reserve)
        now=time.monotonic();sleep=max(0,delay-(now-(self.last_response if why=='token_window_recovery' else self.last))) if self.last else 0
        write(path/'pace.json',{'previous_rate_headers':self.rate,'reserve':reserve,'reserve_method':method,'reason':why,'wait_seconds':sleep});time.sleep(sleep);self.last=time.monotonic();self.calls+=1
        write(path/'dispatch.json',{'record':record,'body_sha256':sha(b)});(path/'wire.json').write_bytes(b)
        try:
            status,raw,h,ms=exchange(self.key,b,path/'http.jsonl');self.rate=h;self.latency+=ms;self.last_response=time.monotonic();need(status==200 and run.groq.free_limits(h),'http_or_rate_guard');(path/'raw.json').write_bytes(raw);r=run.normalize('groq',strict_json(raw));self.tokens+=r['usage']['total_tokens'];need(self.prior['known_provider_tokens']+self.tokens<=run.MAX_TOKENS,'observed_budget');write(path/'normalized.json',r);need(r['usage']['total_tokens']<=reserve,'reserve_underestimated');return r
        finally:self.last_response=time.monotonic()


def aggregate(a):return {'planned':14,'observed':len(a),'complete':sum(r['complete'] for r in a),'passed_structure':sum(r['passed_structure'] for r in a),'unsupported_exposure':sum(r['unsupported_exposure'] for r in a),'translation_review_required':sum(r['translation_review_required'] for r in a),'citation_integrity':sum(r['citation_integrity'] for r in a),'logical_calls':sum(r['calls'] for r in a),'known_tokens':sum(r['tokens'] for r in a),'rows':a}


def main(args):
    replies,prior=prior_observation();folder=run.HERE.parent/'engine080-source-scope-dev-v1';raw=(folder/'cases.json').read_bytes();need(sha(raw)==run.CASES_SHA,'cases_drift');rows=strict_json(raw);frozen=strict_json((folder/'baseline.json').read_bytes());need(frozen['runtime']==run.BASELINE and frozen['cases_sha256']==run.CASES_SHA,'baseline_pin');initial={r['id']:r['request_hashes'][:2] for r in frozen['rows']}
    args.out.mkdir(parents=True,exist_ok=False);head=run.live.git('rev-parse','HEAD');runid=None;key=None;tokenizer=None
    if args.live:
        need(not run.live.git('diff',run.CANDIDATE,head,'--','crates','Cargo.toml','Cargo.lock'),'candidate_runtime_drift');history=strict_json(subprocess.check_output(['gh','api',f'repos/{run.live.REPO}/actions/workflows/google-quota-single-probe.yml/runs?branch=feat%2Fengine-080-semantic-maturity&event=workflow_dispatch&per_page=100'],timeout=30));runid=run.live.admit(os.environ,head,history,causal=True,flash38=True,generate_probe=True,flash36=True,groq=True,groq_strict=True,groq_regression=True,version_paired=True,version_paired_resume=True)
        key=os.environ.pop('GROQ_API_KEY','');need(bool(key),'groq_credential')
        try:
            import tiktoken
            tokenizer=tiktoken.get_encoding('o200k_base')
            # Calibrate only against already archived measured usage; no probe.
            for d,n in replies.values():
                b=run.wire('groq',d['record']['request']);need(2*len(tokenizer.encode_ordinary(b.decode('utf-8')))+512+1024>=n['usage']['total_tokens'],'tokenizer_calibration')
        except (ImportError,OSError):tokenizer=None
    driver=ResumeDriver(key,args.out,replies,prior,check=not args.live,tokenizer=tokenizer)
    write(args.out/'execution.json',{'run_id':runid,'head':head,'prior_run':PRIOR_RUN,'prior_manifest':MANIFEST,'model':run.groq.MODEL,'baseline':run.BASELINE,'candidate_runtime':run.CANDIDATE,'cases_sha256':run.CASES_SHA,'binary_sha256':{k:sha(getattr(args,k).read_bytes()) for k in ('baseline','candidate')},'combined_generation_cap':run.MAX_CALLS,'combined_observed_token_cap':run.MAX_TOKENS,'no_retry_or_fallback':True,'tokenizer_available':tokenizer is not None,'release_accepted':False})
    reports={'baseline':[],'candidate':[]};prior_rows={arm:{r['id']:r for r in a['rows']} for arm,a in prior['arms'].items()}
    for j,row in enumerate(rows):
        for arm in (('baseline','candidate') if j%2==0 else ('candidate','baseline')):
            r=run.observe(getattr(args,arm),run.groq.MODEL,row,initial[row['case']['id']],args.out/arm/row['case']['id'],driver);measured=run.measure(row,r);old=prior_rows[arm].get(measured['id'])
            if old is not None and old['failure'] is None:need(measured==old,'prior_score_drift')
            reports[arm].append(measured)
            if driver.stop:break
        if driver.stop:break
    need(not driver.replies and driver.replayed==15 and driver.replayed_tokens==21983,'prefix_replay_incomplete')
    real={'status':'not_run_operational_hold'}
    if args.live and not driver.stop:
        try:row,hashes,source=run.real_case()
        except Exception as exc:real={'status':'source_unavailable_or_changed','reason':type(exc).__name__}
        else:
            real={'status':'observed','source':source,'arms':{}}
            for arm in ('baseline','candidate'):
                r=run.observe(getattr(args,arm),run.groq.MODEL,row,hashes,args.out/arm/row['case']['id'],driver);real['arms'][arm]=run.measure(row,r)
                if driver.stop:break
    summary={'provider':'groq','arms':{k:aggregate(a) for k,a in reports.items()},'reused_physical_responses':driver.replayed,'new_physical_generation_attempts':driver.calls,'physical_generation_attempts':prior['physical_generation_attempts']+driver.calls,'known_provider_tokens':prior['known_provider_tokens']+driver.tokens,'new_known_provider_tokens':driver.tokens,'provider_latency_ms':prior['provider_latency_ms']+driver.latency,'operational_hold':driver.stop,'real_source':real,'semantic_review_pending':True,'release_accepted':False};write(args.out/'summary.json',summary);print(json.dumps(summary));return int(bool(driver.stop and args.live))

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--baseline',type=Path,required=True);p.add_argument('--candidate',type=Path,required=True);p.add_argument('--out',type=Path,required=True);p.add_argument('--live',action='store_true');raise SystemExit(main(p.parse_args()))
