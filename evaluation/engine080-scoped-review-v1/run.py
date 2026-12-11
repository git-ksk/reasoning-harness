"""Reproduce the known review-case offline diagnostic with two pinned binaries."""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parent
SCORER = ROOT.parent / "engine080-source-scope-dev-v1" / "score.py"

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def main():
    parser = argparse.ArgumentParser()
    for arm in ("baseline","candidate"):
        parser.add_argument(f"--{arm}",type=Path,required=True)
        parser.add_argument(f"--{arm}-runtime",required=True)
    parser.add_argument("--out",type=Path,required=True)
    args=parser.parse_args()
    spec=importlib.util.spec_from_file_location("scope_score",SCORER)
    scorer=importlib.util.module_from_spec(spec)
    spec.loader.exec_module(scorer)
    cases=json.loads((ROOT/"cases.json").read_text())
    arms=[]
    for arm in ("baseline","candidate"):
        binary=getattr(args,arm)
        scores=[]
        for row in cases:
            proc=subprocess.run([str(binary.resolve()),"offline"],input=json.dumps(row["case"],ensure_ascii=False),text=True,capture_output=True,timeout=30)
            raw=json.loads(proc.stdout)
            if proc.returncode!=0 and raw.get("failure") is None:
                raise RuntimeError("unexpected client exit")
            s=scorer.score(row,raw)
            score={k:s.get(k) for k in ("id","expected","complete","passed","supported","withheld","citation_integrity","failure","request_hashes")}
            score["disposition"]=s.get("assessment",{}).get("disposition")
            score["effective"]=s.get("effective")
            score["raw_observation_sha256"]=hashlib.sha256(proc.stdout.encode()).hexdigest()
            scores.append(score)
        arms.append(dict(arm=arm,runtime=getattr(args,arm+"_runtime"),binary_sha256=digest(binary),passed=sum(s["passed"] for s in scores),rows=scores))
    if not all(a["request_hashes"][:2]==b["request_hashes"][:2] for a,b in zip(arms[0]["rows"],arms[1]["rows"])):
        raise RuntimeError("initial request mismatch")
    result=dict(mode="offline scripted known-review diagnostics",cases_sha256=digest(ROOT/"cases.json"),scorer_sha256=digest(SCORER),arms=arms)
    with args.out.open("x") as f:
        json.dump(result,f,ensure_ascii=False,indent=2)
        f.write("\n")
    print([(a["arm"],a["passed"],len(a["rows"])) for a in arms])

if __name__=="__main__":
    main()
