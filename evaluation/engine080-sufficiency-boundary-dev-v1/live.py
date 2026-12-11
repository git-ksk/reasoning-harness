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
from evaluation_signed_numeric_live import exchange, write, key_matches, MAX_RESPONSE_BYTES
from evaluation_provider_evidence import preserve_http, preserve_success, preserve_model_problem
from evaluation_failure_policy import Failure, Usage, Action, action

MODEL = 'gemini-3.5-flash-lite'
REVISION = '3.5-flash-lite-07-2026'
REPO = 'git-ksk/reasoning-harness'
BRANCH = 'feat/engine-080-semantic-maturity'
WORKFLOW = '.github/workflows/google-quota-single-probe.yml'
TARGET = 'existing-sufficiency-080'
CONTINUATION = TARGET + '-remainder'
REVISED = TARGET + '-v2'
EXPANDED = TARGET + '-expanded'
COMPLEX = TARGET + '-complex'
AUDITED = TARGET + '-audited'
AUDITED_REMAINDER = AUDITED + '-remainder'
AUDITED_RECOVERY = AUDITED + '-recovery'
CAUSAL = TARGET + '-causal'
HYDROGEN = CAUSAL + '-hydrogen'
HYDROGEN_MODEL = 'gemini-4-hydrogen'
FLASH38 = CAUSAL + '-flash38'
GENERATE_PROBE = CAUSAL + '-generate-probe'
FLASH36 = CAUSAL + '-flash36'
FLASH36_MODEL = 'gemini-3.6-flash'
FLASH36_PINS_SHA = 'bd55b0f7607d68c724f2ae89e313367b2fd6ebf03c39bbf6c72f3aa5bc8a3654'
GENERATE_RUN = 48580118957
GENERATE_HEAD = '732fed5af26510f2ee5fa095a2b6231bc79ba326'
GENERATE_MANIFEST = 'be7a8f2f3dfed852072a7236c4bd58dd6eacbd2f947205c62c67e7915ef06969'
FLASH38_RUN = 48578795564
FLASH38_HEAD = '5d477979dba3657a9aaa306d63452ff62f231462'
FLASH38_MANIFEST = '447bfb8c1c6de9ceddf6b4cde9a1f7b74b2d5dc7efa124310fb95e1d5d28804b'
FLASH38_MODEL = 'gemini-3.8-flash'
FLASH38_PINS_SHA = '87c22f1bd8be4dc712f59e6f8b78fb687739f5d4fed834f8687f895ae87e1cd6'
HYDROGEN_RUN = 48577562859
HYDROGEN_HEAD = '661321c7112c565118f447c198f028c357511ab1'
HYDROGEN_MANIFEST = '29df4e7c0ec49b993e34d91877a86246810c9e6a7ff668876ba0ada556a4a28b'
CAUSAL_RUN = 48574992558
CAUSAL_HEAD = 'ef06680c03d0eebb55cc962e9742590dc4a3a057'
CAUSAL_MANIFEST = '9f9bcd826d65675068bfcdb32ca115c94b2a3370279dbe3fa12659c82feeb5f6'
HYDROGEN_PINS_SHA = '32b9d7c25623f1c0503d4a29976ce98fba80ff6b2a068abc2e5e531739b2b464'
CAUSAL_CASES_SHA = '2bf153d1e79167919edf24e2af205a21f3451d670f128865054b29ccc4824746'
CAUSAL_PINS_SHA = 'e23ed86c6e9ee4d8409327809ed837e9f47e72cb39488a5e88fc3edc952f82f8'
AUDITED_RECOVERY_RUN = 48567425986
AUDITED_RECOVERY_HEAD = '388a1b7d914b25ec3b0df7f68ca0d55b3cb7157d'
AUDITED_RECOVERY_MANIFEST = '2df4ccdbb554900468fba8a3437e2d2407dfdd31fcda0d7119c4535e2982f72b'
AUDITED_REMAINDER_RUN = 48566138057
AUDITED_REMAINDER_HEAD = '78dd60e0a7d9c48b528101224c1936fa6da627ba'
AUDITED_REMAINDER_MANIFEST = 'eac36ffc7b69b5833804b66a7ab43aa313d5726a0ce3942b58459a5f042f5256'
AUDITED_RUN = 48563337458
AUDITED_HEAD = 'ee78959fb287a0748ed5f8df11e1b7dd5944feed'
AUDITED_MANIFEST = 'a45bed92ee5331ca60388339eee01ccf3d967ef8a7ee7d60ea9c1f388c8f6e7c'
COMPLEX_RUN = 48558500019
COMPLEX_HEAD = '313e163c010ce8f7cf5b18ae144425c199e28514'
COMPLEX_MANIFEST = '0ecb9e7b03c026e05c5d8f4c1d8748a0e09a510bbd353e7a2f4f91b8e915552d'
AUDITED_PINS_SHA = '2435fd7770e5ae0ce5e4e3a15e742801f325d13967eb06275e495aa3593afb6b'
AUDITED_CASES_SHA = 'ae5ebceebd3e1a0616acb6ba1b6bb1e9b687c00a047cfbde534b0cf57e7adaae'
EXPANDED_RUN = 48556223632
EXPANDED_HEAD = '2688638c4644bc8059fee6f62dc3131a750017a5'
EXPANDED_MANIFEST = '36f1d4052abb1b4cad1e9e378c3565e6eb81a75a2b64ebf015e80f576e701939'
COMPLEX_PINS_SHA = '4c2180b7b7aae54dcbe3a4c4f4e48ffd0498bed751f5647d276d17c39e980349'
COMPLEX_CASES_SHA = '8af58b62178c5c49ac6b4364dbf6824fd36acd94be27e1fc10ded85bb13e9af7'
V2_RUN = 48553486649
V2_HEAD = '77a6569db87e010f9648382017e2df746edd72ff'
V2_MANIFEST = '59e917ddfb74afe790d7a74b3eb97f13ec6aeae1bd9b7f848649afd3fda15d7f'
EXPANDED_PINS_SHA = 'ef665b308636803e713bc85208ca91ceb0d45bd64a7016f0b8eb2d8c092f6049'
EXPANDED_CASES_SHA = 'b808d5cd29a48f582fdb78883d950b3af05f0e2b407d4f5088a52718304723ce'
REMAINDER_RUN = 48549059862
REMAINDER_HEAD = '326ccebefee28b1d1972af965907f56d3eba9faa'
REMAINDER_MANIFEST = '64d94d4c7d18cfbb1c74f11e90ec35e8673d9886801780fd8916de379262ec5a'
REVISED_PINS_SHA = '34588168c8dbd2556d21bfd9b397d8c0ce42df10840dad1f2ad6543bbff5b6e2'
FIRST_RUN = 48539782411
FIRST_HEAD = 'b93a467ac84bb8cc2557b38673e0943570f33d14'
FIRST_MANIFEST = '0574d9d36219096e78600d6d205ddbed9a824e2585dfbd7edbb2a066cef3c740'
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

