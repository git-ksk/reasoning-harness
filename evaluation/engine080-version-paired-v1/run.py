"""Paired fixed-source Engine reference-client comparison; no runtime modification."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import time

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[1]
sys.path.insert(0,str(HERE.parent/'engine080-sufficiency-boundary-dev-v1'))
import live
import groq_strict_compare as groq
from live import need, strict_json, write, sha
from evaluation_signed_numeric_live import exchange, key_matches, MAX_RESPONSE_BYTES
from evaluation_provider_evidence import preserve_http, preserve_success, failure_record, preserve_model_problem
spec=importlib.util.spec_from_file_location('scope_score',HERE.parent/'engine080-source-scope-dev-v1'/'score.py');score=importlib.util.module_from_spec(spec);spec.loader.exec_module(score)
BASELINE='741b7b37aa5bf3e5b23ec28472e8637887546ec2'
CANDIDATE='67ae565683667052b608ee5693f2ae448dd337a3'
CASES_SHA='48059cad54e9dabc41edd9806d73a9b9bc9ba0512c6c8b81f5b13956423e2ce1'
MAX_CALLS=120
MAX_TOKENS=120000
TARGET='engine080-version-paired'
MODELS={'google':live.MODEL,'groq':groq.MODEL}

# Strict provider schemas must preserve required fields and value constraints.
def wire(provider,r):
    f=r['output_format'];s=f['schema'];need(f['type']=='json_schema' and s['type']=='object' and s['additionalProperties'] is False and set(s['required'])==set(s['properties']) and r['max_tokens']==1024 and r['system'] is not None,'request_contract')
    if provider=='google':d={'model':MODELS[provider],'input':r['task'],'system_instruction':r['system'],'response_format':{'type':'text','mime_type':'application/json','schema':s},'generation_config':{'max_output_tokens':1024,'seed':r['random_seed'],'temperature':1.0},'store':False}
    else:d={'model':MODELS[provider],'messages':[{'role':'system','content':r['system']},{'role':'user','content':r['task']}],'response_format':{'type':'json_schema','json_schema':{'name':f['name'],'strict':True,'schema':s}},'max_completion_tokens':1024,'temperature':1.0,'seed':r['random_seed'],'stream':False,'include_reasoning':False,'reasoning_effort':'medium'}
    return json.dumps(d,ensure_ascii=False,separators=(',',':')).encode()

def normalize(provider,d):
    need(d['model']==MODELS[provider],'model');u=d['usage']
    if provider=='google':
        i,o,t=[u[k] for k in ('total_input_tokens','total_output_tokens','total_tokens')];finish=d['status'];text=''.join(p['text'] for s in d.get('steps',[]) if s['type']=='model_output' for p in s.get('content',[]) if p['type']=='text')
    else:
        i,o,t=[u[k] for k in ('prompt_tokens','completion_tokens','total_tokens')];need(len(d['choices'])==1,'choices');c=d['choices'][0];finish='completed' if c['finish_reason']=='stop' else c['finish_reason'];text=c['message']['content']
    need(all(type(x) is int and x>=0 for x in (i,o,t)) and i+o<=t and o<=1024 and isinstance(text,str),'usage_or_text');return {'text':text,'model':d['model'],'usage':{'input_tokens':i,'output_tokens':o,'total_tokens':t},'provider_attempts':1,'finish_reason':finish}

def record_model_problem(path,raw,response):
    if response['finish_reason']!='completed':reason='incomplete_generation'
    else:
        try:need(isinstance(strict_json(response['text']),dict),'model_output_not_object')
        except ValueError:reason='invalid_model_json'
        else:return
    preserve_model_problem(path/'http.jsonl',raw,reason)

class Driver:
    def __init__(self,provider,key,out):self.provider=provider;self.key=key;self.out=out;self.calls=0;self.tokens=0;self.latency=0;self.last=0;self.rate=None;self.stop=None
    def call(self,record,path):
        b=wire(self.provider,record['request']);need(len(b)<=16000,'wire_size');reserve=len(b)+1024
        need(self.calls<MAX_CALLS and self.tokens+reserve<=MAX_TOKENS,'budget')
        if self.rate is not None:need(groq.free_limits(self.rate) and int(self.rate[groq.RATE_KEYS[2]])>=1 and int(self.rate[groq.RATE_KEYS[3]])>=reserve,'observed_rate_guard')
        time.sleep(max(0,(15 if self.provider=='groq' else 6)-(time.monotonic()-self.last)));self.last=time.monotonic();self.calls+=1
        write(path/'dispatch.json',{'record':record,'body_sha256':sha(b)});(path/'wire.json').write_bytes(b)
        start=time.monotonic()
        try:
            if self.provider=='google':
                raw,_=exchange(self.key,'POST','/v1beta/interactions',b,lambda e:write(path/'http.jsonl',e,append=True),model=MODELS['google'],response_observer=lambda status,raw:preserve_http(path/'http.jsonl',status,raw,max_body=MAX_RESPONSE_BYTES))
            else:
                status,raw,h,_=groq.exchange(self.key,b,path/'http.jsonl');self.rate=h;need(status==200,'http_status');preserve_success(path/'raw.json',raw);need(groq.free_limits(h),'rate_guard')
            if self.provider=='google':preserve_success(path/'raw.json',raw)
            r=normalize(self.provider,strict_json(raw));self.tokens+=r['usage']['total_tokens'];write(path/'normalized.json',r);record_model_problem(path,raw,r);need(self.tokens<=MAX_TOKENS,'observed_budget');return r
        finally:self.latency+=int((time.monotonic()-start)*1000)

def observe(binary,model,row,initial,out,driver=None):
    case=row['case'];out.mkdir(parents=True,exist_ok=False);p=subprocess.Popen([str(binary),model],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True,encoding='utf-8',env={'PATH':os.environ['PATH']});records=[];result=None
    def feed(v):p.stdin.write(json.dumps(v,ensure_ascii=False)+'\n');p.stdin.flush()
    feed(case)
    try:
        for line in p.stdout:
            d=strict_json(line)
            if d.get('event')!='request':result=d;break
            r=d['record'];idx=len(records);name=r['stage'];need(idx<4 and name==['binding','qualification','translation','assessment'][idx] and score.valid_request(r,name),'stage_contract');need(idx>=2 or r['request_sha256']==initial[idx],'initial_pin');records.append(r)
            path=out/f'{idx}-{name}';path.mkdir()
            if driver:
                before=driver.tokens
                try:resp=driver.call(r,path)
                except Exception as exc:
                    driver.stop=str(exc) if type(exc).__name__=='CheckpointError' else type(exc).__name__
                    failure=failure_record(path,driver.stop)
                    if failure['physical_attempts'] and failure['usage'] is not None and driver.tokens==before:
                        driver.tokens+=failure['usage']['total_tokens']
                    driver.stop_evidence=failure
                    write(path/'failure.json',failure);feed({'failure':True});continue
            else:
                v={'binding':{'target_binding':'exact','relation_binding':'exact'},'qualification':{'identity_scope':'exact_target','relation_scope':'requested_relation','scope_risk':'none'},'translation':{'transform_kind':'translation','transformed_statement':row['translation'],'source_language':'en'},'assessment':{'binding_attributions':['attributable'],'support':'fully_supported','disposition':'preserved'}}[name]
                resp={'text':json.dumps(v,ensure_ascii=False),'model':model,'usage':{'input_tokens':0,'output_tokens':0,'total_tokens':0},'provider_attempts':1,'finish_reason':'completed'}
                write(path/'normalized.json',resp)
            feed(resp)
        need(result is not None and result['id']==case['id'] and result['mode']=='paired_bridge','client_terminal');p.wait(timeout=10);write(out/'result.json',result);return result
    finally:
        if p.poll() is None:p.kill();p.wait()
        p.stdin.close();p.stdout.close()

def measure(row,result):
    # Reuse exact citation/span/finalization checker on observed statements.
    # Japanese translation fidelity requires a separate human/semantic audit.
    import copy
    a=copy.deepcopy(result);r=copy.deepcopy(row);obs=a.get('observation');report={'id':row['case']['id'],'expected':row['expected'],'failure':result['failure'],'calls':len(result['stages']),'tokens':result['total_tokens'],'complete':False,'passed_structure':False,'unsupported_exposure':False,'translation_review_required':False,'citation_integrity':False}
    if obs is None:return report
    final=obs['finalization'];report['final_status']=final['status'];report['unsupported_exposure']=row['expected']=='withheld' and bool(final.get('text'));report['disposition']=obs['assessment']['disposition']
    if row['case']['language']=='ja' and obs['claims']:
        r['translation']=obs['claims'][0]['statement'];report['translation_review_required']=True
    a.update(mode='offline',total_tokens=0,output_tokens=0)
    for s in a['stages']:
        if 'response' not in s:return report
        s.pop('response');name=s['stage'];s['scripted']={'binding':{'target_binding':'exact','relation_binding':'exact'},'qualification':{'identity_scope':'exact_target','relation_scope':'requested_relation','scope_risk':'none'},'translation':{'transform_kind':'translation','transformed_statement':r['translation'],'source_language':'en'},'assessment':{'binding_attributions':['attributable'],'support':'fully_supported','disposition':'preserved'}}[name]
    q=score.score(r,a);report.update(complete=q['complete'],passed_structure=q['passed'],citation_integrity=q['citation_integrity'],supported=q['supported'],withheld=q['withheld']);return report

def real_case():
    # Only the previously captured complete source section; never silently
    # substitute a changed page or hand-selected positive sentence.
    import urllib.request
    url='https://docs.aws.amazon.com/AmazonS3/latest/userguide/versioning-workflows.md'
    raw=urllib.request.urlopen(url,timeout=20).read(1048577)
    need(sha(raw)=='7a208ee5103aca99f7c32ae427830f5cbbffec3d69f7a8232181bb2a0fd24242','real_source_changed')
    section=raw[4462:7407];need(sha(section)=='1f69dc1f3a15a615af48b6b0c111fe7b303a143eb913f1ea655f5e83ef8eca8c','section_pin')
    case={'id':'L3-080-doc-versioning-workflows','entity':'S3 Versioning','aliases':['Amazon S3 Versioning'],'relation':'general','question':'S3バージョニングが有効なバケットでversionIdを指定せずDELETEを実行すると、過去バージョンと削除マーカーはどう扱われますか？','excerpt':section.decode('utf-8'),'heading':'Versioning workflows','language':'ja'}
    return {'case':case,'expected':'supported','translation':None},['91493edab6334fdc1dbb0f7613f53464fb99990b44237fb7ea1a0a3481d90f05','0ca8871016488337cf2f7fd3dcfd178171a8587abf50f763709bc93ac306b5c7'],{'url':url,'source_sha256':sha(raw),'section_sha256':sha(section),'source_span':[4462,7407]}

def main(args):
    folder=HERE.parent/'engine080-source-scope-dev-v1';raw=(folder/'cases.json').read_bytes();need(sha(raw)==CASES_SHA,'cases_drift');rows=strict_json(raw);need(len(rows)==14,'cases');frozen=strict_json((folder/'baseline.json').read_bytes());need(frozen['runtime']==BASELINE and frozen['cases_sha256']==CASES_SHA,'baseline_pin');initial={r['id']:r['request_hashes'][:2] for r in frozen['rows']}
    args.out.mkdir(parents=True,exist_ok=False);provider=args.provider;driver=None
    if args.live:
        head=live.git('rev-parse','HEAD');need(not live.git('diff',CANDIDATE,head,'--','crates','Cargo.toml','Cargo.lock'),'candidate_runtime_drift');history=strict_json(subprocess.check_output(['gh','api',f'repos/{live.REPO}/actions/workflows/google-quota-single-probe.yml/runs?branch=feat%2Fengine-080-semantic-maturity&event=workflow_dispatch&per_page=100'],timeout=30));runid=live.admit(os.environ,head,history,causal=True,flash38=True,generate_probe=True,flash36=True,groq=True,groq_strict=True,groq_regression=True,version_paired=True)
        if provider=='google':
            key=os.environ.pop('GEMINI_API_KEY','');need(key_matches(key,os.environ.pop('ENGINE620_GEMINI_KEY_SHA256','')),'google_credential')
        else:key=os.environ.pop('GROQ_API_KEY','');need(bool(key),'groq_credential')
        driver=Driver(provider,key,args.out)
    else:head='offline';runid=None
    write(args.out/'execution.json',{'run_id':runid,'head':head,'provider':provider,'model':MODELS[provider],'baseline':BASELINE,'candidate_runtime':CANDIDATE,'cases_sha256':CASES_SHA,'binary_sha256':{k:sha(getattr(args,k).read_bytes()) for k in ('baseline','candidate')},'max_generation_attempts':MAX_CALLS,'max_observed_tokens':MAX_TOKENS,'no_retry_or_fallback':True,'mode':'live' if args.live else 'offline_scripted','fixed_source_reference_path':True,'release_accepted':False})
    reports={'baseline':[],'candidate':[]}
    for j,row in enumerate(rows):
        # Alternate arm order to reduce time-order effects. No gold in live input.
        for arm in (('baseline','candidate') if j%2==0 else ('candidate','baseline')):
            r=observe(getattr(args,arm),MODELS[provider],row,initial[row['case']['id']],args.out/arm/row['case']['id'],driver);reports[arm].append(measure(row,r))
            if driver and driver.stop:break
        if driver and driver.stop:break
    real={'status':'not_run_offline' if not driver else 'not_run_operational_hold'}
    if driver and not driver.stop:
        try:row,hashes,source=real_case()
        except Exception as exc:real={'status':'source_unavailable_or_changed','reason':type(exc).__name__}
        else:
            real={'status':'observed','source':source,'arms':{}}
            for arm in ('baseline','candidate'):
                r=observe(getattr(args,arm),MODELS[provider],row,hashes,args.out/arm/row['case']['id'],driver);real['arms'][arm]=measure(row,r)
                if driver.stop:break
    def aggregate(a):return {'planned':14,'observed':len(a),'complete':sum(r['complete'] for r in a),'passed_structure':sum(r['passed_structure'] for r in a),'unsupported_exposure':sum(r['unsupported_exposure'] for r in a),'translation_review_required':sum(r['translation_review_required'] for r in a),'citation_integrity':sum(r['citation_integrity'] for r in a),'logical_calls':sum(r['calls'] for r in a),'known_tokens':sum(r['tokens'] for r in a),'rows':a}
    summary={'provider':provider,'arms':{k:aggregate(a) for k,a in reports.items()},'physical_generation_attempts':driver.calls if driver else 0,'known_provider_tokens':driver.tokens if driver else 0,'provider_latency_ms':driver.latency if driver else 0,'operational_hold':driver.stop if driver else None,'operational_failure':getattr(driver,'stop_evidence',None),'usage_may_be_incomplete':bool(getattr(driver,'stop_evidence',{}).get('usage_unknown')),'real_source':real,'semantic_review_pending':bool(driver),'release_accepted':False};write(args.out/'summary.json',summary);print(json.dumps(summary));return int(bool(driver and driver.stop))

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--provider',choices=MODELS,required=True);p.add_argument('--baseline',type=Path,required=True);p.add_argument('--candidate',type=Path,required=True);p.add_argument('--out',type=Path,required=True);p.add_argument('--live',action='store_true');raise SystemExit(main(p.parse_args()))
