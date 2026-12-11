"""Limited post-fix replay. Reuse every previous response; five new assessments only."""
import argparse
import os
from pathlib import Path
import subprocess
import time
import run
import resume_groq as resume
from run import need,strict_json,write,sha
from evaluation_provider_evidence import preserve_http,preserve_success,MAX_BODY

RUNTIME='4c17170a05feb0d4b2e3b6d2fe7becc6ca5f8cb0'
TARGET='engine080-version-paired-translation-final'
PINS={'google':(48669245155,'cbe703cf69df899ac951c438bd3e1e8997e01903','bdf10865600bf81b1b5a4423ab775c061a1d2108d8ac1db09ed92ccf72ed0a00',64,61054), 'groq':(48694894504,'0640039cd6f4cd34ace7969f2541fef9ae51860b','5a5e8b3efa5ec9c34db732fbc59f6e4991f6a209716a50389f84da94806d97b6',63,92670)}
SLOTS={'google':('L3-080-O01','L3-080-O05'),'groq':('L3-080-O01','L3-080-O02','L3-080-O05')}
MAX_NEW_TOKENS=18000
PINS_SHA="0f2ae1fd7a94c52fd9f6870fd28de5d79d74c1a31298036fc0ba1385201c40bc"


def load(provider):
    rid,head,digest,count,tokens=PINS[provider];arc=run.HERE/f'live-observation-{rid}-{provider}';raw=(arc/'manifest.json').read_bytes();need(sha(raw)==digest,'final_archive_manifest');m=strict_json(raw)
    need(m['run_id']==rid and m['head']==head and {str(x.relative_to(arc)) for x in arc.rglob('*') if x.is_file()}==set(m['files'])|{'manifest.json'},'final_archive_identity')
    for path,h in m['files'].items():need(sha((arc/path).read_bytes())==h,'final_archive_drift')
    summary=strict_json((arc/'summary.json').read_bytes());e=strict_json((arc/'execution.json').read_bytes());need(e['baseline']==run.BASELINE and e['candidate_runtime']==run.CANDIDATE and e['cases_sha256']==run.CASES_SHA and summary['physical_generation_attempts']==count and summary['known_provider_tokens']==tokens,'final_archive_contract')
    prior={};sources={}
    if provider=='groq':prior,_,sources,_=resume.recovery_observation()
    records={};new_tokens=0;new_count=0;failed_count=0;replayed=set();ids=set()
    for f in sorted(arc.rglob('normalized.json')):
        p=f.parent;slot=str(p.relative_to(arc));n=strict_json(f.read_bytes());replay=p/'replay.json'
        if replay.exists():
            need(slot in prior and slot not in replayed,'final_prior_replay');d,old=prior[slot];need(n==old and strict_json(replay.read_bytes())=={'source_run':sources[slot],'source_slot':slot,'body_sha256':d['body_sha256'],'physical_attempts':0},'final_prior_drift');replayed.add(slot)
        else:
            d=strict_json((p/'dispatch.json').read_bytes());b=(p/'wire.json').read_bytes();need(sha(b)==d['body_sha256'] and run.wire(provider,d['record']['request'])==b and run.score.valid_request(d['record'],d['record']['stage']),'final_wire');need(run.normalize(provider,strict_json((p/'raw.json').read_bytes()))==n and n['finish_reason']=='completed','final_response');ev=[strict_json(x) for x in (p/'http.jsonl').read_bytes().splitlines()];need([x['event'] for x in ev]==['attempt_start','http_headers','http_response'] and len({x['call_id'] for x in ev})==1 and ev[0]['call_id'] not in ids and all(x['attempt']==1 and x['model']==run.MODELS[provider] for x in ev) and ev[1]['status_code']==ev[2]['status_code']==200,'final_http');ids.add(ev[0]['call_id']);new_tokens+=n['usage']['total_tokens'];new_count+=1
            if provider=='groq':need(run.groq.free_limits(ev[1]['rate_headers']),'final_rate')
        records[slot]=(d,n)
    need(replayed==set(prior),'final_replay_coverage')
    if provider=='groq':
        err=arc/'candidate/L3-080-doc-versioning-workflows/0-binding/http.error.json';f=strict_json(err.read_bytes());need(f['category']=='json_validation' and f['http_status']==400 and f['usage_unknown'],'final_real_error');failed_count=1
        need(new_count==40 and new_tokens==61686 and len(records)==61,'final_groq_usage')
    else:need(new_count==64 and new_tokens==61054 and len(records)==64,'final_google_usage')
    return records,summary


