import unittest
import release_replay as r

class ReleaseReplayTests(unittest.TestCase):
    def test_final_archives(self):
        for provider in r.FINAL:
            records,summary,_=r.verified(provider)
            self.assertEqual(len(records),34)
            self.assertEqual(summary['passed_structure'],14)
            self.assertEqual(summary['unsupported_exposure'],0)
