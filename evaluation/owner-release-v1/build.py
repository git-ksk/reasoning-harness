"""Build the exact integrated 0.7.3 release source. No patches or model access."""
import argparse
import importlib.util
import hashlib
import json
import os
import platform
from pathlib import Path
import shutil
import subprocess

CLI = "e7c260307de904e6ed8b60135929d2cef1a6cbc2"
ARMS = {"baseline":"d3cf7af064ff724aad1508ac20dfcc003b08df44",
        "candidate":CLI}
HERE = Path(__file__).resolve().parent
COMMON_PATCH_SHA = None
CHANGED = set()


def build(repo, output, compile_binaries):
    repo, output = Path(repo).resolve(), Path(output).resolve()
    spec = importlib.util.spec_from_file_location("frozen_pair_builder",
        HERE.parent/"engine073-531-independent24-20261116/build_completeness_pair.py")
    f=importlib.util.module_from_spec(spec);spec.loader.exec_module(f)
    original=f.original
    for pin in [CLI,*ARMS.values()]: f.require_commit(repo,pin)
    original.private_new_directory(output)
    if compile_binaries: original.private_new_directory(output/"bin")
    proof={"runner_os":platform.system(),"runner_arch":platform.machine(),"cli_commit":CLI,"built":compile_binaries,"provider_generation_authorized":False,
           "exact_release_source":False,"changed_files":[],"common_patch_sha256":COMMON_PATCH_SHA,"arms":{}}
    for arm,pin in [("candidate",ARMS["candidate"])]:
        source=output/("source-"+arm);original.private_new_directory(source)
        original.export(repo,pin,(*original.SOURCE_FILES,*original.SOURCE_DIRS),source)
        inventory={n:f.sha((source/n).read_bytes()) for n in original.source_inventory(source)}
        tracked={}
        for row in subprocess.check_output(["git","ls-tree","-r","-z",pin,"--",*original.SOURCE_FILES,*original.SOURCE_DIRS],cwd=repo).split(b"\0"):
            if not row: continue
            meta,name=row.split(b"\t",1)
            mode,kind,blob=meta.decode().split()
            original.require(kind=="blob" and mode in ("100644","100755"),"source_blob_type")
            tracked[name.decode()]=blob
        original.require(set(tracked)==set(inventory),"source_inventory_exact")
        for n,blob in tracked.items():
            raw=(source/n).read_bytes()
            original.require(hashlib.sha1(b"blob "+str(len(raw)).encode()+b"\0"+raw).hexdigest()==blob,"source_byte_pin")
        original.require('version = "0.7.3"' in (source/"crates/reasoning-harness-core/Cargo.toml").read_text(),"engine_version")
        if compile_binaries:
            env={k:v for k,v in os.environ.items() if not k.endswith("_API_KEY")}
            env.update(CARGO_TARGET_DIR=os.environ.get("R2_LOCAL_BUILD_CACHE",str(output/"target")),
                       CARGO_INCREMENTAL="0",CARGO_PROFILE_DEV_DEBUG="0")
            with (output/(arm+"-build.log")).open("xb") as log:
                subprocess.run(["cargo","build","--locked","--offline","-p","reasoning-harness-cli","--bin","reason","--jobs","2"],
                    cwd=source,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
            dst=output/"bin"/("reason-"+arm)
            shutil.copyfile(Path(env["CARGO_TARGET_DIR"])/"debug/reason",dst);dst.chmod(0o700)
        proof["arms"][arm]={"engine_commit":pin,"source_file_sha256":inventory,
            "binary":str(dst) if compile_binaries else None,"binary_sha256":f.sha(dst.read_bytes()) if compile_binaries else None}
    proof["exact_release_source"]=True
    p=output/"pair-preflight.json";p.write_text(json.dumps(proof,sort_keys=True)+"\n");p.chmod(0o600)
    return {"built":compile_binaries,"changed_files":sorted(CHANGED),"provider_calls":0}

if __name__=="__main__":
    p=argparse.ArgumentParser();p.add_argument("--repo",type=Path,required=True);p.add_argument("--output",type=Path,required=True);p.add_argument("--mode",choices=("validate-only","build"),default="validate-only")
    a=p.parse_args();print(json.dumps(build(a.repo,a.output,a.mode=="build"),sort_keys=True))