class Driver:
    def __init__(self,provider,records,out,*,key=None,pins=None,plan=False):
        self.provider=provider;self.records=records;self.out=out;self.key=key;self.pins=pins or {};self.plan=plan;self.calls=0;self.tokens=0;self.stop=None;self.latency=0;self.new_requests={};self.replayed=0;self.rate=None;self.last=0
    def call(self,record,path):
        slot=str(path.relative_to(self.out));b=run.wire(self.provider,record['request'])
        if slot in self.records:
            d,n=self.records[slot];need(record==d['record'] and sha(b)==d['body_sha256'],'final_replay_pin');self.replayed+=1;write(path/'replay.json',{'source_slot':slot,'wire_sha256':sha(b),'physical_attempts':0});write(path/'normalized.json',n);return n
        need(record['stage']=='assessment' and slot in {f'candidate/{i}/3-assessment' for i in SLOTS[self.provider]} and slot not in self.new_requests,'final_new_slot');self.new_requests[slot]=sha(b);write(path/'dispatch.json',{'record':record,'body_sha256':sha(b)});(path/'wire.json').write_bytes(b)
        need(self.pins.get(slot)==sha(b),'final_assessment_pin')
        if self.plan:need(False,'planned_assessment_only')
        need(self.pins.get(slot)==sha(b) and self.calls<len(SLOTS[self.provider]),'final_assessment_pin');reserve=len(b)+1024;need(self.tokens+reserve<=MAX_NEW_TOKENS,'final_new_budget')
        if self.provider=='groq':
            delay,why=resume.pacing(self.rate,reserve);time.sleep(max(0,delay-(time.monotonic()-self.last))) if self.last else None
        elif self.last:time.sleep(max(0,6-(time.monotonic()-self.last)))
        self.last=time.monotonic();self.calls+=1
        try:
            if self.provider=='google':raw,_=run.exchange(self.key,'POST','/v1beta/interactions',b,lambda e:write(path/'http.jsonl',e,append=True),model=run.MODELS[self.provider],response_observer=lambda status,raw:preserve_http(path/'http.jsonl',status,raw,max_body=run.MAX_RESPONSE_BYTES))
            else:
                status,raw,h,_=resume.exchange(self.key,b,path/'http.jsonl');self.rate=h;need(status==200,'http_status')
            preserve_success(path/'raw.json',raw)
            if self.provider=='groq':need(run.groq.free_limits(self.rate),'rate_guard')
            n=run.normalize(self.provider,strict_json(raw));self.tokens+=n['usage']['total_tokens'];write(path/'normalized.json',n);run.record_model_problem(path,raw,n);need(self.tokens<=MAX_NEW_TOKENS and n['usage']['total_tokens']<=reserve,'final_observed_budget');return n
        finally:self.latency+=int((time.monotonic()-self.last)*1000);self.last=time.monotonic()


