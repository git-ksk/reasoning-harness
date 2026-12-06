import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import offline


class ReleaseCoordinateTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        p = patch.object(offline, 'ROOT', self.root)
        p.start()
        self.addCleanup(p.stop)
        self.git('init', '-q')
        self.git('config', 'user.name', 'fixture')
        self.git('config', 'user.email', 'fixture@example.invalid')
        for path, (old, _) in offline.RELEASE_COORDINATE.items():
            f = self.root / path
            f.parent.mkdir(parents=True, exist_ok=True)
            f.write_bytes(b'prefix\n' + old + b'\nsuffix\n')
        self.commit()
        self.plan = {'candidate': self.git('rev-parse', 'HEAD')}

    def git(self, *args):
        return offline.git(*args, cwd=self.root)

    def commit(self):
        self.git('add', '.')
        self.git('commit', '-qm', 'fixture')

    def promote(self):
        for path, (old, new) in offline.RELEASE_COORDINATE.items():
            f = self.root / path
            f.write_bytes(f.read_bytes().replace(old, new))
        self.commit()

    def test_original_pin(self):
        self.assertEqual(offline.verify_runtime(self.plan), self.plan['candidate'])

    def test_exact_coordinate_offline_only(self):
        self.promote()
        self.assertEqual(offline.verify_runtime(self.plan, offline_release=True), self.git('rev-parse', 'HEAD'))
        with self.assertRaisesRegex(ValueError, 'runtime drift'):
            offline.verify_runtime(self.plan)

    def test_extra_content_in_allowed_file_rejected(self):
        self.promote()
        f = self.root / 'Cargo.lock'
        f.write_bytes(f.read_bytes() + b'extra')
        self.commit()
        with self.assertRaisesRegex(ValueError, 'runtime drift'):
            offline.verify_runtime(self.plan, offline_release=True)

    def test_extra_runtime_path_rejected(self):
        self.promote()
        (self.root / 'crates/extra.rs').write_text('extra')
        self.commit()
        with self.assertRaisesRegex(ValueError, 'runtime drift'):
            offline.verify_runtime(self.plan, offline_release=True)

    def test_dirty_and_untracked_rejected(self):
        self.promote()
        f = self.root / 'Cargo.lock'
        f.write_bytes(f.read_bytes() + b'extra')
        with self.assertRaisesRegex(ValueError, 'dirty runtime'):
            offline.verify_runtime(self.plan, offline_release=True)
        self.git('restore', 'Cargo.lock')
        (self.root / 'crates/extra.rs').write_text('extra')
        with self.assertRaisesRegex(ValueError, 'untracked runtime'):
            offline.verify_runtime(self.plan, offline_release=True)

    def test_partial_coordinate_rejected(self):
        path, (old, new) = next(iter(offline.RELEASE_COORDINATE.items()))
        f = self.root / path
        f.write_bytes(f.read_bytes().replace(old, new))
        self.commit()
        with self.assertRaisesRegex(ValueError, 'runtime drift'):
            offline.verify_runtime(self.plan, offline_release=True)
