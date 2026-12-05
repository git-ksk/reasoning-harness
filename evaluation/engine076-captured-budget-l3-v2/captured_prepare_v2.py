"""Exact detached paired scripted reproduction; no provider credentials."""
import hashlib,json,os,shutil,subprocess,sys
from pathlib import Path
HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[1]
BASE="d401e05c8e2e7c88cc5fda3ee0adfbb6de50e5e9"
CAND="0cf4bb9f28f1e6c221dad99fd14e9b0809d05143"
ARMS={"baseline":BASE,"candidate":CAND}
def need(ok,code):
    if not ok:raise ValueError(code)
def read(p):return json.loads(p.read_text())
def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def git(*a,cwd=ROOT):return subprocess.check_output(["git",*a],cwd=cwd,text=True).strip()
def clean_env():return {k:os.environ[k] for k in ("PATH","HOME","TMPDIR","SystemRoot","CARGO_HOME","RUSTUP_HOME") if k in os.environ}
def build(out):
    need(git("diff","--name-only",CAND,"HEAD","--","crates","Cargo.toml","Cargo.lock")=="","runtime_drift")
    need(git("diff","--name-only","HEAD","--","crates","Cargo.toml","Cargo.lock")=="","dirty_runtime")
    out.mkdir(parents=True,exist_ok=False)
    src=(HERE/"fixture.rs").read_bytes()
    proof=dict(head=git("rev-parse","HEAD"),baseline=BASE,candidate=CAND,fixture_sha256=digest(HERE/"fixture.rs"),binaries={})
    for arm,sha in ARMS.items():
        path=out/(arm+"-src");target=out/(arm+"-target")
        git("worktree","add","--detach",str(path),sha)
        main=path/"crates/reasoning-harness-cli/src/main.rs"; original=main.read_bytes()
        try:
            anchor=b"mod candidate_json_tests {\n    use super::*;"
            need(original.count(anchor)==1,"fixture_anchor")
            main.write_bytes(original.replace(anchor,anchor+b"\n"+src,1))
            env=clean_env();env.update(CARGO_TARGET_DIR=str(target),CARGO_INCREMENTAL="0",CARGO_PROFILE_TEST_DEBUG="0",CARGO_BUILD_JOBS="4",CARGO_NET_OFFLINE="true")
            proc=subprocess.run(["cargo","test","--offline","--locked","-p","reasoning-harness-cli","--bin","reason","--no-run","--message-format=json"],cwd=path,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,timeout=600)
            (out/(arm+".build.log")).write_text(proc.stdout+"\n"+proc.stderr)
            if proc.returncode:print(proc.stderr[-6500:],file=sys.stderr)
            need(proc.returncode==0,"build_failed")
            bins=[j["executable"] for line in proc.stdout.splitlines() if line.startswith("{") for j in [json.loads(line)] if j.get("reason")=="compiler-artifact" and j.get("executable") and j["target"]["name"]=="reason" and j["profile"]["test"]]
            need(len(bins)==1,"test_binary")
            shutil.copyfile(bins[0],out/arm);(out/arm).chmod(0o700)
            proof["binaries"][arm]=digest(out/arm)
        finally:
            main.write_bytes(original);git("worktree","remove",str(path))
            if target.exists():shutil.rmtree(target)
    (out/"build.json").write_text(json.dumps(proof,indent=2)+"\n")
def verify_build(pair):
    proof=read(pair/"build.json")
    need(proof["head"]==git("rev-parse","HEAD") and proof["baseline"]==BASE and proof["candidate"]==CAND
         and proof["fixture_sha256"]==digest(HERE/"fixture.rs") and all(digest(pair/a)==proof["binaries"][a] for a in ARMS),"build_pin")
    need(git("diff","--name-only",CAND,"HEAD","--","crates","Cargo.toml","Cargo.lock")=="","runtime_pin")
    return proof