def main(a):
    records,old=load(a.provider);folder=run.HERE.parent/'engine080-source-scope-dev-v1';raw=(folder/'cases.json').read_bytes();need(sha(raw)==run.CASES_SHA,'final_cases');rows=strict_json(raw);frozen=strict_json((folder/'baseline.json').read_bytes());initial={r['id']:r['request_hashes'][:2] for r in frozen['rows']};a.out.mkdir(parents=True,exist_ok=False)
    pinraw=(run.HERE/'translation-final-pins.json').read_bytes();need(sha(pinraw)==PINS_SHA,'final_pins_digest');pins=strict_json(pinraw)[a.provider];head=run.live.git('rev-parse','HEAD');runid=None;key=None
    if a.live:
        need(not run.live.git('diff',RUNTIME,head,'--','crates','Cargo.toml','Cargo.lock'),'final_runtime_drift');need(set(pins)=={f'candidate/{i}/3-assessment' for i in SLOTS[a.provider]},'final_pins')
        history=strict_json(subprocess.check_output(['gh','api',f'repos/{run.live.REPO}/actions/workflows/google-quota-single-probe.yml/runs?branch=feat%2Fengine-080-semantic-maturity&event=workflow_dispatch&per_page=100'],timeout=30));runid=run.live.admit(os.environ,head,history,causal=True,flash38=True,generate_probe=True,flash36=True,groq=True,groq_strict=True,groq_regression=True,version_paired=True,version_paired_resume=True,version_paired_recovery=True,version_paired_final=True)
        ci=strict_json(subprocess.check_output(['gh','api',f'repos/{run.live.REPO}/actions/workflows/ci.yml/runs?head_sha={head}&event=pull_request&per_page=100'],timeout=30));resume.require_recovery_ci(head,ci)
        if a.provider=='google':key=os.environ.pop('GEMINI_API_KEY','');need(run.key_matches(key,os.environ.pop('ENGINE620_GEMINI_KEY_SHA256','')),'final_google_credential')
        else:key=os.environ.pop('GROQ_API_KEY','');need(bool(key),'final_groq_credential')
    d=Driver(a.provider,records,a.out,key=key,pins=pins,plan=not a.live);reports=[];failures=[];oldrows={r['id']:r for r in old['arms']['candidate']['rows']};write(a.out/'execution.json',{'run_id':runid,'head':head,'runtime':RUNTIME,'provider':a.provider,'cases_sha256':run.CASES_SHA,'prior_manifest':PINS[a.provider][2],'new_slots':SLOTS[a.provider],'max_new_calls':len(SLOTS[a.provider]),'max_new_tokens':MAX_NEW_TOKENS,'no_retry_or_fallback':True,'release_accepted':False})
    for row in rows:
        i=row['case']['id'];r=run.observe(a.candidate,run.MODELS[a.provider],row,initial[i],a.out/'candidate'/i,d);m=run.measure(row,r);reports.append(m)
        if i not in SLOTS[a.provider]:need(m==oldrows[i],'final_unaffected_score_drift')
        if d.stop:
            failures.append({'id':i,'reason':d.stop,'evidence':d.stop_evidence})
            if a.live or d.stop!='planned_assessment_only':break
            d.stop=None;d.stop_evidence=None
    if not a.live:need(len(reports)==14 and d.new_requests==pins and d.calls==0,'final_plan_coverage')
    else:need(set(d.new_requests).issubset(pins) and (bool(failures) or (d.new_requests==pins and d.calls==len(pins) and len(reports)==14)),'final_new_coverage')
    summary={'provider':a.provider,'planned':14,'observed':len(reports),'passed_structure':sum(r['passed_structure'] for r in reports),'unsupported_exposure':sum(r['unsupported_exposure'] for r in reports),'citation_integrity':sum(r['citation_integrity'] for r in reports),'rows':reports,'new_physical_calls':d.calls,'new_known_tokens':d.tokens,'replayed_responses':d.replayed,'assessment_wires':d.new_requests,'failures':failures,'historical_usage_unknown':a.provider=='groq','baseline':old['arms']['baseline']['passed_structure'],'historical_candidate':old['arms']['candidate']['passed_structure'],'semantic_review_pending':True,'release_accepted':False};write(a.out/'summary.json',summary);print(__import__('json').dumps(summary));return int(bool(a.live and failures))

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--provider',choices=run.MODELS,required=True);p.add_argument('--candidate',type=Path,required=True);p.add_argument('--out',type=Path,required=True);p.add_argument('--live',action='store_true');raise SystemExit(main(p.parse_args()))
