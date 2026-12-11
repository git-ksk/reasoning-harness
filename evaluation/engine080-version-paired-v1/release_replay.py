"""Provider-free verification of final observations and release-coordinate replay."""
import argparse
from pathlib import Path
import translation_final as f
from run import need,strict_json,sha

FINAL={'google':'8b8584e9ab0443b4b023da612bd14c5ade3c5423cf9ab2ca0bccd675940911a6','groq':'4a85d3bb30b2cd53627d3bbe07044c192383ba6cf99045e0ab60461f74ab504a'}

def verified(provider):
    records,prior=f.load(provider)
    arc=f.run.HERE/f'live-observation-48721511871-{provider}'
    raw=(arc/'manifest.json').read_bytes();need(sha(raw)==FINAL[provider],'release_manifest');m=strict_json(raw)
    need(m['run_id']==48721511871 and m['head']=='27bec59515a4e4b8b25492cd54e0ec33f4f3de88' and {str(p.relative_to(arc)) for p in arc.rglob('*') if p.is_file()}==set(m['files'])|{'manifest.json'},'release_identity')
    for name,digest in m['files'].items():need(sha((arc/name).read_bytes())==digest,'release_archive_drift')
    summary=strict_json((arc/'summary.json').read_bytes());pins=strict_json((f.run.HERE/'translation-final-pins.json').read_bytes())[provider];need(summary['passed_structure']==summary['citation_integrity']==summary['observed']==14 and summary['unsupported_exposure']==0 and not summary['failures'] and summary['assessment_wires']==pins,'release_score')
    replay={};new=0
    for p in arc.rglob('normalized.json'):
        slot=str(p.parent.relative_to(arc));n=strict_json(p.read_bytes())
        if slot in records:
            d,old=records[slot];need(n==old and strict_json((p.parent/'replay.json').read_bytes())=={'source_slot':slot,'wire_sha256':d['body_sha256'],'physical_attempts':0},'release_prior')
        else:
            d=strict_json((p.parent/'dispatch.json').read_bytes());b=(p.parent/'wire.json').read_bytes();need(pins.get(slot)==sha(b)==d['body_sha256'] and f.run.wire(provider,d['record']['request'])==b and f.run.normalize(provider,strict_json((p.parent/'raw.json').read_bytes()))==n and strict_json(n['text'])=={'binding_attributions':['attributable'],'support':'fully_supported','disposition':'preserved'},'release_assessment');new+=n['usage']['total_tokens']
        replay[slot]=(d,n)
    need(len(replay)==34 and new==summary['new_known_tokens'] and len(set(replay)-set(records))==len(pins),'release_usage')
    return replay,summary,arc

def replay(binary,out):
    folder=f.run.HERE.parent/'engine080-source-scope-dev-v1';raw=(folder/'cases.json').read_bytes();need(sha(raw)==f.run.CASES_SHA,'release_cases');rows=strict_json(raw);initial={r['id']:r['request_hashes'][:2] for r in strict_json((folder/'baseline.json').read_bytes())['rows']}
    for provider in FINAL:
        records,summary,arc=verified(provider);root=out/provider;d=f.Driver(provider,records,root,plan=True);expected={r['id']:r for r in summary['rows']}
        for row in rows:
            i=row['case']['id'];r=f.run.observe(binary,f.run.MODELS[provider],row,initial[i],root/'candidate'/i,d);need(not d.stop and f.run.measure(row,r)==expected[i] and r['observation']==strict_json((arc/'candidate'/i/'result.json').read_bytes())['observation'],'release_replay_drift')
        need(d.replayed==34 and d.calls==0 and not d.new_requests,'release_no_dispatch');print(provider,'14/14 identical outcomes, 34 archived responses, zero provider calls')

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--candidate',type=Path,required=True);p.add_argument('--out',type=Path,required=True);a=p.parse_args();replay(a.candidate,a.out)
