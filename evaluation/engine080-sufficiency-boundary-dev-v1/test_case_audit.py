"""Offline integrity checks for the prospective, developer-reviewed gold revision."""
import hashlib
import json
from pathlib import Path
import unittest

HERE = Path(__file__).resolve().parent
REVIEW = HERE / 'audited-cases-v1-review.json'
AUDITED = HERE / 'audited-cases-v1.json'


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


class CaseAuditTests(unittest.TestCase):
    def test_originals_and_observations_are_preserved(self):
        review = json.loads(REVIEW.read_text())
        expected = {
            'cases.json': '51c41c88f346534fb12773d2241313d71b32ac7ae305716a08ba265cf0a81bd5',
            'expanded-cases.json': 'b808d5cd29a48f582fdb78883d950b3af05f0e2b407d4f5088a52718304723ce',
            'complex-cases.json': '8af58b62178c5c49ac6b4364dbf6824fd36acd94be27e1fc10ded85bb13e9af7',
        }
        self.assertEqual(review['source_files'], expected)
        for file, sha in expected.items():
            self.assertEqual(digest(HERE / file), sha)
        archive = HERE / 'live-observation-48558500019'
        manifest = archive / 'manifest.json'
        self.assertEqual(digest(manifest), '0ecb9e7b03c026e05c5d8f4c1d8748a0e09a510bbd353e7a2f4f91b8e915552d')
        files = json.loads(manifest.read_text())['files']
        self.assertEqual(len(files), 43)
        self.assertEqual({p.name for p in archive.iterdir()}, set(files) | {'manifest.json'})
        for file, sha in files.items():
            self.assertEqual(digest(archive / file), sha)

    def test_audited_version_and_crosswalk(self):
        review = json.loads(REVIEW.read_text())
        self.assertEqual(review['status'], 'developer_reviewed_prospective_unmeasured')
        self.assertEqual(digest(AUDITED), review['audited_cases_sha256'])
        self.assertEqual(review['audited_cases_sha256'], 'ae5ebceebd3e1a0616acb6ba1b6bb1e9b687c00a047cfbde534b0cf57e7adaae')
        old = {c['id']: c for f in review['source_files'] for c in json.loads((HERE / f).read_text())}
        new = json.loads(AUDITED.read_text())
        self.assertEqual(len(old), 48)
        self.assertEqual(len(new), 48)
        self.assertEqual({c['id'] for c in new}, {'A-' + i for i in old})
        actual_changes = set()
        for row in new:
            original = old[row['id'][2:]]
            self.assertEqual(row['expected'], original['expected'])
            self.assertIn(row['entity'].casefold(), (row['heading'] + ' ' + row['excerpt']).casefold())
            if {k: v for k, v in row.items() if k != 'id'} != {k: v for k, v in original.items() if k != 'id'}:
                actual_changes.add(original['id'])
        self.assertEqual(actual_changes, set(review['changes']))
        self.assertEqual(len(actual_changes), 33)
        self.assertEqual(set(old) - actual_changes, set(review['unchanged_case_ids']))
        self.assertEqual(review['gold_labels_changed'], [])
        self.assertEqual(set(review['rubric']), {'sufficient', 'insufficient', 'mixed'})
        self.assertEqual(len([x for x in new if x['expected'] == 'mixed']), 5)


if __name__ == '__main__':
    unittest.main()
