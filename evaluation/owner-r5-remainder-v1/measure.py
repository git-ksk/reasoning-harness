"""Owner development comparison: per-observation immutable claims and sealed evidence.

No access to Gold. Never rerun a claimed observation. Only an explicitly
classified and fully accounted local failure may leave the remaining slots open.
"""
import argparse
import base64
import contextlib
import datetime
import gzip
import hashlib
import hmac
import importlib.util
import io
import json
import os
import platform
from pathlib import Path
import re
import signal
import subprocess
import sys
import time
import urllib.request

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parents[1]
SPEC = importlib.util.spec_from_file_location("frozen_v3", HERE.parent/"owner-paired-v3/measure.py")
legacy = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(legacy)
from build import CLI, ARMS, CHANGED, COMMON_PATCH_SHA

encode, sha, save, load = legacy.encode, legacy.sha, legacy.save, legacy.load
class HoldError(ValueError):
    pass
def need(condition, reason):
    if not condition:
        raise HoldError(reason)
MODEL = "gemini-3.5-flash-lite"
PROVIDER = "google"
REPO = "git-ksk/reasoning-harness"
PREFIX = "eval-owner-gemini-engine073-r5-remainder-"
FROZEN_PAYLOAD_SHA = "6a7d305f035c57e61fb0283f63f3b06015f5f4a9d49bd0ea47c122521dbac7d5"
CERT = HERE.parent/"engine073-531-provisional24-20261114/reviewer-cert.pem"
CERT_SHA = "d917aeb4c55699b1ea19117c776e5f515aa40193488197a12c00082517695b43"
CAPS = {"max_model_calls": 12, "max_output_tokens": 8192, "max_total_tokens": 32192}
SLOT_TIMEOUT = 2700
ACCOUNTING = None
POLICY = {
    "id": "owner-gemini-engine073-r5-remainder-20261130", **CAPS,
    "common_patch_sha256": COMMON_PATCH_SHA,
    "runner_os": "Linux", "runner_arch": "x86_64", "build_strategy": "one_serial_job",
    "provider": PROVIDER, "max_generation_output": 1024,
    "max_retries_per_http_logical_request": 0, "retry_status": None,
    "backoff_seconds": [], "max_retry_wait_seconds": 0,
    "minimum_request_interval_ms": 30000,
    "usage_ceiling": "exact shipping single-attempt adapter; known reported usage, model/output/total caps; any unknown or non-200 HTTP halts without replay",
    "free_tier": "owner project billing disabled at pinned admission; exact key digest match; no billing changes",
    "token_accounting": ACCOUNTING,
    "slot_timeout_seconds": SLOT_TIMEOUT, "inter_slot_seconds": 60,
    "transient_failure_cooldown_seconds": 120,
    "predecessor_runs": [45504130723, 45628519549, 45637587367, 45639690396, 45640828200, 45643273890, 46148253145, 46148450513, 46150509517, 46158239794, 46164090638, 46206018473, 46208420986, 46211428209, 46216933289, 46225304966, 46233202064, 46238020604, 46270529521, 46279839858, 46430058145, 46453354281],
    "selected_questions": [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 12, 13, 14, 15, 16, 17, 18, 20, 21, 22, 23],
    "excluded_slots": ["00-baseline", "01-baseline", "02-baseline", "03-baseline", "04-baseline", "05-baseline", "06-baseline", "07-baseline", "08-baseline", "09-baseline", "10-baseline", "11-baseline", "12-baseline", "13-baseline", "14-baseline", "15-baseline", "16-baseline", "17-baseline", "18-baseline", "19-baseline", "20-baseline", "21-baseline", "22-baseline", "23-baseline"],
    "max_isolated_content_failures": 0,
    "max_isolated_transient_failures": 1,
    "classification": "r5_remaining_22_seen_development_not_independent",
    "resume_not_before_utc": "2026-11-29T08:01:00+00:00",
    "rate_limit_predecessor": 46233202064,
    "r4_final_summary_sha256": "fc3ef103cf41f60901f77ad1d0a8b08396016abb73812747e45eb367218a1865",
    "exact_release_commit": CLI,
    "integrated_release_summary_sha256": "0f812f4dfe661f37c6654f16fefc5da3623d557d79008baf88dc23556e90e0c9",
    "prospective_development_target_precision": 0.90,
    "prospective_development_target_f1": 0.90,
    "prospective_development_target_recall": 0.90,
    "r5_focus_summary_sha256": "a26047585c2c59e9a6375cf1fd5c9a706af0bbd50c72c952a78013a59b032bc8",
    "r5_focus_decision_lock_sha256": "c7660670072528ba4a32ac8db199299ce57d66c9fa338b77ef16c53f5040033c",
    "r4_focus_summary_sha256": "1fd67928d5a81a10987b111d0176ab4edff7dfde02fce1d0ad34905465fa7647",
    "r4_focus_decision_lock_sha256": "c87485a224ab7caff5f86922888798306b3ab1f1023a5bbfd863a96b468cd914",
    "r3_reused_summary_sha256": "2263827f47212f32404da266d56d0e43809d3d41845ec1d09a3a155823adba98",
    "r3_request_sha256": ["e0a10833c57ddef45b879359ea48496a961a7f4207255650344ec64eaa780503", "c65a0789d6793c243d65b1bd0200fcd597801a65c412e3553c2b9a037d2caf07", "554dff2e73e468a4683df6b314f1110774db53c0f7dfb0da2edb6dffa7d14779", "1dd8ef1f51edf30dad16e85a955febfd5b0e93f61fb180a7ec88bc1b10e95c29", "127da61739f4336ab258210b499f6c1a044fc022e0d8a1988dd7f47c17370ed7", "d79c65248debf2db7400c41300c298e3d0884a95014ec2a3e6d5e3072cd25d11", "5af3ae77c728ea70f2800083bfd4478404881fc249cc2fd87e1eefffcb0c4507", "4ece39f401b756d725eb67ae09ca8f77b91c63d559f4eca4b5399e0c9b083379", "a541e48c8bf6a3fa559d1f5995ea0ef162571a97c83e6f2c08709923ffaf0be6", "c59b389966bc9f024f1a3aa2c04dc6f40e44b9b657dcc0b0168f32ac5216362b", "bb8b9d5268745ee270bfa4c9d69a4d5155b281229e9f45c79b331b3d9ba65f1d", "d71eb06d9a454e4d301ac639c24f157eabe77d0573adaea38a425a84458f3245", "b76e181bb38dd2a82d85c7c39f70182dc31c2c6e2dcd887536ed17243612c9c5", "e7c5d9ceaa7e7cf3712cd792d7c65177ad34f07b3eac399ec78a831113780ba5", "88a088727667d2d6d9dabbc8f2f2c5e41c641e2b647c64b269a4b104aae0f399", "6694ef6618dfad1395cb4587ae71f1f271084e6d2f2bf1a2c45533a21a482883", "64ddaa9d79fc1b8f43aaa5c1312794c825f233a0423968399f3e8a568eade372", "6fe9bd760707067b8988ebf6d787810363f0b91bf789d16471c8385f250818ab", "5982a7b30845b56637eb81d4d8fbc73c3b116ca058ea423bd262f07b7e87fc74", "323b14b3c079d23322d537574fc549d4b104bbbc6226359d4dedb706344cf002", "a65131c7483a4bb629e890d26502f1417befdc03ad0c181b51df1d084752d15a", "cb439d303ab99f001f59d5a9390b3dd7cdf23ee1fe15f85d19d4af0f5116a1b8", "1c11598bb29d7b03b8398f1b8153cfb542af13eb0fef57aa481d29d945116b20", "a8158de999db9ba16a37b261a47429780ee6853df4660331ba4d74594bf42238"],
    "billing_checked_utc": "2026-11-30T22:38:27+00:00",
    "billing_expires_utc": "2026-12-01T22:38:27+00:00",
}
TERMINAL = {"complete", "budget_exhausted", "budget_reserve_exhausted", "local_decode_failed"}
SHARDS = tuple(sorted({i//3 for i in POLICY["selected_questions"]}))
SLOTS = {f"{i:02}-{arm}" for i in POLICY["selected_questions"] for arm in ARMS} - set(POLICY["excluded_slots"])
R2_FINAL_SLOTS = {f"{i:02}-{arm}" for i in range(18,24) for arm in ARMS} - {"18-baseline"}
R3_FOCUS_SLOTS = {f"{i:02}-{arm}" for i in (0,1,2,6,8,11,15) for arm in ARMS}
R3_REMAINDER_SEALED = {f"{i:02}-{arm}" for i in (3,4,5,7,9,10,12,13,14) for arm in ARMS}
R3_REMAINDER_FAILED = {"16-baseline"}
R3_MIXED_SEALED = {"16-candidate","17-candidate"}
R3_MIXED_FAILED = {"17-baseline"}
R4_FOCUS_SLOTS = {f"{i:02}-candidate" for i in [0, 4, 6, 7, 10, 12, 14, 17, 18, 19, 21, 23]}
R3_FINAL_SLOTS = {f"{i:02}-{a}" for i in range(18,24) for a in ARMS}
HEX = r"[a-f0-9]{64}"
REF_RE = re.compile(PREFIX + f"({HEX})-({HEX})(?:-resume-([1-9][0-9]*))?")
USAGE_FIELDS = ("model_calls", "provider_attempts", "input_tokens", "output_tokens", "total_tokens")


def utc_now():
    return datetime.datetime.now(datetime.timezone.utc).isoformat()


def cohort(p):
    return sha(encode({"questions": sorted((x["question"], p["sources"][x["source_id"]]) for x in p["questions"]),
                       "core": ARMS, "cli": CLI, "model": MODEL, "measurement_policy": POLICY}))


def tag(p):
    return PREFIX + cohort(p) + "-" + sha(encode(p))


def ref_info(ref):
    match = REF_RE.fullmatch(ref)
    need(match is not None, "launch_ref")
    c, digest, previous = match.groups()
    return c, digest, int(previous) if previous else None


def decode_payload(secret):
    need(type(secret) is str and 0 < len(secret) <= legacy.SECRET_LIMIT, "secret_size")
    with gzip.GzipFile(fileobj=io.BytesIO(base64.b64decode(secret, validate=True))) as f:
        raw = f.read(legacy.MAX_PAYLOAD + 1)
    need(len(raw) <= legacy.MAX_PAYLOAD, "payload_size")
    p = legacy.validate(json.loads(raw))
    need(raw == encode(p), "payload_canonical")
    return p


def validate_ref(p, ref):
    c, digest, previous = ref_info(ref)
    need(c == cohort(p) and digest == sha(encode(p)) == FROZEN_PAYLOAD_SHA, "frozen_payload_pin")
    return c, previous


def pack(prepared, output):
    # Reuse the source-byte/quote/pin checks of the original frozen packer.
    with contextlib.redirect_stdout(io.StringIO()):
        legacy.pack(prepared, output)
    p = decode_payload(output.read_text())
    validate_ref(p, tag(p))
    print(tag(p))


def stage(root, ref):
    p = decode_payload(os.environ.pop("OWNER_EVAL_INPUT", ""))
    validate_ref(p, ref)
    root.mkdir(mode=0o700)
    save(root/"payload.json", p)
    cfg = root/"configs"
    cfg.mkdir(mode=0o700)
    for k, v in p["configs"].items():
        save(cfg/(k+".json"), v)
    print("Frozen input verified: 24 questions, no Gold")


def build_check(path):
    b = load(path)
    if os.environ.get("GITHUB_ACTIONS") == "true":
        need(b.get("runner_os") == POLICY["runner_os"] == platform.system()
             and b.get("runner_arch") == POLICY["runner_arch"] == platform.machine(), "runtime_platform_pin")
    need(b["built"] is True and b["exact_release_source"] is True and set(b["changed_files"]) == CHANGED
         and b["cli_commit"] == CLI and b.get("common_patch_sha256")==COMMON_PATCH_SHA and b["provider_generation_authorized"] is False, "build_pin")
    for arm, pin in [("candidate",ARMS["candidate"])]:
        a = b["arms"][arm]
        need(a["engine_commit"] == pin and sha(Path(a["binary"]).read_bytes()) == a["binary_sha256"], "binary_pin")
    return b


def argv(root, b, row, arm, index, plan=None):
    a = legacy.argv(root, b, row, arm, index, plan)
    a[a.index("--provider")+1] = PROVIDER
    a[a.index("--model")+1] = MODEL
    return a


def preflight(root, build, ref):
    p = legacy.validate(load(root/"payload.json"))
    validate_ref(p, ref)
    b = build_check(build)
    for k, v in p["configs"].items():
        need((root/"configs"/(k+".json")).read_bytes() == encode(v)+b"\n", "config_drift")
    out = root/"plans"
    out.mkdir(mode=0o700)
    hashes = []
    for i, row in enumerate(p["questions"]):
        arm="candidate"
        dest=out/f"{i:02}-{arm}.json"
        cp=subprocess.run(argv(root,b,row,arm,i,dest),cwd=out,stdin=subprocess.DEVNULL,
                          env={"PATH":os.environ["PATH"],"HOME":str(out),"NO_COLOR":"1"},capture_output=True,timeout=35)
        need(cp.returncode==0 and not cp.stdout and not cp.stderr,"request_plan_failure")
        d=load(dest)
        need(d["question"]==row["question"] and d["model"]==MODEL and d["provider"]==PROVIDER,"request_identity")
        hashes.append(d["request_sha256"])
    need(len(set(hashes)) == 24, "duplicate_request")
    need(hashes == POLICY["r3_request_sha256"], "exact_release_request_drift")
    save(root/"preflight.json", {"tag":tag(p),"hashes":hashes,
         "config_hashes":{k:sha((root/"configs"/(k+".json")).read_bytes()) for k in p["configs"]},
         "request_count":24,"measurement_policy":POLICY})
    print("24 exact-release provider-free request plans match frozen R4 initial request hashes")


def context(ref):
    need(os.environ.get("GITHUB_ACTIONS") == "true"
         and os.environ.get("GITHUB_RUN_ATTEMPT") == "1"
         and os.environ.get("GITHUB_EVENT_NAME") == "push"
         and os.environ.get("GITHUB_REPOSITORY") == REPO
         and os.environ.get("GITHUB_REF") == "refs/tags/"+ref
         and re.fullmatch(r"[0-9a-f]{40}", os.environ.get("GITHUB_SHA",""))
         and os.environ.get("GITHUB_RUN_ID","").isdigit(), "one_shot_context")
    head = subprocess.check_output(["git","rev-parse","HEAD"],cwd=REPO_ROOT).decode().strip()
    need(head == os.environ["GITHUB_SHA"], "checkout_pin")
    return head, int(os.environ["GITHUB_RUN_ID"])


def api(path, *args):
    cp = subprocess.run(["gh", "api", f"repos/{REPO}/{path}", *args],
                        stdin=subprocess.DEVNULL, capture_output=True, timeout=35)
    need(cp.returncode == 0, "github_api_refused")
    return json.loads(cp.stdout)


def matching(prefix):
    rows = api("git/matching-refs/tags/"+prefix)
    need(type(rows) is list, "ref_inventory")
    result = {}
    for row in rows:
        name = row["ref"].removeprefix("refs/tags/")
        need(name.startswith(prefix) and name not in result and row["object"]["type"] == "commit", "ref_inventory")
        result[name] = row["object"]["sha"]
    return result


def exact_ref(name):
    rows = matching(name)
    return rows.get(name)


def create_ref(name, head):
    need(len(("refs/tags/"+name).encode("utf-8")) <= 255, "github_ref_length")
    row = api("git/refs", "--method", "POST", "-f", "ref=refs/tags/"+name, "-f", "sha="+head)
    need(row["ref"] == "refs/tags/"+name and row["object"]["sha"] == head, "ref_create_pin")


def names(c):
    return (f"rhg2-cohort-{c}", f"rhg2-slot-{c}-",
            f"rhg2-s-{c}-", f"rhg2-halt-{c}")


def artifact_name(c, slot, run):
    return f"owner-paired-gemini-r2-{c[:16]}-{run}-{slot}"


def check_artifact(c, slot, run, artifact, zip_digest):
    # Upload metadata can become visible shortly after a successful upload.
    for i in range(3):
        try:
            row = api(f"actions/artifacts/{artifact}")
            break
        except (ValueError, subprocess.SubprocessError):
            if i == 2:
                raise
            time.sleep(2)
    need(row["id"] == artifact and row["name"] == artifact_name(c,slot,run)
         and row["expired"] is False and row["size_in_bytes"] > 0
         and row["workflow_run"]["id"] == run
         and row.get("digest") == "sha256:"+zip_digest, "artifact_pin")


def quarantine_prefix(c):
    return f"rhg2-q-{c}-"


def transient_prefix(c):
    return f"rhg2-qt-{c}-"


def verify_seal(c, slot, head, seals=None, quarantined=False, transient=False):
    need(not (quarantined and transient),"seal_kind")
    prefix = transient_prefix(c) if transient else quarantine_prefix(c) if quarantined else names(c)[2]
    slot_prefix = prefix + slot + "-"
    rows = matching(slot_prefix) if seals is None else {k:v for k,v in seals.items() if k.startswith(slot_prefix)}
    need(len(rows) == 1, "claimed_slot_not_uniquely_sealed")
    name, ref_head = next(iter(rows.items()))
    match = re.fullmatch(re.escape(slot_prefix)+rf"([1-9][0-9]*)-([1-9][0-9]*)-({HEX})-({HEX})", name)
    need(match is not None and ref_head == head, "seal_pin")
    run, artifact, digest, zip_digest = match.groups()
    check_artifact(c,slot,int(run),int(artifact),zip_digest)
    return digest


def verify_existing(c, head):
    _, slot_prefix, seal_prefix, halt = names(c)
    need(exact_ref(halt) is None, "cohort_halted")
    claims, seals = matching(slot_prefix), matching(seal_prefix)
    qs = matching(quarantine_prefix(c))
    ts = matching(transient_prefix(c))
    slots = {name.removeprefix(slot_prefix) for name in claims}
    need(slots <= SLOTS and all(v == head for v in claims.values()), "claim_inventory")
    need(len(qs) <= POLICY["max_isolated_content_failures"]
         and len(ts) <= POLICY["max_isolated_transient_failures"], "quarantine_limit")
    for slot in slots:
        normal = [k for k in seals if k.startswith(seal_prefix+slot+"-")]
        isolated = [k for k in qs if k.startswith(quarantine_prefix(c)+slot+"-")]
        transient = [k for k in ts if k.startswith(transient_prefix(c)+slot+"-")]
        need(len(normal)+len(isolated)+len(transient)==1, "claimed_slot_not_uniquely_sealed")
        if isolated:
            verify_seal(c,slot,head,qs,quarantined=True)
        elif transient:
            verify_seal(c,slot,head,ts,transient=True)
        else:
            verify_seal(c,slot,head,seals)
    need(len(seals)+len(qs)+len(ts) == len(slots), "orphan_seal")
    return slots


def verify_unstarted_macos_predecessor():
    prior = api("actions/runs/45639690396")
    need(prior["status"] == "completed" and prior["conclusion"] == "cancelled"
         and prior["head_sha"] == "b42673fd530c04b21f0391f301e4fe0dfae3d849"
         and prior["run_attempt"] == 1, "macos_predecessor_not_cancelled")
    old = "f72a53629dc39f4298f63d03a1cf7142bf2a17827240dccad6ed54583d8facf8"
    need(all(not matching("rhg2-"+kind+"-"+old) for kind in ("slot","s","halt"))
         and api("actions/runs/45639690396/artifacts")["total_count"] == 0,
         "macos_predecessor_observations_exist")


def verify_failed_ubuntu_predecessor():
    prior=api("actions/runs/45640828200")
    need(prior["status"]=="completed" and prior["conclusion"]=="failure"
         and prior["head_sha"]=="87395e1e32d92f8c851eed16aa32a802f6a1da1c"
         and prior["run_attempt"]==1,"ubuntu_predecessor_not_terminal")
    old="53c3403a7a527fc62c8a82195150d2cc101337bae1b4d1be6f4708516d74e6f1"
    need(matching("rhg2-slot-"+old)=={"rhg2-slot-"+old+"-03-candidate":prior["head_sha"]}
         and not matching("rhg2-s-"+old)
         and matching("rhg2-halt-"+old)=={"rhg2-halt-"+old:prior["head_sha"]},
         "ubuntu_predecessor_inventory")
    artifact=api("actions/artifacts/15035198762")
    need(artifact["id"]==15035198762 and artifact["workflow_run"]["id"]==45640828200
         and artifact.get("digest")=="sha256:419c739392cd9fcf19902e7670cf328889ea56294da5983947a8d8181bbb23d2"
         and artifact["expired"] is False,"ubuntu_predecessor_artifact")


def verify_ci_pilot_predecessors():
    prior = api("actions/runs/45643273890")
    head = "1b4027c727992cac8713db3347eee174caafb1d1"
    old = "e186e248a996b227bf00ad390323ac1f5433f8b28ad8461000ece99dfbce3b5d"
    need(prior["status"] == "completed" and prior["conclusion"] == "failure"
         and prior["head_sha"] == head and prior["run_attempt"] == 1, "prior_accounted_run")
    need(matching("rhg2-slot-"+old) == {"rhg2-slot-"+old+"-03-candidate":head}
         and not matching("rhg2-s-"+old)
         and matching("rhg2-halt-"+old) == {"rhg2-halt-"+old:head}, "prior_accounted_inventory")
    artifact = api("actions/artifacts/15037681156")
    need(artifact["workflow_run"]["id"] == 45643273890 and artifact.get("digest") ==
         "sha256:db46502d152f97812b06e25662f9dc427d63fb6b77430f4530ae35d5f7a62707"
         and not artifact["expired"], "prior_accounted_artifact")
    smoke = api("actions/runs/46148253145")
    need(smoke["status"] == "completed" and smoke["conclusion"] == "success"
         and smoke["head_sha"] == "2395298a0d343b40160dd1d1fa07979652cb9ce2"
         and smoke["run_attempt"] == 1, "ci_smoke_not_verified")


def verify_completed_pilot():
    c = "d621641381b3fc4d1510ad83e7ac8b48c9746f50ef9068e1a633bd846e7d9c25"
    head = "f9e202c7f36b7c01db0b245d41a60244bda755f2"
    run = api("actions/runs/46148450513")
    need(run["status"] == "completed" and run["conclusion"] == "success"
         and run["head_sha"] == head and run["run_attempt"] == 1, "pilot_run_not_complete")
    cohort_ref, cp, sp, halt = names(c)
    slots = {"04-baseline","04-candidate","05-baseline","05-candidate"}
    need(exact_ref(cohort_ref) == head and exact_ref(halt) is None, "pilot_cohort_pin")
    need(matching(cp) == {cp+slot:head for slot in slots}, "pilot_claim_inventory")
    seals = matching(sp)
    need(len(seals) == len(slots), "pilot_seal_inventory")
    for slot in sorted(slots):
        verify_seal(c,slot,head,seals)


def verify_completed_focus():
    c = "6b5943f630e516788cecb725cf9c6d7de27185fc58984aa6730f93bd52460dbe"
    head = "2254cc3e8167867ac50416344605a0718f2c94f7"
    run = api("actions/runs/46150509517")
    need(run["status"] == "completed" and run["conclusion"] == "success"
         and run["head_sha"] == head and run["run_attempt"] == 1, "focus_run_not_complete")
    cohort_ref, cp, sp, halt = names(c)
    slots = {f"{i:02}-{arm}" for i in (3,6,7,8,12,13,14) for arm in ("baseline","candidate")}
    pilot = {f"{i:02}-{arm}" for i in (4,5) for arm in ("baseline","candidate")}
    need(not (slots & pilot or slots & R2_FINAL_SLOTS or pilot & R2_FINAL_SLOTS), "disjoint_full_cohort")
    need(exact_ref(cohort_ref) == head and exact_ref(halt) is None, "focus_cohort_pin")
    need(matching(cp) == {cp+slot:head for slot in slots}, "focus_claim_inventory")
    seals = matching(sp)
    need(len(seals) == len(slots), "focus_seal_inventory")
    for slot in sorted(slots):
        verify_seal(c,slot,head,seals)


def verify_halted_remainder():
    c = "917c06eadf99c899863cb2932639de1d18ca3219877e24e3eabee373c41d4aa5"
    head = "93048cceacada5932da82dc4db69bc94ee80efe8"
    run = api("actions/runs/46158239794")
    need(run["status"] == "completed" and run["conclusion"] == "failure"
         and run["head_sha"] == head and run["run_attempt"] == 1, "remainder_run_not_halted")
    cohort_ref, cp, sp, halt = names(c)
    sealed = {f"{i:02}-{arm}" for i in (0,1,2,9) for arm in ("baseline","candidate")} | {"10-baseline"}
    failed = {"10-candidate"}
    previous = {f"{i:02}-{arm}" for i in (3,4,5,6,7,8,12,13,14) for arm in ("baseline","candidate")}
    need(not ((sealed | failed | previous) & R2_FINAL_SLOTS), "unclaimed_scope")
    need(exact_ref(cohort_ref) == head and exact_ref(halt) == head, "remainder_halt_pin")
    need(matching(cp) == {cp+slot:head for slot in sealed | failed}, "remainder_claim_inventory")
    seals = matching(sp)
    need(len(seals) == len(sealed), "remainder_seal_inventory")
    for slot in sorted(sealed):
        verify_seal(c,slot,head,seals)
    check_artifact(c,"10-candidate",46158239794,15270040707,
                   "c6ce5b0ec502ad0890072ad63cf7b82b998a01fe6efeec6a332faac190b0bf27")


def verify_halted_unclaimed():
    c = "636095a68f7d3d350d79e8306ba16af92ed33f6e541449f3237143b65cb21955"
    head = "65372cc5ca51872bbe0a50a3c18e358df67b60a0"
    run = api("actions/runs/46164090638")
    need(run["status"] == "completed" and run["conclusion"] == "failure"
         and run["head_sha"] == head and run["run_attempt"] == 1, "unclaimed_run_not_halted")
    cohort_ref, cp, sp, halt = names(c)
    sealed = {f"{i:02}-{a}" for i in (11,15) for a in ARMS}
    failed = {"16-baseline"}
    previous = {f"{i:02}-{a}" for i in range(15) if i != 11 for a in ARMS}
    need(not ((sealed | failed | previous) & R2_FINAL_SLOTS), "final_unclaimed_scope")
    need(exact_ref(cohort_ref) == head and exact_ref(halt) == head, "unclaimed_halt_pin")
    need(matching(cp) == {cp+slot:head for slot in sealed | failed}, "unclaimed_claim_inventory")
    seals = matching(sp)
    need(len(seals) == len(sealed), "unclaimed_seal_inventory")
    for slot in sorted(sealed):
        verify_seal(c,slot,head,seals)
    check_artifact(c,"16-baseline",46164090638,15271481919,
                   "8cb34fbdafd08d85d6485da903921cdf23a8a6fafe204f9c10ef068889e33963")


def verify_halted_isolated():
    c = "2d0dc398b63ce0b45cff608c1ab314872eba83d08b38e49ed48aec6bf68e9696"
    head = "c1edd8e19d81102b4b163c5105b24d33f1a19379"
    run = api("actions/runs/46206018473")
    need(run["status"] == "completed" and run["conclusion"] == "failure"
         and run["head_sha"] == head and run["run_attempt"] == 1, "isolated_run_not_halted")
    cohort_ref, cp, sp, halt = names(c)
    sealed = {"16-candidate"}
    failed = {"17-candidate"}
    previous = {f"{i:02}-{a}" for i in range(16) for a in ARMS} | {"16-baseline"}
    need(not ((sealed | failed | previous) & R2_FINAL_SLOTS), "contract_unclaimed_scope")
    need(exact_ref(cohort_ref) == head and exact_ref(halt) == head, "isolated_halt_pin")
    need(matching(cp) == {cp+slot:head for slot in sealed | failed}, "isolated_claim_inventory")
    seals = matching(sp)
    need(len(seals) == len(sealed) and not matching(quarantine_prefix(c)), "isolated_seal_inventory")
    for slot in sorted(sealed):
        verify_seal(c,slot,head,seals)
    check_artifact(c,"17-candidate",46206018473,15288212043,
                   "3a68d37e062b76b0b9be797c8fb8e0be6c2b188a074ec66bec744454b3988f85")


def verify_halted_contract():
    c = "d5d42f5b94be9ea9a60fad08ab532f6bc356df8324a32faffb672c5ef8121dce"
    head = "3e62543bac3e57b9f5708fa419125750b6ca1e29"
    run = api("actions/runs/46208420986")
    need(run["status"] == "completed" and run["conclusion"] == "failure"
         and run["head_sha"] == head and run["run_attempt"] == 1, "contract_run_not_halted")
    cohort_ref, cp, sp, halt = names(c)
    sealed = {"17-baseline"}
    failed = {"18-baseline"}
    previous = {f"{i:02}-{a}" for i in range(17) for a in ARMS} | {"17-candidate"}
    need(not ((sealed | failed | previous) & R2_FINAL_SLOTS)
         and len(sealed | failed | previous | R2_FINAL_SLOTS) == 48, "policy_unclaimed_scope")
    need(exact_ref(cohort_ref) == head and exact_ref(halt) == head, "contract_halt_pin")
    need(matching(cp) == {cp+slot:head for slot in sealed | failed}, "contract_claim_inventory")
    seals = matching(sp)
    need(len(seals) == len(sealed) and not matching(quarantine_prefix(c)), "contract_seal_inventory")
    for slot in sorted(sealed):
        verify_seal(c,slot,head,seals)
    check_artifact(c,"18-baseline",46208420986,15289360512,
                   "da2001c516a23b06865c3db768e77e0b0b4ceafbf42d80f07626d13c7dd017dd")


def verify_completed_r2():
    # New revision comparison; preserve all R2 normal and quarantine seals.
    # Same case IDs are intentional across revisions, never within a cohort.
    c = "f9dc62a048368e54023dcec50405caad80bcb62389569a329223ef4428fb5623"
    head = "050a4c35986267e09ba3e720d37d68cb4f7e3ece"
    run = api("actions/runs/46211428209")
    need(run["status"] == "completed" and run["conclusion"] == "success"
         and run["head_sha"] == head and run["run_attempt"] == 1, "r2_final_run_not_complete")
    cohort_ref, cp, sp, halt = names(c)
    isolated = {"20-candidate","22-candidate"}
    normal = R2_FINAL_SLOTS - isolated
    need(exact_ref(cohort_ref) == head and exact_ref(halt) is None, "r2_final_cohort_pin")
    need(matching(cp) == {cp+slot:head for slot in R2_FINAL_SLOTS}, "r2_final_claims")
    seals, qs, ts = matching(sp), matching(quarantine_prefix(c)), matching(transient_prefix(c))
    need(len(seals)==len(normal) and len(qs)==len(isolated) and not ts, "r2_final_seal_inventory")
    for slot in sorted(normal):
        verify_seal(c,slot,head,seals)
    for slot in sorted(isolated):
        verify_seal(c,slot,head,qs,quarantined=True)


def verify_completed_r3_focus():
    c = "d609f3a0824da34603c60d17fc5a76c1d95a43b3706bc397441330f6b4befc25"
    head = "a6b3bfe0700f8fc7d8512d9ea2e5c40a6c4a3bd7"
    run = api("actions/runs/46216933289")
    need(run["status"] == "completed" and run["conclusion"] == "success"
         and run["head_sha"] == head and run["run_attempt"] == 1, "r3_focus_not_complete")
    previous = R3_FOCUS_SLOTS | R3_REMAINDER_SEALED | R3_REMAINDER_FAILED | R3_MIXED_SEALED | R3_MIXED_FAILED
    need(len(previous)==36 and not (previous & R3_FINAL_SLOTS) and previous | R3_FINAL_SLOTS ==
         {f"{i:02}-{a}" for i in range(24) for a in ARMS}, "r3_full_scope")
    cohort_ref, cp, sp, halt = names(c)
    need(exact_ref(cohort_ref) == head and exact_ref(halt) is None, "r3_focus_cohort_pin")
    need(matching(cp) == {cp+slot:head for slot in R3_FOCUS_SLOTS}, "r3_focus_claims")
    seals, qs, ts = matching(sp), matching(quarantine_prefix(c)), matching(transient_prefix(c))
    need(len(seals)==len(R3_FOCUS_SLOTS) and not qs and not ts, "r3_focus_seal_inventory")
    for slot in sorted(R3_FOCUS_SLOTS):
        verify_seal(c,slot,head,seals)


def verify_halted_r3_remainder():
    c = "177ed66d697393203e0e1fbc93d5688da8a5d3b0d879f8afef5cbc2a3afd4c41"
    head = "da1e07dd6e2fde26ca67aea60c0fc39b76c71bdf"
    run = api("actions/runs/46225304966")
    need(run["status"]=="completed" and run["conclusion"]=="failure"
         and run["head_sha"]==head and run["run_attempt"]==1, "r3_remainder_not_halted")
    cohort_ref,cp,sp,halt = names(c)
    need(exact_ref(cohort_ref)==head and exact_ref(halt)==head, "r3_remainder_halt_pin")
    need(matching(cp)=={cp+slot:head for slot in R3_REMAINDER_SEALED|R3_REMAINDER_FAILED},
         "r3_remainder_claims")
    seals,qs,ts = matching(sp),matching(quarantine_prefix(c)),matching(transient_prefix(c))
    need(len(seals)==18 and not qs and not ts, "r3_remainder_seal_inventory")
    for slot in sorted(R3_REMAINDER_SEALED):
        verify_seal(c,slot,head,seals)
    check_artifact(c,"16-baseline",46225304966,15296929617,
                   "0de58d87ef755c6e068871f077793354d1a1ac8c69794ed0185614175ce3a2a1")


def verify_halted_r3_mixed():
    c = "708c3738dac45842774dfd64498c056b9300649ff36144734925d1c39146827c"
    head = "76d08fda278e677e9d66c2405ab07317ac06fd1f"
    run = api("actions/runs/46233202064")
    need(run["status"]=="completed" and run["conclusion"]=="failure"
         and run["head_sha"]==head and run["run_attempt"]==1, "r3_mixed_not_halted")
    cohort_ref,cp,sp,halt = names(c)
    need(exact_ref(cohort_ref)==head and exact_ref(halt)==head, "r3_mixed_halt_pin")
    need(matching(cp)=={cp+slot:head for slot in R3_MIXED_SEALED|R3_MIXED_FAILED},
         "r3_mixed_claims")
    seals,qs,ts = matching(sp),matching(quarantine_prefix(c)),matching(transient_prefix(c))
    need(len(seals)==2 and not qs and not ts, "r3_mixed_seal_inventory")
    for slot in sorted(R3_MIXED_SEALED):
        verify_seal(c,slot,head,seals)
    check_artifact(c,"17-baseline",46233202064,15298999130,
                   "1813a156201e933fb5ee85557c1512d5cfe689fc008fa46db41c1a2d573910c6")


def verify_completed_r3_final():
    c = "18cc451236fa20ce318416c7913dca2db99c8bbde395413ab3567e916dacf2a3"
    head = "cb41d2a86b8f7302f780f755fe4ea35d62964189"
    run = api("actions/runs/46238020604")
    need(run["status"]=="completed" and run["conclusion"]=="success"
         and run["head_sha"]==head and run["run_attempt"]==1, "r3_final_not_complete")
    cohort_ref,cp,sp,halt = names(c)
    need(exact_ref(cohort_ref)==head and exact_ref(halt) is None, "r3_final_cohort_pin")
    need(matching(cp)=={cp+slot:head for slot in R3_FINAL_SLOTS}, "r3_final_claims")
    seals,qs,ts=matching(sp),matching(quarantine_prefix(c)),matching(transient_prefix(c))
    isolated={"18-baseline"}
    normal=R3_FINAL_SLOTS-isolated
    need(len(seals)==len(normal) and len(qs)==len(isolated) and not ts, "r3_final_seal_inventory")
    for slot in sorted(normal):
        verify_seal(c,slot,head,seals)
    for slot in sorted(isolated):
        verify_seal(c,slot,head,qs,quarantined=True)


def verify_completed_r4_focus():
    c = "bc0737de3cae4233936e6eff9aa866be9afa8fb85ae7791c7ba37239618e8ce5"
    head = "7c0da7331c82ebd3b1e0dba3e9b84d75f5835ec9"
    run = api("actions/runs/46270529521")
    need(run["status"]=="completed" and run["conclusion"]=="success"
         and run["head_sha"]==head and run["run_attempt"]==1, "r4_focus_not_complete")
    need(len(R4_FOCUS_SLOTS)==12 and SLOTS=={f"{i:02}-candidate" for i in range(24)}-{"10-candidate","19-candidate"},"release_full_scope")
    cohort_ref,cp,sp,halt = names(c)
    need(exact_ref(cohort_ref)==head and exact_ref(halt) is None, "r4_focus_cohort_pin")
    need(matching(cp)=={cp+slot:head for slot in R4_FOCUS_SLOTS}, "r4_focus_claims")
    seals,qs,ts=matching(sp),matching(quarantine_prefix(c)),matching(transient_prefix(c))
    need(len(seals)==len(R4_FOCUS_SLOTS) and not qs and not ts, "r4_focus_seal_inventory")
    for slot in sorted(R4_FOCUS_SLOTS):
        verify_seal(c,slot,head,seals)


def verify_completed_r4_remainder():
    c="05da1766cdfc6699d94b85bd1ef1155ef66e2077239f5f022113fc471ce6d789"
    head="36e01c8a81dd8cea262648ff3b8357d616f54ba7"
    run=api("actions/runs/46279839858")
    need(run["status"]=="completed" and run["conclusion"]=="success" and run["head_sha"]==head and run["run_attempt"]==1,"r4_remainder_not_complete")
    slots={f"{i:02}-candidate" for i in range(24)}-R4_FOCUS_SLOTS
    cohort_ref,cp,sp,halt=names(c)
    need(exact_ref(cohort_ref)==head and exact_ref(halt) is None,"r4_remainder_cohort_pin")
    need(matching(cp)=={cp+slot:head for slot in slots},"r4_remainder_claims")
    seals,qs,ts=matching(sp),matching(quarantine_prefix(c)),matching(transient_prefix(c))
    need(len(seals)==12 and not qs and not ts,"r4_remainder_seal_inventory")
    for slot in sorted(slots):
        verify_seal(c,slot,head,seals)


def verify_completed_integrated_release():
    c="19b0177b65cbdae1165177ab34070da0180b52f9ec10d14c9ad5d67823f302e5"
    head="82d6d03f20256d2ce4b0f5c94bc862be7849f8e3"
    run=api("actions/runs/46430058145")
    need(run["status"]=="completed" and run["conclusion"]=="success" and run["head_sha"]==head and run["run_attempt"]==1,"integrated_release_not_complete")
    slots={f"{i:02}-candidate" for i in range(24)}
    cohort_ref,cp,sp,halt=names(c)
    need(exact_ref(cohort_ref)==head and exact_ref(halt) is None,"integrated_release_cohort_pin")
    need(matching(cp)=={cp+slot:head for slot in slots},"integrated_release_claims")
    seals,qs,ts=matching(sp),matching(quarantine_prefix(c)),matching(transient_prefix(c))
    need(len(seals)==24 and not qs and not ts,"integrated_release_seal_inventory")
    for slot in sorted(slots):
        verify_seal(c,slot,head,seals)


def verify_completed_r5_focus():
    c="9c0c738887e964ee613ee9dba22a857a4ec9cbb08fb45de107c70635439830b2"
    head="3dea929d79dbd21f424a0a7660b0edf1f9c0ac12"
    run=api("actions/runs/46453354281")
    need(run["status"]=="completed" and run["conclusion"]=="success" and run["head_sha"]==head and run["run_attempt"]==1,"r5_focus_not_complete")
    slots={"10-candidate","19-candidate"}
    need(not (slots & SLOTS) and slots | SLOTS == {f"{i:02}-candidate" for i in range(24)},"r5_disjoint_complete_scope")
    cohort_ref,cp,sp,halt=names(c)
    need(exact_ref(cohort_ref)==head and exact_ref(halt) is None,"r5_focus_cohort_pin")
    need(matching(cp)=={cp+slot:head for slot in slots},"r5_focus_claims")
    seals,qs,ts=matching(sp),matching(quarantine_prefix(c)),matching(transient_prefix(c))
    need(len(seals)==2 and not qs and not ts,"r5_focus_seal_inventory")
    for slot in sorted(slots):
        verify_seal(c,slot,head,seals)


def admit(root, ref):
    head, run = context(ref)
    pr=api("pulls/625")
    parent=api("pulls/624")
    need(pr["head"]["sha"]==CLI and pr["base"]["ref"]=="release/engine-0.7.3-integration" and pr["base"]["sha"]=="e7c260307de904e6ed8b60135929d2cef1a6cbc2" and pr["state"]=="open" and parent["head"]["sha"]=="e7c260307de904e6ed8b60135929d2cef1a6cbc2","r5_pr_head_drift")
    p = legacy.validate(load(root/"payload.json"))
    c, previous = validate_ref(p,ref)
    cohort_ref, _, _, halt = names(c)
    need(exact_ref(halt) is None, "cohort_halted")
    if previous is None:
        verify_unstarted_macos_predecessor()
        verify_failed_ubuntu_predecessor()
        verify_ci_pilot_predecessors()
        verify_completed_pilot()
        verify_completed_focus()
        verify_halted_remainder()
        verify_halted_unclaimed()
        verify_halted_isolated()
        verify_halted_contract()
        verify_completed_r2()
        verify_completed_r3_focus()
        verify_halted_r3_remainder()
        verify_halted_r3_mixed()
        verify_completed_r3_final()
        verify_completed_r4_focus()
        verify_completed_r4_remainder()
        verify_completed_integrated_release()
        verify_completed_r5_focus()
        need(exact_ref(cohort_ref) is None and not verify_existing(c,head), "existing_cohort")
        create_ref(cohort_ref,head)
        print(f"New diagnostic cohort claimed; all {len(SLOTS)} selected slots unclaimed")
    else:
        need(previous != run and exact_ref(cohort_ref) == head, "resume_cohort")
        current, prior = api(f"actions/runs/{run}"), api(f"actions/runs/{previous}")
        prior_ref = prior["head_branch"]
        need(prior["id"] == previous and prior["status"] == "completed" and prior["run_attempt"] == 1
             and prior["event"] == "push" and prior["head_sha"] == head
             and current["workflow_id"] == prior["workflow_id"]
             and (prior_ref == tag(p) or re.fullmatch(re.escape(tag(p))+r"-resume-[1-9][0-9]*", prior_ref)),
             "prior_run_not_proven_terminal")
        slots = verify_existing(c,head)
        need(len(slots) < len(SLOTS), "all_slots_already_sealed")
        print(f"Resume admitted; {len(slots)} sealed, {len(SLOTS)-len(slots)} unclaimed; no replay")


def position(shard, step):
    need(type(shard) is int and 0 <= shard < 8 and type(step) is int and 0 <= step < 6, "slot_index")
    i = shard*3 + step//2
    order = tuple(ARMS) if i%2 == 0 else tuple(reversed(ARMS))
    arm = order[step%2]
    return i, arm, f"{i:02}-{arm}"


def pins(root, build_path, ref, shard, step):
    p = legacy.validate(load(root/"payload.json"))
    c, previous = validate_ref(p,ref)
    b, pre = build_check(build_path), load(root/"preflight.json")
    need(pre["tag"] == tag(p) and pre["request_count"] == 24 and len(pre["hashes"]) == 24
         and pre["measurement_policy"] == POLICY, "preflight_pin")
    i, arm, slot = position(shard,step)
    need(slot in SLOTS, "diagnostic_slot_scope")
    row, a = p["questions"][i], b["arms"][arm]
    config = root/"configs"/(row["source_id"]+".json")
    need(sha(config.read_bytes()) == pre["config_hashes"][row["source_id"]], "config_drift")
    return p,b,c,previous,i,arm,slot,{"case_id":row["case_id"],"arm":arm,"slot":slot,
        "request_sha256":pre["hashes"][i],"binary_sha256":a["binary_sha256"],
        "config_sha256":pre["config_hashes"][row["source_id"]],"measurement_policy":POLICY}


def output(name,value):
    path = Path(os.environ["GITHUB_OUTPUT"])
    with path.open("a") as f:
        f.write(f"{name}={value}\n")


def claim(root, build, ref, shard, step):
    head, run = context(ref)
    _,_,c,previous,_,_,slot,reservation = pins(root,build,ref,shard,step)
    cohort_ref, prefix, _, halt = names(c)
    need(exact_ref(cohort_ref) == head and exact_ref(halt) is None, "cohort_admission")
    name = prefix+slot
    existing = exact_ref(name)
    if existing is not None:
        need(previous is not None and existing == head, "duplicate_slot")
        normal = matching(names(c)[2]+slot+"-")
        isolated = matching(quarantine_prefix(c)+slot+"-")
        transient = matching(transient_prefix(c)+slot+"-")
        need(len(normal)+len(isolated)+len(transient)==1,"claimed_slot_not_uniquely_sealed")
        if isolated:
            verify_seal(c,slot,head,isolated,quarantined=True)
        elif transient:
            verify_seal(c,slot,head,transient,transient=True)
        else:
            verify_seal(c,slot,head,normal)
        output("run","false")
        print("Already sealed; skipping immutable slot "+slot)
        return
    # Content rejection is case-local, but repeated terminal outages are a
    # separate circuit breaker. Do not spend another generation on an outage.
    if len(matching(transient_prefix(c))) >= POLICY["max_isolated_transient_failures"]:
        halt_cohort(c,head)
        raise HoldError("transient_circuit_open")
    create_ref(name,head)
    path = root/"raw"/slot
    path.mkdir(mode=0o700,parents=True)
    save(path/"reservation.json", {**reservation,"cohort":c,"tag":ref,"run_id":run,
        "head":head,"claim":name,"attempt":1,"shard":shard,"step":step})
    output("run","true")
    output("slot",slot)
    output("artifact",artifact_name(c,slot,run))
    print("Claimed previously unexecuted slot "+slot)


ISOLATED = "quarantined_provider_failure"
SEALED_TERMINAL = TERMINAL

def terminal_observation(stdout, telemetry_raw, rc, obs):
    data=json.loads(stdout)
    need(data["schema_version"]=="reason-cli-output-v1" and data["command"]=="ask","cli_envelope")
    result=data["result"]
    report=result.get("usage") or (result.get("partial_diagnostics") or {}).get("usage")
    need(type(report) is dict and report.get("token_accounting") is None,"unexpected_accounting_policy")
    need(all(report["budget"].get(k)==v for k,v in CAPS.items()),"cli_budget_pin")
    used=report["run"]
    need(used["tracked_from_session_start"] is True and all(type(used.get(k)) is int and used[k]>=0 for k in USAGE_FIELDS),"unknown_usage")
    usage={k:used[k] for k in USAGE_FIELDS}
    need(usage["model_calls"]<=CAPS["max_model_calls"] and usage["output_tokens"]<=CAPS["max_output_tokens"]
         and usage["total_tokens"]<=CAPS["max_total_tokens"] and usage["input_tokens"]+usage["output_tokens"]==usage["total_tokens"],"usage_ceiling")
    events=[json.loads(x) for x in telemetry_raw.splitlines() if x.strip()]
    need(len(events)%3==0,"attempt_event_missing")
    seen=set()
    for pos in range(0,len(events),3):
        call=events[pos].get("call_id")
        need(type(call) is str and bool(call) and call not in seen,"duplicate_call")
        seen.add(call)
        for row,name in zip(events[pos:pos+3],("attempt_start","http_headers","http_response")):
            need(row.get("schema_version")=="reason-google-attempt-telemetry-v1" and row.get("event")==name
                 and row.get("model")==MODEL and row.get("call_id")==call and type(row.get("attempt")) is int
                 and row["attempt"]==1 and not row.get("error_class"),"unaccounted_or_retry_http")
            if name!="attempt_start": need(row.get("status_code")==200,"non200_http")
    need(len(seen)==usage["provider_attempts"] and len(seen)<=2*CAPS["max_model_calls"],"attempt_accounting")
    obs.update(usage=usage,telemetry={"http_attempts":len(seen),"actual_total_tokens":usage["total_tokens"],"retries":0,"pacing_interval_ms":POLICY["minimum_request_interval_ms"]},answer_status=None)
    final=result.get("finalization")
    if rc==0 and result.get("status")!="failed":
        need(type(final) is dict and type(final.get("text")) is str and type(final.get("status")) is str
             and usage["model_calls"]>0 and usage["provider_attempts"]>0,"display_missing")
        obs.update(status="complete",final_sha256=sha(final["text"].encode()),answer_status=final["status"])
        return
    need(rc==1 and result.get("status")=="failed" and final is None,"nonterminal_failure")
    failure=result.get("failure") or {}
    cls,message=failure.get("failure_class"),failure.get("message","")
    expected={f"{name} budget exhausted ({CAPS[key]}/{CAPS[key]})":usage[field]==CAPS[key]
              for name,key,field in [("output-token","max_output_tokens","output_tokens"),("total-token","max_total_tokens","total_tokens"),("model call","max_model_calls","model_calls")]}
    if cls=="usage_budget_exceeded" and expected.get(message,False): status="budget_exhausted"
    elif cls=="protocol" and (failure.get("model_output_diagnostic") or {}).get("origin")=="local_model_output_decode":status="local_decode_failed"
    else: raise HoldError("global_stop_failure")
    obs.update(status=status,failure_class=cls)


# Renewed from the same project's billing-disabled gcloud attestation; key
# fingerprint and provider credentials remain CI-only and unchanged.
BILLING_CHECKED_UTC = POLICY["billing_checked_utc"]
BILLING_EXPIRES_UTC = POLICY["billing_expires_utc"]


def require_resume_window(now=None):
    now = now if now is not None else datetime.datetime.now(datetime.timezone.utc)
    need(now >= datetime.datetime.fromisoformat(POLICY["resume_not_before_utc"]),
         "provider_retry_after_not_elapsed")


def wait_for_resume():
    # No credentials, model metadata or generation during this bounded wait.
    deadline = datetime.datetime.fromisoformat(POLICY["resume_not_before_utc"])
    remaining = (deadline-datetime.datetime.now(datetime.timezone.utc)).total_seconds()
    need(remaining<=3600,"provider_retry_after_wait_too_long")
    if remaining>0:
        print("Waiting without provider access until "+deadline.isoformat(),flush=True)
        time.sleep(remaining+1)
    require_resume_window()

def billing(key):
    expected = os.environ.pop("ENGINE620_GEMINI_KEY_SHA256","")
    need(re.fullmatch(HEX,expected) is not None and
         hmac.compare_digest(hashlib.sha256(key.encode()).hexdigest(),expected),
         "billing_project_key_mismatch")
    need(datetime.datetime.fromisoformat(BILLING_CHECKED_UTC) <= datetime.datetime.now(datetime.timezone.utc)
         < datetime.datetime.fromisoformat(BILLING_EXPIRES_UTC), "billing_attestation_expired")
    require_resume_window()
    url = "https://generativelanguage.googleapis.com/v1beta/models/"+MODEL
    opener = urllib.request.build_opener(legacy.NoRedirect())
    request = urllib.request.Request(url,headers={"x-goog-api-key":key,"Accept":"application/json"})
    try:
        with opener.open(request,timeout=20) as response:
            need(response.status==200 and response.geturl()==url,"metadata_origin")
            raw=response.read(1000001)
            need(len(raw)<=1000000,"metadata_size")
            need(json.loads(raw).get("name")=="models/"+MODEL,"model_metadata_mismatch")
    except urllib.error.HTTPError as exc:
        raise HoldError("gemini_metadata_http_"+str(exc.code)) from None
    return {"billing_gate":"PASS","project_billing_disabled_at_attestation":True,
             "credential_bound_to_verified_project":True,"fixed_model_available":True,
             "billing_checked_utc":BILLING_CHECKED_UTC,"billing_expires_utc":BILLING_EXPIRES_UTC,
             "measurement_policy":POLICY}


def interrupt(_sig,_frame):
    raise InterruptedError("runner_cancelled")


def run_cli(args, path, key):
    home=path/"home"
    home.mkdir(mode=0o700)
    fd1=os.open(path/"stdout.json",os.O_WRONLY|os.O_CREAT|os.O_EXCL|os.O_NOFOLLOW,0o600)
    fd2=os.open(path/"stderr.log",os.O_WRONLY|os.O_CREAT|os.O_EXCL|os.O_NOFOLLOW,0o600)
    rc=None
    with os.fdopen(fd1,"wb") as stdout, os.fdopen(fd2,"wb") as stderr:
        child=None
        try:
            child=subprocess.Popen(args,cwd=home,stdin=subprocess.DEVNULL,stdout=stdout,stderr=stderr,
                start_new_session=True,env={"HOME":str(home),"TMPDIR":str(home),"PATH":os.environ["PATH"],
                "GEMINI_API_KEY":key,"NO_COLOR":"1","NO_PROXY":"127.0.0.1",
                "REASON_GOOGLE_MIN_REQUEST_INTERVAL_MS":str(POLICY["minimum_request_interval_ms"]),
                "REASON_GOOGLE_ATTEMPT_TELEMETRY_PATH":str((path/"google-attempts.jsonl").resolve())})
            rc=child.wait(timeout=SLOT_TIMEOUT)
        finally:
            if child is not None and child.poll() is None:
                os.killpg(child.pid,signal.SIGKILL)
                child.wait()
            for f in (stdout,stderr):
                f.flush()
                os.fsync(f.fileno())
    return rc


def execute(root,build,ref,shard,step):
    head,run=context(ref)
    p,b,c,_,i,arm,slot,reservation=pins(root,build,ref,shard,step)
    path=root/"raw"/slot
    existing=load(path/"reservation.json")
    need(existing=={**reservation,"cohort":c,"tag":ref,"run_id":run,
        "head":head,"claim":names(c)[1]+slot,"attempt":1,"shard":shard,"step":step}, "claim_receipt")
    need(not (path/"started.json").exists() and not (path/"observation.json").exists(), "duplicate_execution")
    need("GH_TOKEN" not in os.environ and "GITHUB_TOKEN" not in os.environ, "write_token_in_live_step")
    key=os.environ.pop("GEMINI_API_KEY","")
    need(bool(key),"credential")
    obs={**existing,"status":"incomplete","exit_code":None,"usage":None}
    began=time.monotonic()
    try:
        save(path/"billing.json",billing(key))
        print("Billing-disabled project key matched; current model metadata PASS",flush=True)
        save(path/"started.json",{"state":"launch_committed","time_utc":utc_now(),"run_id":run,"slot":slot})
        (path/"google-attempts.jsonl").touch(exist_ok=False)
        rc=run_cli(argv(root,b,p["questions"][i],arm,i),path,key)
        obs["exit_code"]=rc
        stdout=(path/"stdout.json").read_bytes()
        stderr=(path/"stderr.log").read_bytes()
        terminal_observation(stdout,(path/"google-attempts.jsonl").read_bytes(),rc,obs)
    finally:
        for f in ("stdout.json","stderr.log","google-attempts.jsonl"):
            if (path/f).is_file():
                obs[{"stdout.json":"stdout_sha256","stderr.log":"stderr_sha256","google-attempts.jsonl":"google_attempts_sha256"}[f]]=sha((path/f).read_bytes())
        obs["elapsed_ms"]=round((time.monotonic()-began)*1000)
        save(path/"observation.json",obs)
    need(obs["status"] in SEALED_TERMINAL,"slot_unsealed")
    print(f"Slot {slot}: {obs['status']} (no observation replay)")


def verify_cert():
    der=subprocess.check_output(["openssl","x509","-in",str(CERT),"-outform","DER"])
    need(sha(der)==CERT_SHA,"recipient_pin")
    subprocess.run(["openssl","x509","-in",str(CERT),"-checkend","21600","-noout"],check=True,capture_output=True)


def encrypt(root,shard,step):
    _,_,slot=position(shard,step)
    path=root/"raw"/slot
    verify_cert()
    files=[f for f in ("reservation.json","billing.json","started.json","stdout.json","stderr.log","google-attempts.jsonl","observation.json") if (path/f).is_file()]
    need("reservation.json" in files,"missing_reservation")
    target=root/(slot+".cms")
    fd=os.open(target,os.O_WRONLY|os.O_CREAT|os.O_EXCL|os.O_NOFOLLOW,0o600)
    with os.fdopen(fd,"wb") as out:
        tar=subprocess.Popen(["tar","-czf","-","-C",str(path),*files],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL)
        try:
            cp=subprocess.run(["openssl","cms","-encrypt","-binary","-aes256","-outform","DER",str(CERT)],
                              stdin=tar.stdout,stdout=out,stderr=subprocess.DEVNULL,timeout=60)
            tar.stdout.close()
            need(cp.returncode==0 and tar.wait(timeout=30)==0,"encryption_failed")
            out.flush()
            os.fsync(out.fileno())
        finally:
            if tar.poll() is None:
                tar.kill()
                tar.wait()
    need(target.stat().st_size>0,"empty_encrypted_evidence")
    # A truncated CMS must never acquire a terminal evidence seal.
    subprocess.run(["openssl","cms","-cmsout","-inform","DER","-in",str(target),"-noout"],
                   check=True,capture_output=True,timeout=30)
    save(root/(slot+".encrypted.json"), {"sha256":sha(target.read_bytes()),
         "file_hashes":{f:sha((path/f).read_bytes()) for f in files}})


def halt_cohort(c,head):
    halt=names(c)[3]
    existing=exact_ref(halt)
    if existing is None:
        create_ref(halt,head)
    else:
        need(existing==head,"halt_pin")


def seal(root,ref,shard,step,artifact,artifact_digest):
    head,run=context(ref)
    c,_,_=ref_info(ref)
    _,_,slot=position(shard,step)
    path=root/"raw"/slot
    try:
        reservation=load(path/"reservation.json")
        obs=load(path/"observation.json")
        need(all(obs.get(k)==v for k,v in reservation.items()) and reservation["run_id"]==run
             and reservation["head"]==head and reservation["slot"]==slot and obs["status"] in SEALED_TERMINAL,
             "unsealed_terminal")
        need(exact_ref(names(c)[1]+slot)==head,"claim_pin")
        for f,key in (("stdout.json","stdout_sha256"),("stderr.log","stderr_sha256"),("google-attempts.jsonl","google_attempts_sha256")):
            need(sha((path/f).read_bytes())==obs[key],"evidence_drift")
        # Revalidate all accounting and terminal classification independently of the saved status.
        checked={}
        terminal_observation((path/"stdout.json").read_bytes(),(path/"google-attempts.jsonl").read_bytes(),obs["exit_code"],checked)
        need(all(obs.get(k)==v for k,v in checked.items()),"terminal_drift")
        gate=load(path/"billing.json")
        need(gate.get("project_billing_disabled_at_attestation") is True
             and gate.get("credential_bound_to_verified_project") is True and gate.get("fixed_model_available") is True
             and gate.get("billing_checked_utc")==BILLING_CHECKED_UTC
             and gate.get("billing_expires_utc")==BILLING_EXPIRES_UTC
             and gate.get("measurement_policy")==POLICY and (path/"started.json").is_file(), "billing_evidence")
        zip_digest=artifact_digest.removeprefix("sha256:")
        need(re.fullmatch(r"[1-9][0-9]*",artifact) is not None and re.fullmatch(HEX,zip_digest) is not None,"artifact_id")
        check_artifact(c,slot,run,int(artifact),zip_digest)
        encrypted=root/(slot+".cms")
        need(encrypted.is_file() and encrypted.stat().st_size>0,"encrypted_evidence_missing")
        digest=sha(encrypted.read_bytes())
        ready=load(root/(slot+".encrypted.json"))
        files=("reservation.json","billing.json","started.json","stdout.json","stderr.log","google-attempts.jsonl","observation.json")
        need(ready=={"sha256":digest,"file_hashes":{f:sha((path/f).read_bytes()) for f in files}}, "encryption_proof")
        ordinary=names(c)[2]+slot+"-"
        isolated=quarantine_prefix(c)+slot+"-"
        transient=transient_prefix(c)+slot+"-"
        need(not matching(ordinary) and not matching(isolated) and not matching(transient),"duplicate_seal")
        if obs["status"]==ISOLATED:
            scope=obs["quarantine"]["scope"]
            need(scope in ("content","transient"),"quarantine_scope")
            namespace=quarantine_prefix(c) if scope=="content" else transient_prefix(c)
            limit=POLICY["max_isolated_content_failures" if scope=="content" else "max_isolated_transient_failures"]
            need(len(matching(namespace)) < limit,"quarantine_limit")
            prefix=namespace+slot+"-"
        else:
            prefix=ordinary
        create_ref(prefix+f"{run}-{artifact}-{digest}-{zip_digest}",head)
        print(("Immutable quarantine seal created for " if obs["status"]==ISOLATED else
               "Immutable evidence seal created for ")+slot)
    except BaseException:
        halt_cohort(c,head)
        raise


def cooldown(root,shard,step):
    _,_,slot=position(shard,step)
    obs=load(root/"raw"/slot/"observation.json")
    need(obs["status"] in SEALED_TERMINAL,"cooldown_terminal")
    time.sleep(120 if obs["status"]==ISOLATED else 60)


def final_audit(root,ref):
    head,run=context(ref)
    p=legacy.validate(load(root/"payload.json"))
    c,_=validate_ref(p,ref)
    slots=verify_existing(c,head)
    need(slots==SLOTS,"incomplete_cohort")
    verify_completed_r3_focus()
    verify_halted_r3_remainder()
    verify_halted_r3_mixed()
    verify_completed_r3_final()
    verify_completed_r4_focus()
    verify_completed_r4_remainder()
    verify_completed_integrated_release()
    verify_completed_r5_focus()
    content=len(matching(quarantine_prefix(c)))
    transient=len(matching(transient_prefix(c)))
    isolated=content+transient
    summary=(f"All {len(slots)} selected slots attempted; {len(slots)-isolated} accounted terminal seals; "
             f"{content} content rejections; {transient} transient failures. "
             "R3/R4 observations remain immutable; this is the disjoint remaining R5 development cohort; score both sealed cohorts together only after adjudication. "
             "Measurement inventory complete; independent quality/score acceptance is not implied.")
    print(summary)
    if isolated:
        print("::warning::Quarantined observations require separate review; no successful answers inferred.")
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"],"a") as f:
            f.write(summary+"\n")


def main():
    os.umask(0o077)
    signal.signal(signal.SIGTERM,interrupt)
    signal.signal(signal.SIGINT,interrupt)
    parser=argparse.ArgumentParser()
    sub=parser.add_subparsers(dest="cmd",required=True)
    t=sub.add_parser("pack");t.add_argument("prepared",type=Path);t.add_argument("output",type=Path)
    sub.add_parser("entitlement")
    sub.add_parser("wait_for_resume")
    for action in ("stage","admit","preflight","claim","execute","seal","encrypt","cooldown","final_audit"):
        t=sub.add_parser(action);t.add_argument("root",type=Path)
        if action in ("preflight","claim","execute"):t.add_argument("build",type=Path)
        if action not in ("encrypt","cooldown"):t.add_argument("ref")
        if action in ("claim","execute","seal","encrypt","cooldown"):
            t.add_argument("shard",type=int);t.add_argument("step",type=int)
        if action=="seal":
            t.add_argument("artifact");t.add_argument("artifact_digest")
    a=parser.parse_args()
    kwargs=vars(a);cmd=kwargs.pop("cmd")
    if cmd=="entitlement":
        key=os.environ.pop("GEMINI_API_KEY","")
        need(bool(key),"credential")
        billing(key)
        print("Verified project key and model metadata; no generation")
    else:
        globals()[cmd](**kwargs)


if __name__=="__main__":
    try:
        main()
    except BaseException as e:
        # Only a fixed diagnostic class, never provider contents or credentials.
        print("HOLD ("+(str(e) if isinstance(e,HoldError) else type(e).__name__)+")",file=sys.stderr)
        sys.exit(2)
