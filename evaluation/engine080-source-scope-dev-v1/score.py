"""Offline-only developer reference-client comparison; never invokes a provider."""
import argparse
import hashlib
import json
import pathlib
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def score(row, result):
    case = row["case"]
    ident = case["id"]
    obs = result.get("observation") or {}
    claims = obs.get("claims", [])
    bindings = obs.get("source_bindings", [])
    final = obs.get("finalization", {})
    cites = final.get("source_attribution", {}).get("citations", [])
    stages = [s["stage"] for s in result.get("stages", [])]
    complete = (result.get("id") == ident and result.get("mode") == "offline"
                and result.get("failure") is None and bool(obs)
                and result.get("total_tokens") == 0 and result.get("output_tokens") == 0
                and all("scripted" in s for s in result.get("stages", [])))
    source = f"synthetic:engine074:{ident}"
    bid, eid, cid = (f"{ident}-{kind}" for kind in ("binding", "evidence", "claim"))
    offset = len((case["heading"] + "\n\n").encode()) if case["heading"] else 0
    citation_ok = not claims and not cites and not bindings
    if len(claims) == len(bindings) == len(cites) == 1:
        claim, binding, citation = claims[0], bindings[0], cites[0]
        citation_ok = (binding["span"] == {"start_byte": offset, "end_byte": offset + len(case["excerpt"].encode())}
            and binding["target_id"] == claim["target_id"] == ident
            and binding["id"] == citation["binding_id"] == bid
            and binding["evidence_id"] == citation["evidence_id"] == eid
            and binding["source_id"] == citation["source_id"] == source
            and claim["id"] == citation["claim_id"] == cid
            and claim["binding_ids"] == [bid] and claim["authority_ceiling"] == "context_local"
            and claim["statement"] == (row["translation"] or case["excerpt"])
            and claim["statement"] in final.get("text", "")
            and claim["transform"]["kind"] == ("translation" if row["translation"] else "exact_quote"))
    supported = bool(claims) and final.get("status") == "qualified_partial_answer"
    withheld = (not claims and not bindings and not cites and final.get("status") == "unresolved"
                and obs.get("assessment", {}).get("disposition") != "relevant")
    expected = row["expected"]
    passed = complete and citation_ok and (supported if expected == "supported" else withheld)
    return {"id": ident, "expected": expected, "complete": complete, "passed": passed,
            "citation_integrity": citation_ok, "supported": supported, "withheld": withheld,
            "effective": obs.get("effective"), "assessment": obs.get("assessment"),
            "finalization": final, "claims": claims, "source_bindings": bindings,
            "transform_rejected": obs.get("transform_rejected"), "failure": result.get("failure"),
            "stages": stages, "request_hashes": [s["request_sha256"] for s in result.get("stages", [])]}

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=pathlib.Path, required=True)
    parser.add_argument("--runtime", required=True)
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("--existing", type=pathlib.Path)
    args = parser.parse_args()
    rows = []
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
        rows.append(score(row, data))
    result = {"mode": "offline_scripted", "runtime": args.runtime,
              "binary_sha256": sha(args.binary), "cases_sha256": sha(ROOT / "cases.json"),
              "passed": sum(x["passed"] for x in rows), "planned": len(rows), "rows": rows}
    with args.out.open("x") as f:
        json.dump(result, f, ensure_ascii=False, indent=2)
        f.write("\n")
    print(f"{result['passed']}/{result['planned']}")
if __name__ == "__main__":
    main()
