"""Read-only accounting of selected, already archived development observations.

No provider call; logical successful records and cumulative physical usage
are intentionally separate. Replayed prefixes count once in each paired arm.
"""
import collections
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
USED = {}

def read(path):
    p = ROOT / path
    b = p.read_bytes()
    USED[str(path)] = hashlib.sha256(b).hexdigest()
    return json.loads(b)

def journal(path):
    p = ROOT / path
    b = p.read_bytes()
    USED[str(path)] = hashlib.sha256(b).hexdigest()
    return [json.loads(line) for line in b.splitlines() if line.strip()]

def reference_arm(path):
    d = read(path)
    assert d["failure"] is None and d["observation"] is not None
    stages = d["stages"]
    assert sum(s["response"]["usage"]["total_tokens"] for s in stages) == d["total_tokens"]
    return stages, d["observation"]["finalization"]["status"]

def aggregate(rows):
    result = {}
    for arm in ("baseline", "candidate"):
        totals = collections.defaultdict(lambda: dict(calls=0,input_tokens=0,output_tokens=0,total_tokens=0,
                                                    recorded_stage_elapsed_ms=0,elapsed_records=0))
        cases = []
        for case, a, records, outcome in rows:
            if a != arm:
                continue
            cases.append({"id":case,"outcome":outcome,"calls":len(records),
                          "tokens":sum(r["response"]["usage"]["total_tokens"] for r in records)})
            for r in records:
                t = totals[r["stage"]]
                u = r["response"]["usage"]
                assert u["total_tokens"] >= u["input_tokens"] + u["output_tokens"]
                t["calls"] += 1
                for k in ("input_tokens","output_tokens","total_tokens"):
                    t[k] += u[k]
                if isinstance(r.get("elapsed_ms"),int):
                    t["elapsed_records"] += 1
                    t["recorded_stage_elapsed_ms"] += r["elapsed_ms"]
        result[arm] = {"stages":dict(sorted(totals.items())),"cases":cases,
                       "calls":sum(v["calls"] for v in totals.values()),
                       "tokens":sum(v["total_tokens"] for v in totals.values())}
    return result

def reference074():
    prior = Path("engine074-reference-resume-v1/prior-v2/live")
    resume = Path("engine074-reference-transform-v1/prior-resume")
    fixed = Path("engine074-reference-transform-v2-first-observation/live")
    rows = []
    for n in range(1,9):
        case = f"L3-{n:02}"
        for arm in ("baseline","candidate"):
            name=f"{case}-{arm}.json"
            if arm=="candidate" and n in (6,7):
                path=fixed/f"{case}.json"
            elif n==1 or n==2 and arm=="candidate":
                path=prior/name
            else:
                path=resume/name
            stages,status=reference_arm(path)
            rows.append((case,arm,stages,status))
    result=aggregate(rows)
    summary=read(fixed/"summary.json")
    assert (result["baseline"]["calls"],result["candidate"]["calls"])==(16,20)
    assert (result["baseline"]["tokens"],result["candidate"]["tokens"])==(14100,16268)
    assert summary["known_tokens_lower_bound"]==30368
    return {"logical":result,"physical":{"attempts":summary["combined_attempts"],
            "known_tokens_lower_bound":summary["known_tokens_lower_bound"],
            "unknown_attempts":summary["historical_unknown_usage_attempts"]},
            "note":"The two new translations and assessments account for every extra call/token. Historical 503 usage is unknown."}

def reference076():
    original=Path("engine076-operation-l3-v1-first-observation/engine076-live")
    fixed=Path("engine076-operation-transform-v1-observation/engine076-assessment-live")
    rows=[]
    for n in range(1,5):
        case=f"L3-{n:02}"
        for arm in ("baseline","candidate"):
            path=fixed/f"{case}.json" if n==2 and arm=="candidate" else original/f"{case}-{arm}.json"
            stages,status=reference_arm(path)
            rows.append((case,arm,stages,status))
    result=aggregate(rows)
    assert (result["baseline"]["calls"],result["candidate"]["calls"])==(11,12)
    assert (result["baseline"]["tokens"],result["candidate"]["tokens"])==(8657,9182)
    first=read(original/"summary.json")
    continuation=read(fixed/"summary.json")
    return {"logical":result,"first_physical":first["observed_usage"],
            "continuation_physical":continuation.get("new_usage",continuation.get("observed_usage")),
            "note":"Preserve the original HOLD; the extra assessment was not dispatched previously. Split/paced latency is not comparable."}

def budget076():
    first=Path("engine076-budget-l3-v2-third-observation/engine076-budget-v2-live")
    resume=Path("engine076-budget-l3-v2-resume-observation/engine076-budget-v2-resume-live")
    summary=read(resume/"summary.json")
    rows=[]
    for r in summary["rows"]:
        arm,case=r["arm"],r["id"]
        path=(first if r["source_run"]==47449375395 else resume)/f"{case}-{arm}"
        entries=journal(path/"stages.jsonl")
        records=[e["record"] for e in entries if e["event"]=="response"]
        if r.get("replayed_prefix_run"):
            prefix=journal(path/"replay.jsonl")
            replayed=[e["record"] for e in prefix if e["event"]=="replay"]
            # The logical stage journal already contains the replayed response.
            # Cross-check instead of adding it a second time.
            assert len(replayed)==1 and records[0]==replayed[0]
        assert [x["stage"] for x in records]==r["stages"], (case,arm)
        assert sum(x["response"]["usage"]["total_tokens"] for x in records)==r["total_tokens"]
        rows.append((case,arm,records,r["display_class"]))
    result=aggregate(rows)
    assert (result["baseline"]["calls"],result["candidate"]["calls"])==(9,9)
    assert (result["baseline"]["tokens"],result["candidate"]["tokens"])==(5661,5333)
    return {"logical":result,"new_physical":summary["new_usage"],
            "cumulative_physical":{"generation_attempts":34,"metadata_requests":6,"known_tokens_lower_bound":19693,"unknown_failed_attempts":4},
            "note":"Cumulative totals from the archived reconciliation README. B03 recovered output by reserving independent assessment instead of render; do not count it as a new saving opportunity. Pacing and replay invalidate uninterrupted latency comparisons."}

def captured076():
    path=Path("engine076-captured-fresh-v1/live-observation-47601976979/capture/summary.json")
    d=read(path)
    assert d["status"]=="HOLD_UNPAIRED" and d["coverage"]["scored"]==7
    paired=set(d["coverage"]["paired_cases"])
    totals={}
    for arm in ("baseline","candidate"):
        rows=[r for r in d["rows"] if r["arm"]==arm and r["id"] in paired]
        totals[arm]={"physical_calls":sum(r["physical_calls"] for r in rows),
                     "physical_tokens":sum(r["physical_tokens"] for r in rows),
                     "logical_calls":sum(r["logical_calls"] for r in rows),
                     "stages":[r["stage"] for r in rows]}
    assert [totals[a]["physical_tokens"] for a in ("baseline","candidate")]==[2428,2080]
    return {"status":d["status"],"coverage":d["coverage"],"matched_scored_pairs":totals,
            "failed_slots":d["failures"],
            "note":"Only final stages physically generated. F02 baseline output failure retained; no whole-path or population cost inference."}

def main():
    data={"reference_074":reference074(),"operation_076":reference076(),"budget_076":budget076(),"captured_076":captured076()}
    data["source_sha256"]=dict(sorted(USED.items()))
    print(json.dumps(data,indent=2,sort_keys=True))

if __name__=="__main__":
    main()
