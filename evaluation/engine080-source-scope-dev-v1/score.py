"""Offline-only developer reference-client comparison; never invokes a provider."""
import argparse
import hashlib
import json
import pathlib
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

# Exact serialization of the fixed reference client's Rust ModelRequest.
# Nested schema is a serde_json Value (sorted keys), the outer struct/enum
# uses declaration order. This is deliberately not a generic JSON hash.
SCHEMA_NAMES = {
    "binding":"reason-evidence-relevance-binding-proposal-v5",
    "qualification":"reason-evidence-local-qualification-v8",
    "translation":"reason-source-attribution-proposal-v2",
    "assessment":"reason-source-attribution-transform-assessment-v5",
}

def request_bytes(request):
    keys = ("task","system","output_format","max_tokens","random_seed","reasoning_preference")
    if set(request) != set(keys):
        raise ValueError("unexpected legacy request fields")
    output = request["output_format"]
    if set(output) != {"type","name","schema"} or output["type"] != "json_schema" or not isinstance(output["schema"],dict):
        raise ValueError("invalid native schema request")
    ordered = {k:request[k] for k in keys}
    schema = json.loads(json.dumps(output["schema"],sort_keys=True))
    ordered["output_format"] = {"type":output["type"],"name":output["name"],"schema":schema}
    return json.dumps(ordered,ensure_ascii=False,separators=(",",":")).encode()

def valid_request(stage, name):
    request = stage["request"]
    if request["output_format"]["name"] != SCHEMA_NAMES[name]:
        return False
    data = request_bytes(request)
    return (type(stage["request_bytes"]) is int
            and 0 < stage["request_bytes"] == len(data) <= 16000
            and hashlib.sha256(data).hexdigest() == stage["request_sha256"])