def admit(env,head,history,*,continuation=False,revised=False,expanded=False,complex=False,audited=False,audited_remainder=False,audited_recovery=False,causal=False,hydrogen=False,flash38=False,generate_probe=False,flash36=False,groq=False,groq_strict=False,groq_regression=False,version_paired=False,version_paired_resume=False,version_paired_recovery=False,version_paired_final=False):
    need((not version_paired_final or version_paired_recovery) and (not version_paired_recovery or version_paired_resume) and (not version_paired_resume or version_paired) and (not version_paired or groq_regression) and (not groq_regression or groq_strict) and (not groq_strict or groq) and (not groq or flash36) and (not flash36 or generate_probe) and (not generate_probe or (flash38 and causal)) and (not (hydrogen or flash38) or causal) and not (hydrogen and flash38) and sum((continuation,revised,expanded,complex,audited,causal))<=1 and (not (audited_remainder or audited_recovery) or audited) and not (audited_remainder and audited_recovery),'exclusive_mode')
    prior = dict(PRIOR)
    if continuation or revised or expanded or complex or audited or causal: prior[FIRST_RUN] = FIRST_HEAD
    if revised or expanded or complex or audited or causal: prior[REMAINDER_RUN] = REMAINDER_HEAD
    if expanded or complex or audited or causal: prior[V2_RUN] = V2_HEAD
    if complex or audited or causal: prior[EXPANDED_RUN] = EXPANDED_HEAD
    if audited or causal: prior[COMPLEX_RUN] = COMPLEX_HEAD
    if audited_remainder or audited_recovery or causal: prior[AUDITED_RUN] = AUDITED_HEAD
    if audited_recovery or causal: prior[AUDITED_REMAINDER_RUN] = AUDITED_REMAINDER_HEAD
    if causal: prior[AUDITED_RECOVERY_RUN] = AUDITED_RECOVERY_HEAD
    if hydrogen or flash38: prior[CAUSAL_RUN] = CAUSAL_HEAD
    if flash38: prior[HYDROGEN_RUN] = HYDROGEN_HEAD
    if generate_probe: prior[FLASH38_RUN] = FLASH38_HEAD
    if flash36: prior[GENERATE_RUN] = GENERATE_HEAD
    if groq: prior[48582348673] = '438bee0f7c3028925d986c2eef7ed473e68c5b1b'
    if groq_strict: prior[48590498414] = '93c5cf75b14af4b832b53e26bbdf8e8c279091f4'
    if groq_regression: prior[48594625909] = '3a33b9df2bff94fa0318455fb4c5a98876a825b9'
    if version_paired: prior[48597251477] = '67ae565683667052b608ee5693f2ae448dd337a3'
    if version_paired_resume: prior[48669245155] = 'cbe703cf69df899ac951c438bd3e1e8997e01903'
    if version_paired_recovery: prior[48678319445] = '28859f9da56e4e2b0fe81548bd41c76728ac452a'
    if version_paired_final: prior[48694894504] = '0640039cd6f4cd34ace7969f2541fef9ae51860b'
    ref='refs/heads/'+BRANCH
    need(all(env.get(k)==v for k,v in {'GITHUB_ACTIONS':'true','GITHUB_REPOSITORY':REPO,'GITHUB_EVENT_NAME':'workflow_dispatch','GITHUB_REF':ref,'GITHUB_RUN_ATTEMPT':'1','GITHUB_SHA':head,'GITHUB_WORKFLOW_SHA':head,'GITHUB_WORKFLOW_REF':f'{REPO}/{WORKFLOW}@{ref}','ENGINE080_TARGET':'engine080-version-paired-translation-final' if version_paired_final else 'engine080-version-paired-groq-recovery' if version_paired_recovery else 'engine080-version-paired-groq-resume' if version_paired_resume else 'engine080-version-paired' if version_paired else AUDITED+'-groq120b' if groq_regression else CAUSAL+'-groq120b-strict' if groq_strict else CAUSAL+'-groq120b' if groq else FLASH36 if flash36 else GENERATE_PROBE if generate_probe else FLASH38 if flash38 else HYDROGEN if hydrogen else CAUSAL if causal else AUDITED_RECOVERY if audited_recovery else AUDITED_REMAINDER if audited_remainder else AUDITED if audited else COMPLEX if complex else EXPANDED if expanded else REVISED if revised else CONTINUATION if continuation else TARGET}.items()),'ci_identity')
    current=int(env['GITHUB_RUN_ID']); runs=history['workflow_runs']
    need(history['total_count']==len(runs)==len(prior)+1 and len({r['id'] for r in runs})==len(runs),'dispatch_history')
    for r in runs:
        need(r['run_attempt']==1 and r['head_branch']==BRANCH and r['event']=='workflow_dispatch' and r['path'].split('@',1)[0]==WORKFLOW,'run_identity')
        if r['id']==current: need(r['head_sha']==head and r['status']=='in_progress','current_identity')
        else: need(prior.get(r['id'])==r['head_sha'] and r['status']=='completed' and r['conclusion']==('success' if r['id'] in (EXPANDED_RUN,48594625909) else 'failure'),'prior_identity')
    need(current not in prior and any(r['id']==current for r in runs),'current_missing')
    return current