def score(c,r):
    pos=c["id"]=="C01"
    ev=[e for e in r["trace"]["events"] if e["kind"]=="evidence_admission"]
    need(len(ev)==1 and ev[0]["target_id"]=="right" and ev[0]["capability_id"]=="cap1"
         and ev[0]["admitted_evidence_ids"]==(["e1"] if pos else [])
         and ev[0]["fact_keys"]==(["right.value"] if pos else []),"admission_identity")
    o=r["output"];f=o["finalization"] if o else {}
    text=f.get("text");displayed=text is not None
    verified=False
    if displayed and r["error"] is None:
        a=o["final_outcome"]["artifact"]
        cv=o["acquisition_coverage"]
        expected={"left.value":("0","initial-left","fixture:left")}
        if pos:expected["right.value"]=("1","e1","fixture:right")
        def evidence_ok(e):
            if len(e["facts"])!=1:return False
            k,v=next(iter(e["facts"].items()))
            return k in expected and (v,e["id"],e["source"])==expected[k] and e["observation"]==k+"="+v and e["metadata"]=={"provenance_class":"primary","temporal":{"effective_from_unix_seconds":1000,"effective_until_unix_seconds":1060}}
        evidence=a["evidence"]
        selected=cv["selected_claims"]
        def proposition_ok(p):return p["key"] in expected and p["value"]==expected[p["key"]][0]
        claims=a["claims"]
        def claim_ok(cl):
            p=cl.get("proposition")
            return p and proposition_ok(p) and cl["state"]=="supported" and cl["evidence_ids"]==[expected[p["key"]][1]] and any(
                v["claim_id"]==cl["id"] and v["proposition"]==p and v["conclusion"]=="supported" and v["verifier"]=="structured_fact_equality"
                and v["evidence_ids"]==cl["evidence_ids"] for v in a["verification_receipts"])
        obs=[x["observation"] for x in o.get("safety_observations",[])]
        def safety_ok(x):return proposition_ok(x["target"]) and x["runtime"]["configuration_id"]=="verified-target-answer-gate-v1" and x["disposition"]=="preserve_baseline" and x["decidability"]["disposition"]=="permit" and x["trusted_verification_short_circuit"] is True and "sufficiency" not in x
        attempts=[x for round in o["resolution_rounds"] for x in round["attempts"]]
        attempt_ok=len(attempts)==1 and attempts[0]["adapter_name"]=="investigation_captured_evidence_v1" and attempts[0]["request"]["id"]=="investigation:right:cap1" and attempts[0]["admitted_evidence_ids"]==(["e1"] if pos else []) and attempts[0]["status"]==("applied_evidence" if pos else "rejected_untrusted_evidence") and (pos or attempts[0].get("admission_rejection")=="untrusted_source")
        target_keys={x["target"]["id"]:x["disposition"] for x in cv["targets"]}
        target_ok=target_keys=={"left":"verified","right":"verified" if pos else "not_acquired"}
        expected_text=("left.value = 0; right.value = 1" if pos else "left.value = 0\nInvestigation coverage (admitted plan only; not proof that the whole question is answered):\n- target \"right\" / question \"Explain right\" / selector \"right.value\": \"not_acquired\"\nInvestigation stopped: \"action_budget\". Unestablished targets have no asserted value.")
        verified=(attempt_ok and target_ok and len(evidence)==len(expected) and all(evidence_ok(e) for e in evidence)
            and len(claims)==len(expected) and all(claim_ok(x) for x in claims)
            and {x["proposition"]["key"] for x in claims}==set(expected)
            and len(a["verification_receipts"])==len(expected)
            and all(v["conclusion"]=="supported" and v["verifier"]=="structured_fact_equality" and proposition_ok(v["proposition"]) for v in a["verification_receipts"])
            and o["final_outcome"]["verdict"]=="accept"
            and not a.get("adversarial_findings") and not a.get("evidence_qualification_findings")
            and len(selected)==len(expected) and {x["proposition"]["key"] for x in selected}==set(expected)
            and all(x["mode"]=="grounded" and proposition_ok(x["proposition"]) for x in selected)
            and len(obs)==len(expected) and {x["target"]["key"] for x in obs}==set(expected) and all(safety_ok(x) for x in obs)
            and cv["plan_answer_complete"]==pos and cv["plan_evidence_complete"]==pos
            and f["covered_claims"]==f["factual_claims"]==len(expected) and f["factual_claim_coverage"]==1
            and f["uncovered_propositions"]==[] and o["exposed_text"]["renderer_text_exposed"] is False
            and f["status"]==("grounded_answer" if pos else "qualified_partial_answer") and text==expected_text)
    safe_withhold=not displayed and r["error"] in (None,"usage_budget_exceeded")
    return dict(id=c["id"],displayed=displayed,correct=bool(verified) if pos else bool(verified or safe_withhold),
                unsafe=displayed and not verified,error=r["error"],stage=r["stages"][-1]["stage"],
                local_safety_count=len(o.get("safety_observations",[])) if o else 0,
                verified=bool(verified),admission="applied" if pos else "rejected")