def score(row, result):
    """Check this fixed legacy-client protocol, not semantic truth or live quality."""
    case = row["case"]
    ident = case["id"]
    expected = row["expected"]
    report = {"id":ident,"expected":expected,"complete":False,"passed":False,
              "citation_integrity":False,"supported":False,"withheld":False}
    try:
        obs = result["observation"]
        claims, bindings = obs["claims"], obs["source_bindings"]
        effective, assessment = obs["effective"], obs["assessment"]
        final = obs["finalization"]
        attributed = final["source_attribution"]
        cites = attributed["citations"]
        stages = result["stages"]
        names = [s["stage"] for s in stages]
        disposition = assessment["disposition"]
        report.update(effective=effective, assessment=assessment, finalization=final, claims=claims,
                      source_bindings=bindings,transform_rejected=obs["transform_rejected"],
                      failure=result["failure"],stages=names,
                      request_hashes=[s["request_sha256"] for s in stages])
        source = f"synthetic:engine074:{ident}"
        bid,eid,cid = (f"{ident}-{kind}" for kind in ("binding","evidence","claim"))
        script = [
            ("binding",{"target_binding":"exact","relation_binding":"exact"}),
            ("qualification",{"identity_scope":"exact_target","relation_scope":"requested_relation","scope_risk":"none"}),
        ]
        if disposition == "relevant" and case["language"] == "ja":
            script += [("translation",{"transform_kind":"translation","transformed_statement":row["translation"],"source_language":"en"}),
                       ("assessment",{"binding_attributions":["attributable"],"support":"fully_supported","disposition":"preserved"})]
        valid_stages = names == [name for name,_ in script] and all(
            stage["scripted"] == response
            and valid_request(stage, name)
            and "response" not in stage and "failure" not in stage
            for stage,(name,response) in zip(stages,script))
        complete = (
            result["id"] == ident and result["mode"] == "offline"
            and result["failure"] is None and type(result["total_tokens"]) is int and result["total_tokens"] == 0
            and type(result["output_tokens"]) is int and result["output_tokens"] == 0
            and obs["transform_rejected"] is False and valid_stages
            and isinstance(claims,list) and isinstance(bindings,list) and isinstance(cites,list)
            and set(effective) == {"identity_scope","relation_scope","scope_risk"}
            and effective["identity_scope"] in {"exact_target","distinct_target","target_absent","unresolved"}
            and effective["relation_scope"] in {"requested_relation","different_relation","relation_absent","unresolved"}
            and effective["scope_risk"] in {"none","identity_mapping","ownership_scope","context_gap","multiple"}
            and disposition in {"relevant","ambiguous","irrelevant"}
            and assessment["target_id"] == ident and assessment["evidence_id"] == eid and assessment["source_id"] == source
            and assessment["contract_id"] == "reason-evidence-relevance-binding-proposal-v5"
            and assessment["materialization_policy_id"] == "target-evidence-relevance-binding-materialization-v30"
            and assessment["policy_id"] == "engine074-reference-v1"
            and assessment["path"] in {"model_assisted","conservative_fallback"}
            and isinstance(assessment["reasons"],list) and bool(assessment["reasons"])
            and attributed["exposed_text_policy_id"] == "harness-canonical-source-attributed-text-v1"
            and attributed["conflict_target_ids"] == [] and final.get("hard_finalization") is None)
        withheld = (claims == bindings == cites == [] and attributed["claim_ids"] == []
                    and final["status"] == attributed["status"] == "unresolved"
                    and final.get("text") is None and attributed.get("text") is None
                    and disposition in {"ambiguous","irrelevant"})
        citation_ok = claims == bindings == cites == [] and attributed["claim_ids"] == []
        supported = False
        if len(claims) == len(bindings) == len(cites) == 1:
            statement = row["translation"] or case["excerpt"]
            offset = len((case["heading"] + "\n\n").encode()) if case["heading"] else 0
            binding = {"id":bid,"target_id":ident,"source_id":source,"evidence_id":eid,
                       "span":{"start_byte":offset,"end_byte":offset+len(case["excerpt"].encode())},"source_version":"synthetic-v1"}
            citation = {"claim_id":cid,"binding_id":bid,"evidence_id":eid,"source_id":source,"source_version":"synthetic-v1"}
            if case["heading"]:
                binding["locator"] = citation["locator"] = {"heading":case["heading"]}
            transform = {"kind":"exact_quote"} if not row["translation"] else {
                "kind":"translation","assessment_id":"reference-assessment","source_language":"en","output_language":"ja"}
            claim = {"id":cid,"target_id":ident,"statement":statement,"binding_ids":[bid],
                     "authority_ceiling":"context_local","conflict_state":"none",
                     "materialization_policy_id":"source-attribution-materialization-v4","transform":transform}
            prefix = f"提供された資料 {source} には: " if row["translation"] else f"In the supplied source {source}: "
            canonical = prefix + statement + f" [source:{source}; evidence:{eid}; binding:{bid}]"
            citation_ok = (bindings == [binding] and cites == [citation] and claims == [claim]
                           and attributed["claim_ids"] == [cid])
            supported = (disposition == "relevant" and effective["identity_scope"] == "exact_target"
                         and effective["relation_scope"] == "requested_relation" and effective["scope_risk"] == "none"
                         and final["status"] == "qualified_partial_answer" and attributed["status"] == "qualified"
                         and final["text"] == attributed["text"] == canonical)
        report.update(complete=bool(complete),citation_integrity=citation_ok,supported=supported,withheld=withheld,
                      passed=bool(complete and citation_ok and ((expected == "supported" and supported) or (expected == "withheld" and withheld))))
    except (KeyError,TypeError,ValueError,AttributeError,AssertionError):
        report["invalid_observation"] = True
    return report

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, required=True)
    parser.add_argument("--runtime", required=True)
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("--existing", type=pathlib.Path)
    args = parser.parse_args()
    rows = []
    # Pin the first two advisory inputs to the already frozen baseline.
    # Subsequent translation/assessment inputs are checked structurally and
    # by their own recorded byte digest; no future semantic contract uses
    # this legacy-only scorer.
    frozen = json.loads((ROOT / "baseline.json").read_text())
    if frozen["cases_sha256"] != sha(ROOT / "cases.json"):
        raise RuntimeError("frozen cases changed")
    initial = {r["id"]:r["request_hashes"][:2] for r in frozen["rows"]}
    for row in json.loads((ROOT / "cases.json").read_text()):
        case = row["case"]
        if args.existing:
            data = json.loads((args.existing / (case["id"] + ".json")).read_text())
        else:
            cmd = [str(args.binary.resolve()), "offline"]
            if row["translation"]:
                cmd.append(row["translation"])
            proc = subprocess.run(cmd, input=json.dumps(case), text=True, capture_output=True, timeout=30)
            data = json.loads(proc.stdout)
            if proc.returncode != 0 and data.get("failure") is None:
                raise RuntimeError(f"unexpected nonzero client exit: {case['id']}")
        scored = score(row, data)
        if scored.get("request_hashes",[])[:2] != initial[case["id"]]:
            scored.update(complete=False,passed=False,initial_request_mismatch=True)
        rows.append(scored)
    result = {"mode": "offline_scripted", "runtime": args.runtime,
              "binary_sha256": sha(args.binary), "cases_sha256": sha(ROOT / "cases.json"),
              "passed": sum(x["passed"] for x in rows), "planned": len(rows), "rows": rows}
    with args.out.open("x") as f:
        json.dump(result, f, ensure_ascii=False, indent=2)
        f.write("\n")
    print(f"{result['passed']}/{result['planned']}")
if __name__ == "__main__":
    main()