def parse_reply(data,stage,*,model=MODEL):
    need(data.get('model')==model,'model_identity')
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

def first_observation(rows, archive=None):
    archive = archive or HERE / f'live-observation-{FIRST_RUN}'
    raw = (archive/'manifest.json').read_bytes()
    need(sha(raw)==FIRST_MANIFEST,'first_manifest')
    manifest=strict_json(raw)
    need(manifest['run_id']==FIRST_RUN and manifest['head']==FIRST_HEAD,'first_identity')
    need({p.name for p in archive.iterdir()}==set(manifest['files'])|{'manifest.json'},'first_file_set')
    for name,digest in manifest['files'].items():
        need(sha((archive/name).read_bytes())==digest,'first_artifact_drift')
    summary=strict_json((archive/'summary.json').read_bytes())
    execution=strict_json((archive/'execution.json').read_bytes())
    need(execution['run_id']==FIRST_RUN and execution['head']==FIRST_HEAD and execution['wire_sha256']==WIRE_SHA and execution['plan_sha256']==PINS_SHA,'first_execution')
    need(summary['generation_attempts']==11 and summary['metadata_attempts']==1 and summary['unattempted']==10 and summary['status']=='HOLD' and summary['reason']=='http_status_or_size','first_summary')
    need(len(rows)==21 and [x['slot'] for x in summary['slots']]==[s['slot'] for s,_ in rows[:11]],'first_slot_order')
    replies={};total=output=0
    for index,(slot,body) in enumerate(rows[:11]):
        name=slot['slot']; dispatch=strict_json((archive/(name+'.dispatch.json')).read_bytes())
        need(dispatch=={'slot':slot,'wire_sha256':sha(body)},'first_dispatch_pin')
        events=[strict_json(line) for line in (archive/(name+'.http.jsonl')).read_bytes().splitlines()]
        need([e['event'] for e in events]==['attempt_start','http_headers','http_response'] and len({e['call_id'] for e in events})==1,'first_http')
        if index==10:
            need(name=='S06-binding' and events[-1]['status_code']==503 and summary['slots'][index]['usage_unknown'] is True,'first_failure')
            continue
        need(events[-1]['status_code']==200,'first_http_status')
        u,text,problem=parse_reply(strict_json((archive/(name+'.raw.json')).read_bytes()),slot['stage'])
        need(problem is None and text is not None and summary['slots'][index]['state']=='parsed','first_reply')
        total+=u.total_tokens;output+=u.output_tokens;replies[name]=text
    need(total==summary['known_total_tokens']==7843 and output==summary['known_output_tokens']==224,'first_usage')
    need(not any((archive/(s['slot']+'.dispatch.json')).exists() for s,_ in rows[11:]),'first_remaining')
    return replies,summary

def revised_pinned(wire,*,expanded=False,complex=False,audited=False,causal=False):
    need(sum((expanded,complex,audited,causal))<=1,'exclusive_cohort')
    case_file='causal-cases-v1.json' if causal else 'audited-cases-v1.json' if audited else 'complex-cases.json' if complex else 'expanded-cases.json' if expanded else 'cases.json'
    cases_sha=CAUSAL_CASES_SHA if causal else AUDITED_CASES_SHA if audited else COMPLEX_CASES_SHA if complex else EXPANDED_CASES_SHA if expanded else CASES_SHA
    raw=(HERE/('causal-pins-v1.json' if causal else 'audited-pins-v1.json' if audited else 'complex-pins.json' if complex else 'expanded-pins.json' if expanded else 'revised-pins.json')).read_bytes()
    need(sha(raw)==(CAUSAL_PINS_SHA if causal else AUDITED_PINS_SHA if audited else COMPLEX_PINS_SHA if complex else EXPANDED_PINS_SHA if expanded else REVISED_PINS_SHA) and sha((HERE/case_file).read_bytes())==cases_sha,'revised_pin_digest')
    plan=strict_json(raw); slots=plan['slots']; cases=strict_json((HERE/case_file).read_bytes())
    need(plan['model']==MODEL and plan['cases_sha256']==cases_sha and plan['diagnostic_only'] is True and len(slots)==len(cases)==(10 if causal else 48 if audited else 24 if complex else 12),'revised_plan')
    need({p.name for p in wire.iterdir()}=={s['slot']+'.json' for s in slots},'revised_wire_set')
    rows=[]
    for slot,c in zip(slots,cases):
        need(slot['case_id']==c['id'] and slot['slot']==c['id']+'-sufficiency' and slot['stage']=='sufficiency','revised_slot')
        body=(wire/(slot['slot']+'.json')).read_bytes(); data=strict_json(body)
        need(sha(body)==slot['wire_sha256'] and len(body)==slot['wire_bytes'] and 0<len(body)<=16000,'revised_wire_pin')
        need(data['model']==MODEL and data['store'] is False and data['generation_config']['max_output_tokens']==CAP and data['generation_config']['seed']==74001,'revised_policy')
        rows.append((slot,body))
    return rows