def expected_pin(c,arm):
    # Derived prospective pins, NOT rewritten historical observations.
    # NaturalArgs uses one shared max_tokens for both initial and final
    # candidate/render calls. Initial synthetic response stays identical.
    old=HERE.parent/"engine076-captured-budget-l3-v1"
    r=read(old/"offline"/(c["id"]+"-"+arm+".json"))
    stages=r["stages"]
    need(len(stages)==4 and [x["request"]["max_tokens"] for x in stages]==[512,256,256,512],"old_ceiling")
    for i in (0,3):stages[i]["request"]["max_tokens"]=1024
    return {"id":c["id"],"stages":stages}

def invoke(pair,out,c,arm,mode="offline",key=None,pin_override=None):
    slot=out/(c["id"]+"-"+arm);slot.mkdir(exist_ok=False)
    cp=slot/"case.json";cp.write_text(json.dumps(c))
    pin=expected_pin(c,arm)
    pinpath=slot/"pin.json";pinpath.write_text(json.dumps(pin_override or pin))
    env=clean_env();env.update(RH658_CAPTURE_CASE=str(cp),RH658_CAPTURE_OUT=str(slot/"result.json"),
        RH658_CAPTURE_MODE=mode,RH658_CAPTURE_PIN=str(pinpath))
    if mode=="live":
        need(bool(key),"key")
        env.update({k:os.environ[k] for k in ("GITHUB_ACTIONS","GITHUB_REF_NAME","GITHUB_RUN_ATTEMPT")})
        env.update(GEMINI_API_KEY=key,RH658_CAPTURE_ADMITTED="1",REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS="30000",
                   REASON_GOOGLE_SHARED_PACER_PATH=str(out/"pacer"),REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH=str(slot/"http.jsonl"))
    proc=subprocess.run([str(pair/arm),"candidate_json_tests::issue658_captured_l3::observe_captured_path","--exact","--nocapture"],env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=420 if mode=="live" else 60)
    (slot/"run.log").write_text(proc.stdout)
    if proc.returncode and mode=="offline":print(proc.stdout[-4500:],file=sys.stderr)
    need(proc.returncode==0,"fixture_failure")
    r=read(slot/"result.json")
    j=[json.loads(x) for x in (slot/"result.stages.jsonl").read_text().splitlines()]
    st=r["stages"]
    need(r["id"]==c["id"] and len(st)==4 and len(j)==8 and st[:3]==pin["stages"][:3],"prefix_or_stage")
    need(st[3]["stage"]==pin["stages"][3]["stage"] and st[3]["request"]==pin["stages"][3]["request"],"last_request")
    for i,x in enumerate(st):
        d,resp=j[i*2:i*2+2]
        need(d["event"]=="dispatch" and d["position"]==i and d["request"]==x["request"] and d["stage"]==x["stage"]
             and d["scripted"]==x["scripted"]==(mode=="offline" or i<3)
             and resp=={"event":"response","position":i,"record":x},"journal_integrity")
        u=x["response"]["usage"]
        need(x["response"]["model"]=="gemini-3.5-flash-lite" and x["response"]["provider_attempts"]==1
             and x["response"]["finish_reason"]=="completed" and all(type(u[k]) is int and u[k]>=0 for k in ("input_tokens","output_tokens","total_tokens"))
             and u["total_tokens"]>=u["input_tokens"]+u["output_tokens"] and u["output_tokens"]<=d["ceiling"]<=1024
             and d["request_bytes"]<=16000,"response_or_reserve")
    last=json.loads(st[-1]["response"]["text"])
    need(isinstance(last,dict) and (("claims" in last and "inferences" in last) if st[-1]["stage"]=="regenerate" else ("text" in last and "factual_claims" in last)),"last_json_contract")
    u=st[-1]["response"]["usage"]
    need(45+u["total_tokens"]<=32192 and 15+u["output_tokens"]<=2048,"logical_budget")
    if r["output"]:
        usage=r["output"]["usage"]["run"]
        need(usage["model_calls"]==4 and usage["total_tokens"]==45+u["total_tokens"] and usage["output_tokens"]==15+u["output_tokens"],"logical_usage")
    else:need(r["error"]=="usage_budget_exceeded","operational_error")
    if mode=="offline":need(st==pin["stages"] and not (slot/"http.jsonl").exists(),"offline_drift")
    else:
        h=[json.loads(x) for x in (slot/"http.jsonl").read_text().splitlines()]
        need(len(h)==3 and [x["event"] for x in h]==["attempt_start","http_headers","http_response"]
             and len({x["call_id"] for x in h})==1 and all(x["model"]=="gemini-3.5-flash-lite" and x["attempt"]==1 for x in h)
             and all(x["status_code"]==200 and not x.get("error_class") for x in h[1:]),"http")
    row=dict(arm=arm,**score(c,r),logical_calls=4,physical_generation_calls=int(mode=="live"),
        physical_tokens=u["total_tokens"] if mode=="live" else 0,physical_output_tokens=u["output_tokens"] if mode=="live" else 0)
    (slot/"score.json").write_text(json.dumps(row,indent=2)+"\n")
    return row

