import unittest
from tempfile import TemporaryDirectory
from pathlib import Path
from unittest.mock import patch
import translation_final as f

class FinalTests(unittest.TestCase):
    def test_archive_and_response_counts(self):
        for provider,count,passes in [('google',64,12),('groq',61,11)]:
            replies,s=f.load(provider);self.assertEqual(len(replies),count);self.assertEqual(s['arms']['candidate']['passed_structure'],passes)
    def test_no_extra_calls_and_exact_pins(self):
        for provider in f.SLOTS:
            rows,_=f.load(provider);pins=f.strict_json((f.run.HERE/'translation-final-pins.json').read_bytes())[provider]
            with TemporaryDirectory() as tmp:
                out=Path(tmp);d=f.Driver(provider,rows,out,key=None,pins=pins,plan=True);name=next(iter(rows));p=out/name;p.mkdir(parents=True);record,n=rows[name];self.assertEqual(d.call(record['record'],p),n);self.assertEqual(d.calls,0)
                p=out/'candidate/L3-080-P01/3-assessment';p.mkdir(parents=True)
                with patch.object(f.run,'exchange') as google,patch.object(f.resume,'exchange') as groq:
                    with self.assertRaises(ValueError):d.call(record['record'],p)
                    google.assert_not_called();groq.assert_not_called()
    def test_pin_file(self):
        self.assertEqual(f.sha((f.run.HERE/'translation-final-pins.json').read_bytes()),f.PINS_SHA)
        self.assertEqual(sum(map(len,f.SLOTS.values())),5)