def archived_scores(*,expanded=False,complex=False,audited=False,causal=False):
    archives=[(FIRST_RUN,FIRST_HEAD,FIRST_MANIFEST),(REMAINDER_RUN,REMAINDER_HEAD,REMAINDER_MANIFEST)]
    if expanded or complex or audited or causal: archives.append((V2_RUN,V2_HEAD,V2_MANIFEST))
    if complex or audited or causal: archives.append((EXPANDED_RUN,EXPANDED_HEAD,EXPANDED_MANIFEST))
    if audited or causal: archives.append((COMPLEX_RUN,COMPLEX_HEAD,COMPLEX_MANIFEST))
    if causal: archives.extend([(AUDITED_RUN,AUDITED_HEAD,AUDITED_MANIFEST),(AUDITED_REMAINDER_RUN,AUDITED_REMAINDER_HEAD,AUDITED_REMAINDER_MANIFEST),(AUDITED_RECOVERY_RUN,AUDITED_RECOVERY_HEAD,AUDITED_RECOVERY_MANIFEST)])
    for run,head,manifest_sha in archives:
        archive=HERE/f'live-observation-{run}'; raw=(archive/'manifest.json').read_bytes()
        need(sha(raw)==manifest_sha,'prior_manifest'); m=strict_json(raw)
        need(m['run_id']==run and m['head']==head and {p.name for p in archive.iterdir()}==set(m['files'])|{'manifest.json'},'prior_files')
        for name,digest in m['files'].items(): need(sha((archive/name).read_bytes())==digest,'prior_drift')
    return strict_json((HERE/f'live-observation-{REMAINDER_RUN}'/'scores.json').read_bytes())['rows']

def score_revised(replies,previous,*,expanded=False,complex=False,audited=False,causal=False):
    earlier={r['id']:r for r in previous}; cases=strict_json((HERE/('causal-cases-v1.json' if causal else 'audited-cases-v1.json' if audited else 'complex-cases.json' if complex else 'expanded-cases.json' if expanded else 'cases.json')).read_bytes()); result=[]
    for c in cases:
        old=earlier.get(c['id'],{}); raw=replies.get(c['id']+'-sufficiency')
        decision=strict_json(raw)['decision'] if raw is not None else None
        q=old.get('qualification')
        eligible=(decision=='sufficient' and q=={'identity_scope':'exact_target','relation_scope':'requested_relation','scope_risk':'none'}) if decision is not None and q is not None else None
        result.append({'id':c['id'],'expected':c['expected'],'previous_decision':old.get('sufficiency'),'decision':decision,'label_correct':decision==c['expected'] if decision is not None else None,'eligibility_with_archived_qualification':eligible,'previously_measured':old.get('sufficiency') is not None})
    return {'rows':result,'diagnostic_only':True,'fresh_qualification_calls':0,'final_answer_acceptance':False}

def audited_first_observation(rows, archive=None):
    archive=archive or HERE/f'live-observation-{AUDITED_RUN}'
    raw=(archive/'manifest.json').read_bytes(); need(sha(raw)==AUDITED_MANIFEST,'audited_first_manifest')
    m=strict_json(raw); need(m['run_id']==AUDITED_RUN and m['head']==AUDITED_HEAD and {p.name for p in archive.iterdir()}==set(m['files'])|{'manifest.json'},'audited_first_identity')
    for name,digest in m['files'].items(): need(sha((archive/name).read_bytes())==digest,'audited_first_drift')
    e=strict_json((archive/'execution.json').read_bytes()); summary=strict_json((archive/'summary.json').read_bytes())
    need(e['run_id']==AUDITED_RUN and e['head']==AUDITED_HEAD and e['wire_sha256']==e['plan_sha256']==AUDITED_PINS_SHA and e['audited_diagnostic'] is True and e['no_retry_or_fallback'] is True,'audited_first_execution')
    need(summary['status']=='HOLD' and summary['reason']=='http_status_or_size' and summary['generation_attempts']==16 and summary['unattempted']==32 and summary['metadata_attempts']==1 and summary['usage_may_be_incomplete'] is True,'audited_first_summary')
    need(len(rows)==48 and len(summary['slots'])==16 and strict_json((archive/'metadata.raw.json').read_bytes())['version']==REVISION,'audited_first_slots')
    replies={}; total=output=0; call_ids=set()
    for i,((slot,body),t) in enumerate(zip(rows,summary['slots'])):
        n=slot['slot']; need(n==t['slot'] and strict_json((archive/(n+'.dispatch.json')).read_bytes())=={'slot':slot,'wire_sha256':sha(body)},'audited_first_dispatch')
        events=[strict_json(line) for line in (archive/(n+'.http.jsonl')).read_bytes().splitlines()]
        need([x['event'] for x in events]==['attempt_start','http_headers','http_response'] and len({x['call_id'] for x in events})==1 and events[0]['call_id'] not in call_ids and all(x['attempt']==1 and x['model']==MODEL for x in events),'audited_first_http'); call_ids.add(events[0]['call_id'])
        if i==15:
            need(n=='A-X04-sufficiency' and t['state']=='failed' and t['usage_unknown'] is True and events[-1]['status_code']==events[-2]['status_code']==503,'audited_first_failure'); continue
        need(t['state']=='parsed' and events[-1]['status_code']==events[-2]['status_code']==200,'audited_first_status')
        u,reply,problem=parse_reply(strict_json((archive/(n+'.raw.json')).read_bytes()),'sufficiency')
        need(problem is None and reply is not None and u.total_tokens==t['total_tokens'] and u.output_tokens==t['output_tokens'],'audited_first_reply'); replies[n]=reply;total+=u.total_tokens;output+=u.output_tokens
    need(len(replies)==15 and total==summary['known_total_tokens']==9910 and output==summary['known_output_tokens']==172,'audited_first_usage')
    need(not any((archive/(slot['slot']+'.dispatch.json')).exists() for slot,_ in rows[16:]),'audited_first_undispatched')
    scores=score_revised(replies,[],audited=True); need(scores==summary['scores']==strict_json((archive/'scores.json').read_bytes()) and sum(r['label_correct'] is True for r in scores['rows'])==15,'audited_first_score')
    return replies,summary

