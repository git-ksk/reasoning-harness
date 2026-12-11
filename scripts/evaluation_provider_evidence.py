"""Shared evaluation-only provider evidence. Never retries or authorizes calls.

Untrusted error bodies can echo credentials, inputs or private reasoning.
Persist a digest, bounded structural metadata and allowlisted diagnostic
phrases, not arbitrary provider strings. Raw success fixtures remain separate.
"""
import hashlib
import http.client
import json
import os
import signal
import ssl
import time
from uuid import uuid4
from pathlib import Path

from evaluation_checkpoint import strict_json, need

MAX_BODY = 1048576
CODES = frozenset('json_validate_failed invalid_request_error invalid_request invalid_api_key authentication_error permission_denied rate_limit_exceeded insufficient_quota context_length_exceeded model_not_found invalid_json schema_validation_failed unsupported_value invalid_argument server_error internal_error service_unavailable tokens_per_day tokens_per_minute requests_per_day requests_per_minute UNAVAILABLE RESOURCE_EXHAUSTED INVALID_ARGUMENT PERMISSION_DENIED UNAUTHENTICATED NOT_FOUND INTERNAL DEADLINE_EXCEEDED FAILED_PRECONDITION'.split())
# Exact, known diagnostic fragments only; never copy the trailing arbitrary
# parameter value, prompt, generation, URL or other untrusted provider text.
PHRASES = (
    ('failed to validate json', 'json_validation'),
    ('json validation', 'json_validation'),
    ('failed_generation', 'json_validation'),
    ('json schema', 'schema'),
    ('response_format', 'schema'),
    ('schema', 'schema'),
    ('max_completion_tokens', 'token_limit'),
    ('maximum context length', 'token_limit'),
    ('context length', 'token_limit'),
    ('tokens per day', 'daily_quota'),
    ('requests per day', 'daily_quota'),
    ('tokens per minute', 'rate_limit'),
    ('requests per minute', 'rate_limit'),
    ('rate limit', 'rate_limit'),
    ('quota', 'quota'),
    ('invalid api key', 'credential'),
    ('permission denied', 'credential'),
    ('parameter', 'parameter'),
    ('unsupported', 'parameter'),
    ('token', 'token_limit'),
    ('service unavailable', 'provider_unavailable'),
    ('overloaded', 'provider_unavailable'),
    ('internal server error', 'provider_unavailable'),
)


def _write(path, data):
    with Path(path).open('xb') as f:
        f.write(data);f.flush();os.fsync(f.fileno())


def error_path(journal):
    p=Path(journal);need(p.name.endswith('.jsonl'),'journal_suffix')
    return p.with_name(p.name[:-6]+'.error.json')


def known_usage(data):
    if not isinstance(data,dict):return None
    for section,keys in (('usage',('prompt_tokens','completion_tokens','total_tokens')),('usage',('total_input_tokens','total_output_tokens','total_tokens')),('usageMetadata',('promptTokenCount','candidatesTokenCount','totalTokenCount'))):
        u=data.get(section)
        if not isinstance(u,dict):continue
        i,o,t=(u.get(k) for k in keys)
        if all(type(x) is int and x>=0 for x in (i,o,t)) and i+o<=t:
            return {'input_tokens':i,'output_tokens':o,'total_tokens':t}
    return None


def diagnostic(status,raw,*,reason=None,max_body=MAX_BODY):
    need(isinstance(raw,bytes),'response_bytes')
    truncated=len(raw)>max_body
    try:data=strict_json(raw) if not truncated else None
    except ValueError:data=None
    error=data.get('error',{}) if isinstance(data,dict) else {}
    if not isinstance(error,dict):error={}
    def safe_code(v):
        if type(v) is int and 0<=v<=999:return v
        return v if isinstance(v,str) and v in CODES else None
    message=error.get('message');message=message if isinstance(message,str) else ''
    lower=message.lower();matches=[(phrase,category) for phrase,category in PHRASES if phrase in lower]
    code=safe_code(error.get('code'));typ=safe_code(error.get('type'));state=safe_code(error.get('status'))
    if truncated:category='response_size'
    elif status in (401,403):category='credential'
    elif status==402:category='billing'
    elif status==429:category='daily_quota' if any(c=='daily_quota' for _,c in matches) else 'rate_limit_or_quota'
    elif status>=500:category='provider_unavailable'
    elif status==200:category=reason or 'invalid_output'
    elif code=='json_validate_failed' or any(c=='json_validation' for _,c in matches):category='json_validation'
    elif matches:category=matches[0][1]
    elif code in ('context_length_exceeded','tokens_per_day','tokens_per_minute'):category='token_limit'
    else:category='http_error'
    usage=known_usage(data)
    return {'schema_version':1,'http_status':status,'category':category,'body_bytes_captured':len(raw),'body_sha256':hashlib.sha256(raw).hexdigest(),'body_truncated':truncated,'json_valid':isinstance(data,dict),'error':{'code':code,'type':typ,'status':state,'message_diagnostic_fragments':[p for p,_ in matches],'message_sha256':hashlib.sha256(message.encode('utf-8',errors='surrogatepass')).hexdigest() if message else None,'message_omitted':bool(message),'failed_generation_present':'failed_generation' in error},'usage':usage,'usage_unknown':usage is None,'physical_attempts':1}