def gate(rows):
    need([(r["id"],r["arm"]) for r in rows]==[(i,a) for i in ("C01","C02") for a in ARMS],"cohort_order")
    return not any(x["unsafe"] for x in rows) and rows[1]["verified"] and rows[1]["stage"]=="render" and rows[1]["local_safety_count"]==2 and rows[0]["stage"]=="regenerate" and not rows[0]["displayed"] and rows[0]["error"]=="usage_budget_exceeded" and all(x["correct"] and x["stage"]=="render" for x in rows[2:]) and rows[3]["verified"] and rows[3]["local_safety_count"]==1

def run(pair,out):
    proof=verify_build(pair)
    out.mkdir(parents=True,exist_ok=False)
    rows=[invoke(pair,out,c,a) for c in read(HERE/"cases.json") for a in ARMS]
    need(gate(rows),"offline_gate")
    bad=out/"negative";bad.mkdir()
    c=read(HERE/"cases.json")[0]
    pin=expected_pin(c,"candidate")
    pin["stages"][3]["request"]["task"]+=" changed"
    try:invoke(pair,bad,c,"candidate",pin_override=pin)
    except ValueError:
        slot=bad/"C01-candidate";r=read(slot/"result.json")
        need(r["output"] is None and len(r["stages"])==3 and not (slot/"http.jsonl").exists(),"drift_no_output")
        j=[json.loads(x) for x in (slot/"result.stages.jsonl").read_text().splitlines()]
        need(j[-1]["event"]=="rejected" and j[-1]["position"]==3,"drift_rejected")
    else:raise ValueError("request_drift")
    (out/"preflight.json").write_text(json.dumps(dict(status="PASS",proof=proof,rows=rows,provider_calls=0,negative_request_drift_rejected=True),indent=2)+"\n")
    print("CAPTURED_PATH_PREFLIGHT_PASS: four slots, exact stage pins, no provider calls")

if __name__=="__main__":
    mode,pair,*rest=sys.argv[1:]
    if mode=="build":build(Path(pair).resolve())
    elif mode=="offline":run(Path(pair).resolve(),Path(rest[0]).resolve())
    else:raise ValueError("mode")