def audited_recovery_observations(rows, archive=None):
    replies, first=audited_first_observation(rows)
    archive=archive or HERE/f'live-observation-{AUDITED_REMAINDER_RUN}'
    raw=(archive/'manifest.json').read_bytes(); need(sha(raw)==AUDITED_REMAINDER_MANIFEST,'recovery_manifest')
    m=strict_json(raw); need(m['run_id']==AUDITED_REMAINDER_RUN and m['head']==AUDITED_REMAINDER_HEAD and {p.name for p in archive.iterdir()}==set(m['files'])|{'manifest.json'},'recovery_identity')
    for name,digest in m['files'].items(): need(sha((archive/name).read_bytes())==digest,'recovery_drift')
    e=strict_json((archive/'execution.json').read_bytes()); summary=strict_json((archive/'summary.json').read_bytes())
    need(e['run_id']==AUDITED_REMAINDER_RUN and e['head']==AUDITED_REMAINDER_HEAD and e['wire_sha256']==e['plan_sha256']==AUDITED_PINS_SHA and e['audited_remainder'] is True and e['continuation_of']==AUDITED_RUN,'recovery_execution')
    need(summary['status']=='HOLD' and summary['reason']=='http_status_or_size' and summary['generation_attempts']==6 and summary['unattempted']==26 and summary['metadata_attempts']==1 and summary['usage_may_be_incomplete'] is True,'recovery_summary')
    need(len(summary['slots'])==6 and strict_json((archive/'metadata.raw.json').read_bytes())['version']==REVISION,'recovery_slots')
    total=output=0; call_ids=set()
    for i,((slot,body),t) in enumerate(zip(rows[16:],summary['slots'])):
        n=slot['slot']; need(n==t['slot'] and n not in replies and strict_json((archive/(n+'.dispatch.json')).read_bytes())=={'slot':slot,'wire_sha256':sha(body)},'recovery_dispatch')
        events=[strict_json(line) for line in (archive/(n+'.http.jsonl')).read_bytes().splitlines()]
        need([x['event'] for x in events]==['attempt_start','http_headers','http_response'] and len({x['call_id'] for x in events})==1 and events[0]['call_id'] not in call_ids and all(x['attempt']==1 and x['model']==MODEL for x in events),'recovery_http'); call_ids.add(events[0]['call_id'])
        if i==5:
            need(n=='A-X10-sufficiency' and t['state']=='failed' and t['usage_unknown'] is True and events[-1]['status_code']==events[-2]['status_code']==503,'recovery_failure'); continue
        need(t['state']=='parsed' and events[-1]['status_code']==events[-2]['status_code']==200,'recovery_status')
        u,reply,problem=parse_reply(strict_json((archive/(n+'.raw.json')).read_bytes()),'sufficiency')
        need(problem is None and reply is not None and u.total_tokens==t['total_tokens'] and u.output_tokens==t['output_tokens'],'recovery_reply'); replies[n]=reply;total+=u.total_tokens;output+=u.output_tokens
    need(len(replies)==20 and total==summary['known_total_tokens']==3115 and output==summary['known_output_tokens']==59,'recovery_usage')
    need(not any((archive/(slot['slot']+'.dispatch.json')).exists() for slot,_ in rows[22:]),'recovery_undispatched')
    scores=score_revised(replies,[],audited=True); need(scores==summary['scores']==strict_json((archive/'scores.json').read_bytes()) and sum(r['label_correct'] is True for r in scores['rows'])==19,'recovery_score')
    pending=[rows[15],rows[21],*rows[22:]]
    need(len(pending)==28 and len({slot['slot'] for slot,_ in pending})==28 and all(slot['slot'] not in replies for slot,_ in pending),'recovery_exact_pending')
    return replies, {'generation_attempts':22,'metadata_attempts':2,'known_total_tokens':13025,'known_output_tokens':231},pending

def hydrogen_rows(rows):
    raw=(HERE/'causal-hydrogen-pins-v1.json').read_bytes(); need(sha(raw)==HYDROGEN_PINS_SHA,'hydrogen_pins')
    plan=strict_json(raw); need(plan['model']==HYDROGEN_MODEL and plan['source_pins_sha256']==CAUSAL_PINS_SHA and plan['cases_sha256']==CAUSAL_CASES_SHA and plan['diagnostic_only'] is True and len(rows)==len(plan['slots'])==10,'hydrogen_plan')
    archive=HERE/f'live-observation-{CAUSAL_RUN}'; manifest=(archive/'manifest.json').read_bytes(); need(sha(manifest)==CAUSAL_MANIFEST,'causal_manifest')
    m=strict_json(manifest); need(m['run_id']==CAUSAL_RUN and m['head']==CAUSAL_HEAD and {p.name for p in archive.iterdir()}==set(m['files'])|{'manifest.json'},'causal_archive')
    for name,digest in m['files'].items(): need(sha((archive/name).read_bytes())==digest,'causal_archive_drift')
    result=[]
    for (slot,body),pin in zip(rows,plan['slots']):
        need(body.count(b'"model":"gemini-3.5-flash-lite"')==1,'model_field')
        changed=body.replace(b'"model":"gemini-3.5-flash-lite"',b'"model":"gemini-4-hydrogen"')
        need(pin==dict(slot,base_wire_sha256=sha(body),wire_sha256=sha(changed),wire_bytes=len(changed)),'hydrogen_wire_pin')
        a=strict_json(body); b=strict_json(changed); need(a.pop('model')==MODEL and b.pop('model')==HYDROGEN_MODEL and a==b,'model_only_change');result.append((pin,changed))
    return result