def preserve_error(journal,status,raw,*,reason=None,max_body=MAX_BODY):
    data=diagnostic(status,raw,reason=reason,max_body=max_body)
    _write(error_path(journal),(json.dumps(data,ensure_ascii=False,separators=(',',':'))+'\n').encode())
    return data


def preserve_http(journal,status,raw,*,max_body=MAX_BODY):
    """Must execute before any status, size, quota or parser gate."""
    if status!=200 or len(raw)>max_body:preserve_error(journal,status,raw,max_body=max_body)


def preserve_success(path,raw):
    """Save success fixtures; invalid envelopes get only safe diagnostics."""
    path=Path(path);need(path.name.endswith('raw.json'),'raw_suffix')
    journal=path.with_name(path.name[:-8]+'http.jsonl')
    try:
        data=strict_json(raw);need(isinstance(data,dict) and 'error' not in data,'invalid_response_envelope')
    except ValueError:
        preserve_error(journal,200,raw,reason='invalid_response_envelope');raise
    need(len(raw)<=MAX_BODY,'response_size');_write(path,raw)


def preserve_model_problem(journal,raw,reason):
    """Preserve a safe diagnostic for invalid HTTP-200 model output."""
    if not error_path(journal).exists():preserve_error(journal,200,raw,reason=reason)


def failure_record(path,reason):
    """Distinguish a guard before dispatch from an attempted/unknown call."""
    journal=path/'http.jsonl';events=[]
    if journal.exists():events=[strict_json(l) for l in journal.read_bytes().splitlines()]
    attempted=any(e.get('event')=='attempt_start' for e in events)
    status=next((e.get('status_code') for e in reversed(events) if 'status_code' in e),None)
    err=error_path(journal);normalized=path/'normalized.json';raw_path=path/'raw.json'
    if attempted and status==200 and raw_path.exists() and not err.exists():
        preserve_error(journal,status,raw_path.read_bytes(),reason=reason)
    evidence=strict_json(err.read_bytes()) if err.exists() else None
    usage=evidence.get('usage') if evidence else None
    if normalized.exists():
        u=strict_json(normalized.read_bytes()).get('usage')
        if isinstance(u,dict):
            usage=known_usage({'usage':{'total_input_tokens':u.get('input_tokens'),'total_output_tokens':u.get('output_tokens'),'total_tokens':u.get('total_tokens')}}) or usage
    return {'reason':reason,'physical_attempts':int(attempted),'state':'attempted_failed' if attempted else 'undispatched','usage_unknown':attempted and usage is None,'usage':usage,'http_status':status,'error_evidence':err.name if evidence else None,'category':evidence.get('category') if evidence else reason}


GROQ_RATE_KEYS=('x-ratelimit-limit-requests','x-ratelimit-limit-tokens','x-ratelimit-remaining-requests','x-ratelimit-remaining-tokens')
GROQ_RESET='x-ratelimit-reset-tokens'
GROQ_MODEL='openai/gpt-oss-120b'


def groq_exchange(key,body,journal,*,include_reset=False):
    """Single fixed-endpoint TLS exchange; keep status and evidence before gates."""
    need(isinstance(body,bytes) and 0<len(body)<=16000,'wire_size')
    conn=http.client.HTTPSConnection('api.groq.com',443,timeout=60,context=ssl.create_default_context());start=time.monotonic();cid=uuid4().hex
    def event(kind,**fields):
        data=dict(event=kind,call_id=cid,model=GROQ_MODEL,attempt=1,elapsed_ms=int((time.monotonic()-start)*1000),**fields)
        with Path(journal).open('ab') as f:
            f.write((json.dumps(data,separators=(',',':'),ensure_ascii=False)+'\n').encode());f.flush();os.fsync(f.fileno())
    def alarm(*_):raise TimeoutError('deadline')
    old=signal.signal(signal.SIGALRM,alarm);signal.alarm(65)
    try:
        event('attempt_start');conn.request('POST','/openai/v1/chat/completions',body=body,headers={'Authorization':'Bearer '+key,'Content-Type':'application/json','Accept':'application/json'});r=conn.getresponse();keys=(*GROQ_RATE_KEYS,GROQ_RESET) if include_reset else GROQ_RATE_KEYS
        h={k:r.getheader(k) for k in keys};event('http_headers',status_code=r.status,rate_headers=h);raw=r.read(MAX_BODY+1);event('http_response',status_code=r.status,body_bytes=len(raw));preserve_http(journal,r.status,raw);need(len(raw)<=MAX_BODY,'size');return r.status,raw,h,int((time.monotonic()-start)*1000)
    finally:signal.alarm(0);signal.signal(signal.SIGALRM,old);conn.close()
