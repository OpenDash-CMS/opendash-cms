"""Guard rails for the reusable demo; execution belongs to final acceptance."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from starter_blog.receipts import fresh_root, load_receipt, write_receipt
from starter_blog.fixtures import load_fixture


class FixtureTests(unittest.TestCase):
    def test_pinned_corpus(self):
        data = load_fixture()
        self.assertEqual(sum(p['status'] == 'published' for p in data['content']['posts']), 24)
        self.assertEqual(len(data['content']['pages']), 3)

    def test_rejects_checksum_tampering_before_seed(self):
        from starter_blog import fixtures
        with patch.object(fixtures, 'digest', return_value='tampered'):
            with self.assertRaisesRegex(ValueError, 'checksum'):
                load_fixture()

    def test_run_names_and_existing_paths(self):
        with tempfile.TemporaryDirectory() as folder:
            base = Path(folder)
            for name in ['../outside', '/tmp/site', '', 'X', '.hidden', 'a' * 49]:
                with self.subTest(name=name), self.assertRaises(ValueError):
                    fresh_root(name, base)
            site = fresh_root('first-run', base)
            (site / 'keep').write_text('preserve')
            with self.assertRaises(FileExistsError):
                fresh_root('first-run', base)
            self.assertEqual((site / 'keep').read_text(), 'preserve')

    def test_symlinks_rejected(self):
        with tempfile.TemporaryDirectory() as folder:
            base = Path(folder)
            (base / 'link').symlink_to(base, target_is_directory=True)
            with self.assertRaises(ValueError):
                fresh_root('child', base / 'link')

    def test_partial_and_foreign_receipts_rejected(self):
        with tempfile.TemporaryDirectory() as folder:
            site = Path(folder)
            for receipt in [{'fixture_id':'foreign','state':'complete'}, {'fixture_id':'opendash-starter-blog','state':'failed'}]:
                write_receipt(site, receipt)
                with self.assertRaises(ValueError):
                    load_receipt(site)
            if __import__('os').name != 'nt':
                self.assertEqual((site / 'seed-meta.json').stat().st_mode & 0o777, 0o600)


if __name__ == '__main__':
    unittest.main()
