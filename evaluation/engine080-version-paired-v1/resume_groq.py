"""Continue the exact Groq version comparison without resending observed slots."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import time
import run
from run import need, strict_json, write, sha
from evaluation_provider_evidence import groq_exchange, preserve_success, GROQ_RESET

PRIOR_RUN=48669245155
PRIOR_HEAD='cbe703cf69df899ac951c438bd3e1e8997e01903'
MANIFEST='268b715e1d317eb3676e7032c7425799da3bfaa9f3eb7745e14dc9791b38efb4'
ARCHIVE=run.HERE/'live-observation-48669245155-groq'
TARGET='engine080-version-paired-groq-resume'
RESET=GROQ_RESET
TPM=8000
RECOVERY_RUN=48678319445
RECOVERY_HEAD='28859f9da56e4e2b0fe81548bd41c76728ac452a'
RECOVERY_MANIFEST='38edb54e897d67d7574baf2ccf7873e5e6df96e3832eef71917728da49d532e6'
RECOVERY_ARCHIVE=run.HERE/'live-observation-48678319445-groq'
RECOVERY_SLOT='candidate/L3-080-P06/1-qualification'
RECOVERY_WIRE='425eaa36969e990820bb8a983acf74eb118bab7fcc1fe633c7028ea88f9cda73'
RECOVERY_RESERVE=6618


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


def recovery_observation():
    """Validate both original archives, including the one failed dispatch."""
    replies,first=prior_observation();sources=dict.fromkeys(replies,PRIOR_RUN)
    arc=RECOVERY_ARCHIVE;raw=(arc/'manifest.json').read_bytes();need(sha(raw)==RECOVERY_MANIFEST,'recovery_manifest');m=strict_json(raw)
    need(m['run_id']==RECOVERY_RUN and m['head']==RECOVERY_HEAD and {str(x.relative_to(arc)) for x in arc.rglob('*') if x.is_file()}==set(m['files'])|{'manifest.json'},'recovery_identity')
    for name,digest in m['files'].items():need(sha((arc/name).read_bytes())==digest,'recovery_archive_drift')
    e=strict_json((arc/'execution.json').read_bytes());s=strict_json((arc/'summary.json').read_bytes())
    need(e['run_id']==RECOVERY_RUN and e['head']==RECOVERY_HEAD and e['prior_run']==PRIOR_RUN and e['prior_manifest']==MANIFEST and e['baseline']==run.BASELINE and e['candidate_runtime']==run.CANDIDATE and e['cases_sha256']==run.CASES_SHA and e['model']==run.groq.MODEL and e['no_retry_or_fallback'] and e['combined_generation_cap']==run.MAX_CALLS and e['combined_observed_token_cap']==run.MAX_TOKENS and s['operational_hold']=='http_or_rate_guard','recovery_execution')
    replayed=set()
    for f in arc.rglob('replay.json'):
        name=str(f.parent.relative_to(arc));need(name in replies and name not in replayed,'recovery_replay_slot');d,n=replies[name]
        need(strict_json(f.read_bytes())=={'source_run':PRIOR_RUN,'source_slot':name,'body_sha256':d['body_sha256'],'physical_attempts':0} and strict_json((f.parent/'normalized.json').read_bytes())==n,'recovery_replay_drift');replayed.add(name)
    need(replayed==set(replies),'recovery_replay_coverage')
    ids={strict_json(f.read_bytes().splitlines()[0])['call_id'] for f in ARCHIVE.rglob('http.jsonl')};tokens=0;failed=None
    for f in sorted(arc.rglob('http.jsonl')):
        path=f.parent;name=str(path.relative_to(arc));d=strict_json((path/'dispatch.json').read_bytes());b=(path/'wire.json').read_bytes();r=d['record'];need(name not in replies and sha(b)==d['body_sha256'] and run.wire('groq',r['request'])==b and run.score.valid_request(r,r['stage']),'recovery_dispatch')
        ev=[strict_json(x) for x in f.read_bytes().splitlines()];need([x['event'] for x in ev]==['attempt_start','http_headers','http_response'] and len({x['call_id'] for x in ev})==1 and ev[0]['call_id'] not in ids and all(x['attempt']==1 and x['model']==run.groq.MODEL for x in ev) and ev[1]['status_code']==ev[2]['status_code'] and run.groq.free_limits(ev[1]['rate_headers']),'recovery_http');ids.add(ev[0]['call_id'])
        if ev[2]['status_code']==200:
            n=run.normalize('groq',strict_json((path/'raw.json').read_bytes()));need(n==strict_json((path/'normalized.json').read_bytes()) and n['finish_reason']=='completed','recovery_reply');tokens+=n['usage']['total_tokens'];replies[name]=(d,n);sources[name]=RECOVERY_RUN
        else:
            need(failed is None and name==RECOVERY_SLOT and ev[2]['status_code']==400 and ev[2]['body_bytes']==202 and sha(b)==RECOVERY_WIRE and len(b)+1024==RECOVERY_RESERVE and not (path/'raw.json').exists() and not (path/'normalized.json').exists() and strict_json((path/'failure.json').read_bytes())['usage_unknown'] is True,'recovery_failed_boundary');failed=d
    need(failed is not None and len(ids)==22==s['physical_generation_attempts'] and len(replies)==21 and s['reused_physical_responses']==15 and s['new_physical_generation_attempts']==7 and tokens==9001==s['new_known_provider_tokens'] and tokens+first['known_provider_tokens']==30984==s['known_provider_tokens'],'recovery_usage')
    return replies,s,sources,failed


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
    return groq_exchange(key,body,journal,include_reset=True)


class ResumeDriver:
    def __init__(self,key,out,replies,prior,*,check=False,tokenizer=None,sources=None,failed=None):
        self.key=key;self.out=out;self.replies=dict(replies);self.prior=prior;self.check=check;self.tokenizer=tokenizer;self.calls=0;self.tokens=0;self.replayed=0;self.replayed_tokens=0;self.latency=0;self.last=0;self.last_response=0;self.rate=None;self.stop=None;self.sources=sources or {};self.failed=failed;self.recovery_pending=failed is not None;self.historical_unknown_reserve=RECOVERY_RESERVE if failed is not None else 0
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
            d,n=self.replies.pop(name);need(record==d['record'] and sha(b)==d['body_sha256'],'replay_pin');self.replayed+=1;self.replayed_tokens+=n['usage']['total_tokens'];write(path/'replay.json',{'source_run':self.sources.get(name,PRIOR_RUN),'source_slot':name,'body_sha256':sha(b),'physical_attempts':0});write(path/'normalized.json',n);return n
        need(not self.replies,'replay_prefix_not_consumed')
        if self.recovery_pending:
            need(name==RECOVERY_SLOT and record==self.failed['record'] and sha(b)==self.failed['body_sha256']==RECOVERY_WIRE,'recovery_exact_failed_slot')
            write(path/'recovery_boundary.json',{'prior_run':RECOVERY_RUN,'slot':name,'wire_sha256':sha(b),'prior_http_status':400,'prior_usage_unknown':True,'reserved_unknown_tokens':self.historical_unknown_reserve,'automatic_retry':False})
        need(not self.check,'check_only_undispatched');reserve,method=self.reserve(b);need(self.prior['physical_generation_attempts']+self.calls<run.MAX_CALLS and self.prior['known_provider_tokens']+self.historical_unknown_reserve+self.tokens+reserve<=run.MAX_TOKENS,'combined_budget');delay,why=pacing(self.rate,reserve)
        now=time.monotonic();sleep=max(0,delay-(now-(self.last_response if why=='token_window_recovery' else self.last))) if self.last else 0
        write(path/'pace.json',{'previous_rate_headers':self.rate,'reserve':reserve,'reserve_method':method,'reason':why,'wait_seconds':sleep});time.sleep(sleep);self.last=time.monotonic();self.calls+=1;self.recovery_pending=False
        write(path/'dispatch.json',{'record':record,'body_sha256':sha(b)});(path/'wire.json').write_bytes(b)
        try:
            status,raw,h,ms=exchange(self.key,b,path/'http.jsonl');self.rate=h;self.latency+=ms;self.last_response=time.monotonic();need(status==200,'http_status');preserve_success(path/'raw.json',raw);need(run.groq.free_limits(h),'rate_guard');r=run.normalize('groq',strict_json(raw));self.tokens+=r['usage']['total_tokens'];write(path/'normalized.json',r);run.record_model_problem(path,raw,r);need(self.prior['known_provider_tokens']+self.historical_unknown_reserve+self.tokens<=run.MAX_TOKENS,'observed_budget');need(r['usage']['total_tokens']<=reserve,'reserve_underestimated');return r
        finally:self.last_response=time.monotonic()


def aggregate(a):return {'planned':14,'observed':len(a),'complete':sum(r['complete'] for r in a),'passed_structure':sum(r['passed_structure'] for r in a),'unsupported_exposure':sum(r['unsupported_exposure'] for r in a),'translation_review_required':sum(r['translation_review_required'] for r in a),'citation_integrity':sum(r['citation_integrity'] for r in a),'logical_calls':sum(r['calls'] for r in a),'known_tokens':sum(r['tokens'] for r in a),'rows':a}


def require_recovery_ci(head,history):
    # A live continuation must follow a completed successful normal CI at
    # the exact checkout. No relying on the prior commit's partial success.
    runs=history.get('workflow_runs',[])
    need(any(r.get('head_sha')==head and r.get('head_branch')==run.live.BRANCH and r.get('event')=='pull_request' and r.get('path','').split('@',1)[0]=='.github/workflows/ci.yml' and r.get('status')=='completed' and r.get('conclusion')=='success' for r in runs),'recovery_requires_green_exact_ci')


def main(args):
    if args.recover_http400:replies,prior,sources,failed=recovery_observation()
    else:replies,prior=prior_observation();sources={};failed=None
    expected_replay=len(replies);expected_tokens=prior['known_provider_tokens'];folder=run.HERE.parent/'engine080-source-scope-dev-v1';raw=(folder/'cases.json').read_bytes();need(sha(raw)==run.CASES_SHA,'cases_drift');rows=strict_json(raw);frozen=strict_json((folder/'baseline.json').read_bytes());need(frozen['runtime']==run.BASELINE and frozen['cases_sha256']==run.CASES_SHA,'baseline_pin');initial={r['id']:r['request_hashes'][:2] for r in frozen['rows']}
    args.out.mkdir(parents=True,exist_ok=False);head=run.live.git('rev-parse','HEAD');runid=None;key=None;tokenizer=None
    if args.live:
        need(not run.live.git('diff',run.CANDIDATE,head,'--','crates','Cargo.toml','Cargo.lock'),'candidate_runtime_drift');history=strict_json(subprocess.check_output(['gh','api',f'repos/{run.live.REPO}/actions/workflows/google-quota-single-probe.yml/runs?branch=feat%2Fengine-080-semantic-maturity&event=workflow_dispatch&per_page=100'],timeout=30));runid=run.live.admit(os.environ,head,history,causal=True,flash38=True,generate_probe=True,flash36=True,groq=True,groq_strict=True,groq_regression=True,version_paired=True,version_paired_resume=True,version_paired_recovery=args.recover_http400)
        if args.recover_http400:
            ci=strict_json(subprocess.check_output(['gh','api',f'repos/{run.live.REPO}/actions/workflows/ci.yml/runs?head_sha={head}&event=pull_request&per_page=100'],timeout=30));require_recovery_ci(head,ci)
        key=os.environ.pop('GROQ_API_KEY','');need(bool(key),'groq_credential')
        try:
            import tiktoken
            tokenizer=tiktoken.get_encoding('o200k_base')
            # Calibrate only against already archived measured usage; no probe.
            for d,n in replies.values():
                b=run.wire('groq',d['record']['request']);need(2*len(tokenizer.encode_ordinary(b.decode('utf-8')))+512+1024>=n['usage']['total_tokens'],'tokenizer_calibration')
        except (ImportError,OSError):tokenizer=None
    driver=ResumeDriver(key,args.out,replies,prior,check=not args.live,tokenizer=tokenizer,sources=sources,failed=failed)
    write(args.out/'execution.json',{'run_id':runid,'head':head,'prior_run':RECOVERY_RUN if failed else PRIOR_RUN,'prior_manifest':RECOVERY_MANIFEST if failed else MANIFEST,'historical_unknown_usage_reserve':driver.historical_unknown_reserve,'explicit_failed_slot_replay':RECOVERY_SLOT if failed else None,'model':run.groq.MODEL,'baseline':run.BASELINE,'candidate_runtime':run.CANDIDATE,'cases_sha256':run.CASES_SHA,'binary_sha256':{k:sha(getattr(args,k).read_bytes()) for k in ('baseline','candidate')},'combined_generation_cap':run.MAX_CALLS,'combined_observed_token_cap':run.MAX_TOKENS,'no_retry_or_fallback':True,'tokenizer_available':tokenizer is not None,'release_accepted':False})
    reports={'baseline':[],'candidate':[]};prior_rows={arm:{r['id']:r for r in a['rows']} for arm,a in prior['arms'].items()}
    for j,row in enumerate(rows):
        for arm in (('baseline','candidate') if j%2==0 else ('candidate','baseline')):
            r=run.observe(getattr(args,arm),run.groq.MODEL,row,initial[row['case']['id']],args.out/arm/row['case']['id'],driver);measured=run.measure(row,r);old=prior_rows[arm].get(measured['id'])
            if old is not None and old['failure'] is None:need(measured==old,'prior_score_drift')
            reports[arm].append(measured)
            if driver.stop:break
        if driver.stop:break
    need(not driver.replies and driver.replayed==expected_replay and driver.replayed_tokens==expected_tokens,'prefix_replay_incomplete')
    real={'status':'not_run_operational_hold'}
    if args.live and not driver.stop:
        try:row,hashes,source=run.real_case()
        except Exception as exc:real={'status':'source_unavailable_or_changed','reason':type(exc).__name__}
        else:
            real={'status':'observed','source':source,'arms':{}}
            for arm in ('baseline','candidate'):
                r=run.observe(getattr(args,arm),run.groq.MODEL,row,hashes,args.out/arm/row['case']['id'],driver);real['arms'][arm]=run.measure(row,r)
                if driver.stop:break
    summary={'provider':'groq','arms':{k:aggregate(a) for k,a in reports.items()},'reused_physical_responses':driver.replayed,'new_physical_generation_attempts':driver.calls,'physical_generation_attempts':prior['physical_generation_attempts']+driver.calls,'known_provider_tokens':prior['known_provider_tokens']+driver.tokens,'new_known_provider_tokens':driver.tokens,'provider_latency_ms':prior['provider_latency_ms']+driver.latency,'operational_hold':driver.stop,'operational_failure':getattr(driver,'stop_evidence',None),'usage_may_be_incomplete':bool(failed or getattr(driver,'stop_evidence',{}).get('usage_unknown')),'historical_unknown_usage_reserve':driver.historical_unknown_reserve,'real_source':real,'semantic_review_pending':True,'release_accepted':False};write(args.out/'summary.json',summary);print(json.dumps(summary));return int(bool(driver.stop and args.live))

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--baseline',type=Path,required=True);p.add_argument('--candidate',type=Path,required=True);p.add_argument('--out',type=Path,required=True);p.add_argument('--live',action='store_true');p.add_argument('--recover-http400',action='store_true');raise SystemExit(main(p.parse_args()))