def flash38_rows(rows):
    raw=(HERE/'causal-flash38-pins-v1.json').read_bytes(); need(sha(raw)==FLASH38_PINS_SHA,'flash38_pins')
    plan=strict_json(raw); need(plan['model']==FLASH38_MODEL and plan['source_pins_sha256']==CAUSAL_PINS_SHA and plan['cases_sha256']==CAUSAL_CASES_SHA and plan['diagnostic_only'] is True and len(rows)==len(plan['slots'])==10,'flash38_plan')
    archive=HERE/f'live-observation-{CAUSAL_RUN}'; manifest=(archive/'manifest.json').read_bytes(); need(sha(manifest)==CAUSAL_MANIFEST,'causal_manifest')
    m=strict_json(manifest); need(m['run_id']==CAUSAL_RUN and m['head']==CAUSAL_HEAD and {p.name for p in archive.iterdir()}==set(m['files'])|{'manifest.json'},'causal_archive')
    for name,digest in m['files'].items(): need(sha((archive/name).read_bytes())==digest,'causal_archive_drift')
    archive=HERE/f'live-observation-{HYDROGEN_RUN}'; manifest=(archive/'manifest.json').read_bytes(); need(sha(manifest)==HYDROGEN_MANIFEST,'hydrogen_manifest')
    m=strict_json(manifest); need(m['run_id']==HYDROGEN_RUN and m['head']==HYDROGEN_HEAD and {p.name for p in archive.iterdir()}==set(m['files'])|{'manifest.json'},'hydrogen_archive')
    for name,digest in m['files'].items(): need(sha((archive/name).read_bytes())==digest,'hydrogen_archive_drift')
    result=[]
    for (slot,body),pin in zip(rows,plan['slots']):
        need(body.count(b'"model":"gemini-3.5-flash-lite"')==1,'model_field')
        changed=body.replace(b'"model":"gemini-3.5-flash-lite"',b'"model":"gemini-3.8-flash"')
        need(pin==dict(slot,base_wire_sha256=sha(body),wire_sha256=sha(changed),wire_bytes=len(changed)),'flash38_wire_pin')
        a=strict_json(body); b=strict_json(changed); need(a.pop('model')==MODEL and b.pop('model')==FLASH38_MODEL and a==b,'model_only_change');result.append((pin,changed))
    return result

def flash36_rows(rows):
    raw=(HERE/'causal-flash36-pins-v1.json').read_bytes(); need(sha(raw)==FLASH36_PINS_SHA,'flash36_pins')
    plan=strict_json(raw); need(plan['model']==FLASH36_MODEL and plan['source_pins_sha256']==CAUSAL_PINS_SHA and plan['cases_sha256']==CAUSAL_CASES_SHA and plan['diagnostic_only'] is True and len(rows)==len(plan['slots'])==10,'flash36_plan')
    archive=HERE/f'live-observation-{CAUSAL_RUN}'; manifest=(archive/'manifest.json').read_bytes(); need(sha(manifest)==CAUSAL_MANIFEST,'causal_manifest')
    m=strict_json(manifest); need(m['run_id']==CAUSAL_RUN and m['head']==CAUSAL_HEAD and {p.name for p in archive.iterdir()}==set(m['files'])|{'manifest.json'},'causal_archive')
    for name,digest in m['files'].items(): need(sha((archive/name).read_bytes())==digest,'causal_archive_drift')
    archive=HERE/f'live-observation-{HYDROGEN_RUN}'; manifest=(archive/'manifest.json').read_bytes(); need(sha(manifest)==HYDROGEN_MANIFEST,'hydrogen_manifest')
    m=strict_json(manifest); need(m['run_id']==HYDROGEN_RUN and m['head']==HYDROGEN_HEAD and {p.name for p in archive.iterdir()}==set(m['files'])|{'manifest.json'},'hydrogen_archive')
    for name,digest in m['files'].items(): need(sha((archive/name).read_bytes())==digest,'hydrogen_archive_drift')
    for runid,head,digest in ((FLASH38_RUN,FLASH38_HEAD,FLASH38_MANIFEST),(GENERATE_RUN,GENERATE_HEAD,GENERATE_MANIFEST)):
        archive=HERE/f'live-observation-{runid}'; raw=(archive/'manifest.json').read_bytes(); need(sha(raw)==digest,'prior_manifest'); m=strict_json(raw)
        need(m['run_id']==runid and m['head']==head and {p.name for p in archive.iterdir()}==set(m['files'])|{'manifest.json'},'prior_archive')
        for name,pin in m['files'].items(): need(sha((archive/name).read_bytes())==pin,'prior_archive_drift')
    result=[]
    for (slot,body),pin in zip(rows,plan['slots']):
        need(body.count(b'"model":"gemini-3.5-flash-lite"')==1,'model_field')
        changed=body.replace(b'"model":"gemini-3.5-flash-lite"',b'"model":"gemini-3.6-flash"')
        need(pin==dict(slot,base_wire_sha256=sha(body),wire_sha256=sha(changed),wire_bytes=len(changed)),'flash36_wire_pin')
        a=strict_json(body); b=strict_json(changed); need(a.pop('model')==MODEL and b.pop('model')==FLASH36_MODEL and a==b,'model_only_change');result.append((pin,changed))
    return result

