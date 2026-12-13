"""Verify the retired research evidence and exact active workflow, without provider access."""
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ARCHIVE = ROOT / 'evaluation/engine080-scoped-feasibility-v1'
MANIFESTS = {
    48078792748: 'bf578de3f4804af1783b44ce0abf6b2eb1fd01d949c59a509c323cff6c88922d',
    48086622516: '30f88d08d6d9f0650f651a504e44259e5c06ed3ad3ae2080b447c8333a17be30',
    48438802823: '9a112c387d7224805a5c7b7186cc3075f0add1f1294a1e41e9dbc323dbfed77c',
}

def sha(data):
    return hashlib.sha256(data).hexdigest()

def require(ok, message):
    if not ok:
        raise ValueError(message)

def verify(root=ROOT):
    archive = root / ARCHIVE.relative_to(ROOT)
    for run, expected in MANIFESTS.items():
        directory = archive / f'live-observation-{run}'
        raw = (directory / 'manifest.json').read_bytes()
        require(sha(raw) == expected, f'{run}: manifest changed')
        data = json.loads(raw)
        require(data['run_id'] == run, f'{run}: wrong run identity')
        actual = {str(p.relative_to(directory)) for p in directory.rglob('*')
                  if p.is_file()} - {'manifest.json'}
        require(actual == set(data['files']), f'{run}: archive file set changed')
        for name, digest in data['files'].items():
            require(sha((directory / name).read_bytes()) == digest, f'{run}: {name} changed')
    for name, expected in {
        'cases.json': 'c026a82d0cf1312856d3a2b9e4a001286a0159057b33f5f9258d8fceaade2b5c',
        'pins.json': '573d8d9b958850403a6bd95d69ac8a9d0d159540431c46873f3affbfc4343ea4',
        'pins-v2.json': '9c4f07dfee74c1fc6b23dcf4f98ac4a9d2e392140a3268fa8a9b717cd8579456',
        'pins-v3.json': '66d894a6ebd10eb2d6b4bc0729a5f727a19e6aee4a1b92243a3e9ecf3e5f0817',
    }.items():
        require(sha((archive / name).read_bytes()) == expected, f'{name} changed')
    frozen = (archive / 'frozen-workflow.txt').read_bytes()
    require(sha(frozen) == '1692b189db13fd64041f11411f30cacba2cb6424c1f9c9ba8aea2b28a9e3aa57', 'frozen workflow changed')
    active = (root / '.github/workflows/google-quota-single-probe.yml').read_bytes()
    if sha(active) == '1832820121aa192c25fccfebf23ba893dba476d7b636f92925e615026a52f86d':
        active = active.split(b'\n\n  cli060-gemini-schema-development-v1:\n', 1)[0].replace(b'          - cli060-gemini-schema-development-v1\n', b'', 1)
    if sha(active) == 'fd8828fdcd50caa6573d68f7d747b61babcadf06fe632b809dd0eb76a9b508de':
        active = active.split(b'\n\n  cli060-product-pair-google-p04-p06-v1:\n', 1)[0].replace(b'          - cli060-product-pair-google-p04-p06-v1\n', b'', 1)
    if sha(active) == '0bfbf6cd31ae6eea6e90c48ecae25dcfadb4d126c120a8fdcf243e7f240b3d61':
        active = active.split(b'\n\n  cli060-product-pair-google-next-remainder-v1:\n', 1)[0].replace(b'          - cli060-product-pair-google-next-remainder-v1\n', b'', 1)
    if sha(active) == '44422bdd964a6837ce1822a18901b3cf1159783a1d563acb1a9f0a419da07a0e':
        active = active.split(b'\n\n  cli060-product-pair-google-next-v1:\n', 1)[0].replace(b'          - cli060-product-pair-google-next-v1\n', b'', 1)
    if sha(active) == 'b332cd517ff39fa785adcf6ff33cfd8b1702b78b094b3af1a2bcca3418e4db5a':
        active = active.split(b'\n\n  cli060-product-pair-google-first-remainder-v1:\n', 1)[0].replace(b'          - cli060-product-pair-google-first-remainder-v1\n', b'', 1)
    if sha(active) == '5ec84bb020a353cf2ec453252de4770b24a57a6082fdaf3dda44b67bb09d5aee':
        active = active.split(b'\n\n  cli060-product-pair-google-first-v1:\n', 1)[0].replace(b'          - cli060-product-pair-google-first-v1\n', b'', 1)
    if sha(active) == 'b8ea46e723e008b97f22a8b7726690c700ab70fc2f2bd924e535224f2f8e9df2':
        active = active.split(b'\n\n  cli060-product-pair-offline-v1:\n', 1)[0].replace(b'          - cli060-product-pair-offline-v1\n', b'', 1)
    if sha(active) == '6f317788313d5ea518d841c5f7cfbbd5482a05c79c63caa310e55b4a2657f6e4':
        active = active.split(b'\n\n  cli060-ordinary-live-groq-development-d12-v1:\n', 1)[0].replace(b'          - cli060-ordinary-live-groq-development-d12-v1\n', b'', 1)
    if sha(active) == '3c324d64297a28dc0e8cd5fad08614717845c028cab771a90d87447d257a92ba':
        active = active.split(b'\n\n  cli060-ordinary-live-groq-development-remainder-v1:\n', 1)[0].replace(b'          - cli060-ordinary-live-groq-development-remainder-v1\n', b'', 1)
    if sha(active) == 'be211021fef736d6b97ccb684a48ca5335fc35f86ae14183e5177baee31b7ab1':
        active = active.split(b'\n\n  cli060-ordinary-live-groq-development-v1:\n', 1)[0].replace(b'          - cli060-ordinary-live-groq-development-v1\n', b'', 1)
    if sha(active) == '4e4af53c404b7d35c4c985f80a2ca27f0df82ab655f2ff7190b01f1393387d6a':
        active = active.split(b'\n\n  cli060-ordinary-live-groq-negative-recovery:\n', 1)[0].replace(b'          - cli060-ordinary-live-groq-negative-recovery\n', b'', 1)
    if sha(active) == 'e528e4a475833bb122ed339eef118fd884df1c156596e28e6c4e8e700f2a2dfc':
        active = active.split(b'\n\n  cli060-ordinary-live-groq-free-confirmed:\n', 1)[0].replace(b'          - cli060-ordinary-live-groq-free-confirmed\n', b'', 1)
    if sha(active) == 'c66b3afc024f93d263f8443ce6da4022a219e1878e9e25e8121110f6bde09e87':
        active = active.split(b'\n\n  cli060-ordinary-live-smoke-v1-retry:\n', 1)[0].replace(b'          - cli060-ordinary-live-smoke-v1-retry\n', b'', 1)
    if sha(active) == 'ea1243aa10f433c1a297fc46c45f8e194b7017ef03fd91eca85c815d156c6fad':
        active = active.split(b'\n\n  cli060-ordinary-live-smoke-v1:\n', 1)[0].replace(b'          - cli060-ordinary-live-smoke-v1\n', b'', 1)
    if sha(active) == 'd138ce23c6ce15d1f48812090e32ba933c50c062047d6e62e0d986b3f90886bf':
        active = active.split(b'\n  engine080-version-paired-translation-final:\n', 1)[0].replace(b'          - engine080-version-paired-translation-final\n', b'', 1)
    if sha(active) == 'b27bf0505bdbbab2d348e52ed005b8f83a8201cd0c8ba6f65425bbd7fdbd6a92':
        active = active.split(b'\n  engine080-version-paired-groq-recovery:\n', 1)[0].replace(b'          - engine080-version-paired-groq-recovery\n', b'', 1)
    if sha(active) == '98b52945de43651fa15c72b2d25308b01432b383f822ced4e9fe1b842cd2b2f2':
        active = active.split(b'\n  engine080-version-paired-groq-resume:\n', 1)[0].replace(b'          - engine080-version-paired-groq-resume\n', b'', 1)
    if sha(active) == '17793136bd9a8a9b71c048d3fb15ca2d87d8113eba54051f2c5f40d37f0a332e':
        active = active.split(b'\n  engine080-version-paired:\n', 1)[0].replace(b'          - engine080-version-paired\n', b'', 1)
    if sha(active) == '78f562decdeee9c464a25f230bfcb3a6a437a181506105e7f680127fd9983f02':
        active = active.split(b'\n  existing-sufficiency-080-audited-groq120b:\n', 1)[0].replace(b'          - existing-sufficiency-080-audited-groq120b\n', b'', 1)
    if sha(active) == 'bf111912e262ea63aeca1103bdd3a884e1b83ff178e16e16954323bce9fe338c':
        active = active.split(b'\n  existing-sufficiency-080-causal-groq120b-strict:\n', 1)[0].replace(b'          - existing-sufficiency-080-causal-groq120b-strict\n', b'', 1)
    if sha(active) == 'b0c8a7b4a3a00aae819019b67e24b386cba787e4c2ad4b412636f486c3d084b4':
        active = active.split(b'\n  existing-sufficiency-080-causal-groq120b:\n', 1)[0].replace(b'          - existing-sufficiency-080-causal-groq120b\n', b'', 1)
    if sha(active) == '3321e1c24f47e6891dca1856e9d30d093fd6a1c6917d90f44b972d8be54fa81d':
        active = active.split(b'\n  existing-sufficiency-080-causal-flash36:\n', 1)[0].replace(b'          - existing-sufficiency-080-causal-flash36\n', b'', 1)
    if sha(active) == 'e6039afe9c4d263d5e2fac46ff2ebe5f902d70eb0dcd9e4dcdfca2734e712340':
        active = active.split(b'\n  existing-sufficiency-080-causal-generate-probe:\n', 1)[0].replace(b'          - existing-sufficiency-080-causal-generate-probe\n', b'', 1)
    if sha(active) == '0388b83b0f2733a2c3ed2b96f2f3f4171f7263ea1f9f8494169a6210c1eb93f1':
        active = active.split(b'\n  existing-sufficiency-080-causal-flash38:\n', 1)[0].replace(b'          - existing-sufficiency-080-causal-flash38\n', b'', 1)
    if sha(active) == 'd04eec4c1f9082d1ffb3f19a423a6f88029f616e2b876a20a0e1c70808dedb99':
        active = active.split(b'\n  existing-sufficiency-080-causal-hydrogen:\n', 1)[0].replace(b'          - existing-sufficiency-080-causal-hydrogen\n', b'', 1)
    if sha(active) == 'c12b506e61a3133e6987984af29ca8363750cd0a1de6409b87d71a373501d94c':
        active = active.split(b'\n  existing-sufficiency-080-causal:\n', 1)[0].replace(b'          - existing-sufficiency-080-causal\n', b'', 1)
    if sha(active) == '6ecf78c2814e64134ee06d18318ad44b1b9ab9d809ebd6c4128b1f80b07ea6a0':
        active = active.split(b'\n  existing-sufficiency-080-audited-recovery:\n', 1)[0].replace(b'          - existing-sufficiency-080-audited-recovery\n', b'', 1)
    if sha(active) == 'fdb40253d81bdfc40404e0b25f719fe48029abb9a895d3d5a3e6cc57d70a8e23':
        active = active.split(b'\n  existing-sufficiency-080-audited-remainder:\n', 1)[0].replace(b'          - existing-sufficiency-080-audited-remainder\n', b'', 1)
    if sha(active) == '020f04a0551bc33719f3749f529c3d4f7ab47bba8f2f12d10d6170da4907b9b5':
        active = active.split(b'\n  existing-sufficiency-080-audited:\n', 1)[0].replace(b'          - existing-sufficiency-080-audited\n', b'', 1)
    if sha(active) == '9b8d5f1b789c2e971a1da49ea5bb8095a95617dfbd44c17b215f7c72f770f7d6':
        active = active.split(b'\n  existing-sufficiency-080-complex:\n', 1)[0].replace(b'          - existing-sufficiency-080-complex\n', b'', 1)
    if sha(active) == '8a742c8c802d851d96addfe7c3b559394634bd508ce3d28bb775c3369da88585':
        active = active.split(b'\n  existing-sufficiency-080-expanded:\n', 1)[0].replace(b'          - existing-sufficiency-080-expanded\n', b'', 1)
    if sha(active) == '582563521256e4f9458ed89a316e50c77dd7fa31736c4704f42253c6807076df':
        active = active.split(b'\n  existing-sufficiency-080-v2:\n', 1)[0].replace(b'          - existing-sufficiency-080-v2\n', b'', 1)
    if sha(active) == '587102ba65f0b71e5354fe35428e19e90caddb20388515c24915ce37d17ece44':
        active = active.split(b'\n  existing-sufficiency-080-remainder:\n', 1)[0].replace(b'          - existing-sufficiency-080-remainder\n', b'', 1)
    if sha(active) == 'e5d9048a1860200eed9299e126018b1c0e242525e557bb1bf2059b4aaac6d535':
        active = active.split(b'\n  existing-sufficiency-080:\n', 1)[0].replace(b'          - existing-sufficiency-080\n', b'', 1)
    require(sha(active) == 'e28ee79c5b8318286ddcd381125354c4836cd385ad670a14781903181e93c782', 'active workflow differs from reviewed pre-experiment definition')
    require(not (root / 'crates/reasoning-harness-core/src/scoped_contract.rs').exists(), 'experimental API restored')
    require(not (root / 'crates/reasoning-harness-cli/examples/engine080_scoped_feasibility.rs').exists(), 'experimental executable restored')
    require(not (archive / 'live.py').exists(), 'retired live runner restored')

if __name__ == '__main__':
    verify()
    print('Verified all three scoped observation archives and retired routes')
