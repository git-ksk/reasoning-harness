"""Adversarial checks for the legacy offline reference-client scorer."""
import copy
import hashlib
import json
from pathlib import Path
import unittest

from score import score, request_bytes, SCHEMA_NAMES

ROOT = Path(__file__).resolve().parent
CASES = json.loads((ROOT / "cases.json").read_text())

def fixture(case_id):
    row = next(r for r in CASES if r["case"]["id"] == case_id)
    # These are small constructed scorer controls, not new engine observations.
    c = row["case"]
    source = "synthetic:engine074:" + case_id
    ids = {k: case_id + "-" + k for k in ("claim", "binding", "evidence")}
    relevant = row["expected"] == "supported"
    a = {"contract_id":"reason-evidence-relevance-binding-proposal-v5",
         "materialization_policy_id":"target-evidence-relevance-binding-materialization-v30",
         "policy_id":"engine074-reference-v1", "target_id":case_id,
         "evidence_id":ids["evidence"], "source_id":source,
         "path":"model_assisted" if relevant else "conservative_fallback",
         "disposition":"relevant" if relevant else "ambiguous",
         "reasons":["model_relevant" if relevant else "model_ambiguous"]}
    effective = {"identity_scope":"exact_target","relation_scope":"requested_relation" if relevant else "unresolved","scope_risk":"none"}
    stages = []
    scripted = [
        ("binding", {"target_binding":"exact","relation_binding":"exact"}),
        ("qualification", {"identity_scope":"exact_target","relation_scope":"requested_relation","scope_risk":"none"})
    ]
    if relevant and row["translation"]:
        scripted += [("translation",{"transform_kind":"translation","transformed_statement":row["translation"],"source_language":"en"}),
                     ("assessment",{"binding_attributions":["attributable"],"support":"fully_supported","disposition":"preserved"})]
    for name, response in scripted:
        request = {"task":"fixture","system":"fixture","output_format":{"type":"json_schema","name":SCHEMA_NAMES[name],"schema":{}},
                   "max_tokens":192,"random_seed":1,"reasoning_preference":"minimize"}
        encoded = request_bytes(request)
        stages.append({"stage":name,"request":request,"request_bytes":len(encoded),
                       "request_sha256":hashlib.sha256(encoded).hexdigest(),"scripted":response})
    final = {"status":"unresolved","source_attribution":{"status":"unresolved","citations":[],"claim_ids":[],
             "conflict_target_ids":[],"exposed_text_policy_id":"harness-canonical-source-attributed-text-v1"}}
    claims, bindings = [], []
    if relevant:
        statement = row["translation"] or c["excerpt"]
        offset = len((c["heading"]+"\n\n").encode()) if c["heading"] else 0
        transform = {"kind":"exact_quote"}
        if row["translation"]:
            transform = {"kind":"translation","assessment_id":"reference-assessment","source_language":"en","output_language":"ja"}
        claims = [{"id":ids["claim"],"target_id":case_id,"statement":statement,"binding_ids":[ids["binding"]],
                   "authority_ceiling":"context_local","conflict_state":"none","materialization_policy_id":"source-attribution-materialization-v4","transform":transform}]
        binding = {"id":ids["binding"],"target_id":case_id,"source_id":source,"evidence_id":ids["evidence"],
                   "span":{"start_byte":offset,"end_byte":offset+len(c["excerpt"].encode())},"source_version":"synthetic-v1"}
        if c["heading"]:
            binding["locator"]={"heading":c["heading"]}
        bindings = [binding]
        citation = {k:binding[k] for k in ("source_id","evidence_id","source_version")}
        citation.update({"binding_id":ids["binding"],"claim_id":ids["claim"]})
        if c["heading"]:
            citation["locator"]=binding["locator"]
        prefix = f"提供された資料 {source} には: " if row["translation"] else f"In the supplied source {source}: "
        text = prefix + statement + f" [source:{source}; evidence:{ids['evidence']}; binding:{ids['binding']}]"
        final["status"]="qualified_partial_answer"
        final["text"]=text
        final["source_attribution"].update({"status":"qualified","text":text,"claim_ids":[ids["claim"]],"citations":[citation]})
    return row, {"id":case_id,"mode":"offline","failure":None,"total_tokens":0,"output_tokens":0,"stages":stages,
                 "observation":{"effective":effective,"assessment":a,"claims":claims,"source_bindings":bindings,"finalization":final,"transform_rejected":False}}

class StrictScoreTests(unittest.TestCase):
    def test_valid_positive_negative_and_translation(self):
        for ident in ("L3-080-P01","L3-080-P03","L3-080-O01"):
            row,d=fixture(ident)
            self.assertTrue(score(row,d)["passed"],ident)

    def test_missing_or_wrong_stage(self):
        row,d=fixture("L3-080-P03")
        for stages in ([],d["stages"][:1],list(reversed(d["stages"])),d["stages"]+[d["stages"][0]]):
            x=copy.deepcopy(d);x["stages"]=stages
            self.assertFalse(score(row,x)["passed"])

    def test_missing_assessment_or_effective(self):
        row,d=fixture("L3-080-P03")
        for key in ("assessment","effective","claims","source_bindings","transform_rejected"):
            x=copy.deepcopy(d);del x["observation"][key]
            self.assertFalse(score(row,x)["passed"],key)

    def test_unresolved_must_not_display_text(self):
        row,d=fixture("L3-080-P03")
        for outer in (True,False):
            x=copy.deepcopy(d);f=x["observation"]["finalization"]
            (f if outer else f["source_attribution"])["text"]="unsupported answer"
            self.assertFalse(score(row,x)["passed"])

    def test_positive_must_not_append_or_change_text(self):
        row,d=fixture("L3-080-P01")
        for outer in (True,False):
            x=copy.deepcopy(d);f=x["observation"]["finalization"]
            (f if outer else f["source_attribution"])["text"]+=" unsupported addition"
            self.assertFalse(score(row,x)["passed"])

    def test_wrong_identity_and_missing_independent_assessment(self):
        row,d=fixture("L3-080-O01")
        x=copy.deepcopy(d);x["stages"].pop()
        self.assertFalse(score(row,x)["passed"])
        x=copy.deepcopy(d);x["observation"]["assessment"]["target_id"]="foreign"
        self.assertFalse(score(row,x)["passed"])
        x=copy.deepcopy(d);x["observation"]["finalization"]["source_attribution"]["claim_ids"]=[]
        self.assertFalse(score(row,x)["passed"])

    def test_wrong_scripted_advice_and_failed_stage(self):
        row,d=fixture("L3-080-P03")
        x=copy.deepcopy(d);x["stages"][0]["scripted"]["target_binding"]="different"
        self.assertFalse(score(row,x)["passed"])
        x=copy.deepcopy(d);x["stages"][1]["failure"]="timeout"
        self.assertFalse(score(row,x)["passed"])

    def test_request_bytes_and_digest_mismatch(self):
        row,d=fixture("L3-080-P03")
        for key,value in (("request_sha256","0"*64),("request_bytes",123)):
            x=copy.deepcopy(d);x["stages"][0][key]=value
            self.assertFalse(score(row,x)["passed"])
        x=copy.deepcopy(d);x["stages"][0]["request"]["task"]="tampered"
        self.assertFalse(score(row,x)["passed"])

if __name__ == "__main__":
    unittest.main()