def run(out,wire,scorer,*,continuation=False,revised=False,expanded=False,complex=False,audited=False,audited_remainder=False,audited_recovery=False,causal=False,hydrogen=False,flash38=False,flash36=False):
    need((not flash36 or causal) and not (flash36 and (hydrogen or flash38)) and (not (hydrogen or flash38) or causal) and not (hydrogen and flash38) and sum((continuation,revised,expanded,complex,audited,causal))<=1 and (not (audited_remainder or audited_recovery) or audited) and not (audited_remainder and audited_recovery) and (revised or expanded or complex or audited or causal or scorer is not None),'exclusive_mode')
    rows=revised_pinned(wire,expanded=expanded,complex=complex,audited=audited,causal=causal) if (revised or expanded or complex or audited or causal) else pinned(wire); head=git('rev-parse','HEAD')
    prior_scores=archived_scores(expanded=expanded,complex=complex,audited=audited,causal=causal) if (revised or expanded or complex or audited or causal) else None
    previous, first = first_observation(rows) if continuation else audited_first_observation(rows) if audited_remainder else ({}, None)
    if continuation: rows=rows[11:]
    if audited_remainder: rows=rows[16:]
    if audited_recovery: previous,first,rows=audited_recovery_observations(rows)
    if hydrogen: rows=hydrogen_rows(rows)
    if flash38: rows=flash38_rows(rows)
    if flash36: rows=flash36_rows(rows)
    model=FLASH36_MODEL if flash36 else FLASH38_MODEL if flash38 else HYDROGEN_MODEL if hydrogen else MODEL
    interval=15 if hydrogen or flash38 or flash36 else INTERVAL
    need(not git('status','--porcelain','--untracked-files=no'),'dirty_checkout')
    need(not git('diff',RUNTIME,head,'--','crates/reasoning-harness-core/src','crates/reasoning-harness-providers/src','crates/reasoning-harness-cli/src','Cargo.toml','Cargo.lock'),'runtime_drift')
    history=strict_json(subprocess.check_output(['gh','api',f'repos/{REPO}/actions/workflows/google-quota-single-probe.yml/runs?branch=feat%2Fengine-080-semantic-maturity&event=workflow_dispatch&per_page=100'],timeout=30))
    current=admit(os.environ,head,history,continuation=continuation,revised=revised,expanded=expanded,complex=complex,audited=audited,audited_remainder=audited_remainder,audited_recovery=audited_recovery,causal=causal,hydrogen=hydrogen,flash38=flash38 or flash36,generate_probe=flash36,flash36=flash36)
    key=os.environ.pop('GEMINI_API_KEY',''); fingerprint=os.environ.pop('ENGINE620_GEMINI_KEY_SHA256','')
    need(key_matches(key,fingerprint),'credential_binding')
    out.mkdir(parents=True,exist_ok=False)
    write(out/'execution.json',{'run_id':current,'head':head,'model':model,'revision':None if hydrogen or flash38 or flash36 else REVISION,'wire_sha256':FLASH36_PINS_SHA if flash36 else FLASH38_PINS_SHA if flash38 else HYDROGEN_PINS_SHA if hydrogen else CAUSAL_PINS_SHA if causal else AUDITED_PINS_SHA if audited else COMPLEX_PINS_SHA if complex else EXPANDED_PINS_SHA if expanded else REVISED_PINS_SHA if revised else WIRE_SHA,'plan_sha256':FLASH36_PINS_SHA if flash36 else FLASH38_PINS_SHA if flash38 else HYDROGEN_PINS_SHA if hydrogen else CAUSAL_PINS_SHA if causal else AUDITED_PINS_SHA if audited else COMPLEX_PINS_SHA if complex else EXPANDED_PINS_SHA if expanded else REVISED_PINS_SHA if revised else PINS_SHA,'credential_binding':True,'max_attempts':len(rows)+1,'no_retry_or_fallback':True,'continuation_of':FIRST_RUN if continuation else AUDITED_REMAINDER_RUN if audited_recovery else AUDITED_RUN if audited_remainder else None,'revised_diagnostic':revised,'expanded_diagnostic':expanded,'complex_diagnostic':complex,'audited_diagnostic':audited,'audited_remainder':audited_remainder,'audited_recovery':audited_recovery,'causal_diagnostic':causal,'hydrogen_comparison':hydrogen,'flash38_comparison':flash38,'flash36_comparison':flash36,'explicit_replay_slots':['A-X04-sufficiency','A-X10-sufficiency'] if audited_recovery else []})
    start=time.monotonic(); last=start; attempted=metadata=total=output=0; replies=dict(previous); terminal=[]; reason=None; pending=None
    def send(slot,method,path,body):
        raw,events=exchange(key,method,path,body,lambda e:write(out/(slot+'.http.jsonl'),e,append=True),model=model,response_observer=lambda status,raw:preserve_http(out/(slot+'.http.jsonl'),status,raw,max_body=MAX_RESPONSE_BYTES))
        need([e['event'] for e in events]==['attempt_start','http_headers','http_response'] and len({e['call_id'] for e in events})==1,'http_evidence')
        preserve_success(out/(slot+'.raw.json'),raw)
        return strict_json(raw)
    try:
        metadata=1
        m=send('metadata','GET','/v1beta/models/'+model,None)
        need(m['name']=='models/'+model and (isinstance(m.get('version'),str) and bool(m['version']) if hydrogen or flash38 or flash36 else m['version']==REVISION),'model_revision')
        for slot,body in rows:
            delay=max(0,interval-(time.monotonic()-last));time.sleep(delay)
            need(time.monotonic()-last>=interval and time.monotonic()-start+305<=MAX_SECONDS,'deadline_or_pacing')
            need(attempted<len(rows) and total+len(body)+2048+(first['known_total_tokens']+(32000 if audited_recovery else 16000) if first else 0)<=MAX_TOTAL and output+CAP<=(len(rows)*CAP),'prospective_budget')
            pending=slot['slot']; write(out/(pending+'.dispatch.json'),{'slot':slot,'wire_sha256':sha(body)})
            attempted+=1;last=time.monotonic()
            data=send(pending,'POST','/v1beta/interactions',body)
            u,text,problem=parse_reply(data,slot['stage'],model=model);total+=u.total_tokens;output+=u.output_tokens
            need(total+(first['known_total_tokens']+(32000 if audited_recovery else 16000) if first else 0)<=MAX_TOTAL and output<=len(rows)*CAP,'observed_budget')
            if problem:
                preserve_model_problem(out/(pending+'.http.jsonl'),(out/(pending+'.raw.json')).read_bytes(),'invalid_model_output')
                need(action(Failure.MODEL_OUTPUT,u)==Action.CONTINUE,'failure_policy')
            else: replies[pending]=text
            item={'slot':pending,'state':'failed' if problem else 'parsed','reason':problem,'total_tokens':u.total_tokens,'input_tokens':data['usage']['total_input_tokens'],'output_tokens':u.output_tokens,'latency_ms':int((time.monotonic()-last)*1000)}
            write(out/(pending+'.terminal.json'),item);terminal.append(item);pending=None
            if flash36 and attempted==1 and problem: need(False,'first_probe_not_parseable')
            if slot['stage']=='qualification': time.sleep(3)
    except Exception as exc:
        reason=str(exc) if type(exc).__name__=='CheckpointError' and str(exc).replace('_','').isalnum() else type(exc).__name__
    if pending is not None:
        terminal.append({'slot':pending,'state':'failed','reason':'operational_or_accounting','usage_unknown':True})
    status='HOLD';scores=None
    try:
        if revised or expanded or complex or audited or causal:
            scores=score_revised(replies,prior_scores,expanded=expanded,complex=complex,audited=audited,causal=causal)
            complete=attempted==len(rows) and len(replies)==len(scores['rows']) and all(r['decision'] is not None for r in scores['rows'])
            if complete and reason is None: status='COMPLETE_DIAGNOSTIC' if all(r['label_correct'] is True for r in scores['rows']) else 'HOLD_QUALITY'
        else:
            scores=strict_json(subprocess.check_output([str(scorer)],input=json.dumps(replies).encode(),timeout=30))
            complete=attempted==MAX_SLOTS and len(replies)==MAX_SLOTS and all(r['old_relevant'] is not None and r['new_eligible'] is not None and r['sufficiency'] is not None for r in scores['rows'])
            if complete and reason is None: status='COMPLETE_DIAGNOSTIC' if all(r['new_eligible']==r['expected_eligible'] and r['sufficiency']==r['expected'] for r in scores['rows']) else 'HOLD_QUALITY'
        write(out/'scores.json',scores)
    except Exception: reason='scoring_failure'
    result={'status':status,'reason':reason,'metadata_attempts':metadata,'generation_attempts':attempted,'unattempted':len(rows)-attempted,'known_total_tokens':total,'known_output_tokens':output,'usage_may_be_incomplete':pending is not None,'slots':terminal,'scores':scores,'release_accepted':False}
    if first:
        result['integrated']={'generation_attempts':first['generation_attempts']+attempted,'metadata_attempts':first['metadata_attempts']+metadata,'parsed':len(replies),'unattempted':len(rows)-attempted,'known_total_tokens':first['known_total_tokens']+total,'known_output_tokens':first['known_output_tokens']+output,'usage_may_be_incomplete':True,'retained_failed_slot':'A-X04-sufficiency' if audited_remainder else 'S06-binding','status':'HOLD_INCOMPLETE' if audited_remainder else 'HOLD_UNPAIRED'}
    if audited_recovery:
        result['integrated'].pop('retained_failed_slot',None)
        result['integrated'].update({'historical_failed_slots':['A-X04-sufficiency','A-X10-sufficiency'],'unique_scored_cases':len(replies),'unscored_cases':48-len(replies),'status':'COMPLETE_DIAGNOSTIC_WITH_REPLAY' if status=='COMPLETE_DIAGNOSTIC' else status})
    write(out/'summary.json',result);print(json.dumps(result));return int(status!='COMPLETE_DIAGNOSTIC')

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--wire',type=Path,required=True);p.add_argument('--out',type=Path,required=True);p.add_argument('--scorer',type=Path);p.add_argument('--remainder',action='store_true');p.add_argument('--revised',action='store_true');p.add_argument('--expanded',action='store_true');p.add_argument('--complex',action='store_true');p.add_argument('--audited',action='store_true');p.add_argument('--audited-remainder',action='store_true');p.add_argument('--audited-recovery',action='store_true');p.add_argument('--causal',action='store_true');p.add_argument('--hydrogen',action='store_true');p.add_argument('--flash38',action='store_true');p.add_argument('--flash36',action='store_true');a=p.parse_args()
    try: raise SystemExit(run(a.out,a.wire,a.scorer,continuation=a.remainder,revised=a.revised,expanded=a.expanded,complex=a.complex,audited=a.audited or a.audited_remainder or a.audited_recovery,audited_remainder=a.audited_remainder,audited_recovery=a.audited_recovery,causal=a.causal or a.hydrogen or a.flash38 or a.flash36,hydrogen=a.hydrogen,flash38=a.flash38,flash36=a.flash36))
    except Exception: print('HOLD: exact CI admission failed; no retry');raise SystemExit(1)
