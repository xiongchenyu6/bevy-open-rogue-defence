"""Nothing may be in the sounds of which nobody knows whose it is."""
import csv
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).parents[1]
ALLOWED = {'CC0 1.0', 'public domain', 'CC BY 4.0'}


class AudioSourcesTest(unittest.TestCase):
    def setUp(self):
        with open(ROOT / 'tools/audio/sources.tsv') as file:
            self.rows = list(csv.DictReader(file, delimiter='\t'))

    def test_every_recording_has_an_author_a_free_licence_and_a_checksum(self):
        self.assertTrue(self.rows)
        for row in self.rows:
            self.assertTrue(row['author'], row['name'])
            self.assertIn(row['licence'], ALLOWED, row['name'])
            self.assertTrue(row['url'].startswith('https://'), row['name'])
            self.assertRegex(row['sha256'], re.compile('^[0-9a-f]{64}$'), row['name'])

    def test_every_recording_is_listed_once(self):
        names = [row['name'] for row in self.rows]
        self.assertEqual(names, sorted(set(names)))

    def test_every_author_is_credited(self):
        credits = (ROOT / 'assets/audio/SOURCES.md').read_text()
        for row in self.rows:
            self.assertIn(f"- {row['author']}", credits)


if __name__ == '__main__':
    unittest.main()
