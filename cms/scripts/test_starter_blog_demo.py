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
        self.assertEqual(len(set(data['manifest']['sha256'][x] for x in data['manifest']['sha256'] if x.startswith('media/'))), 12)
        self.assertGreater(sum(p['status']=='published' and 'thiet-ke' in [p['category'],*p.get('extra_categories',[])] for p in data['content']['posts']),20)
        self.assertTrue(any(p['category'] is None for p in data['content']['posts']))

    def test_rejects_checksum_tampering_before_seed(self):
        from starter_blog import fixtures
        with patch.object(fixtures, 'digest', return_value='tampered'):
            with self.assertRaisesRegex(ValueError, 'checksum'):
                load_fixture()

    def test_run_names_and_existing_paths(self):
        with tempfile.TemporaryDirectory() as folder:
            base = Path(folder).resolve()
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
            base = Path(folder).resolve()
            (base / 'link').symlink_to(base, target_is_directory=True)
            with self.assertRaises(ValueError):
                fresh_root('child', base / 'link')

    def test_failed_stage_retains_private_receipt_without_exposing_credentials(self):
        from contextlib import contextmanager
        from starter_blog import seed as module
        from starter_blog.receipts import public_receipt
        @contextmanager
        def failed_server(*args):
            raise RuntimeError('native startup failed')
            yield
        with tempfile.TemporaryDirectory() as folder:
            site = Path(folder).resolve()
            with patch.object(module, 'fresh_root', return_value=site), patch.object(module, 'running_server', failed_server):
                with self.assertRaisesRegex(RuntimeError, 'startup failed'):
                    module.seed(Path('binary'), 'failure-test')
            receipt = json.loads((site / 'seed-meta.json').read_text())
            self.assertEqual(receipt['state'], 'failed')
            self.assertEqual(receipt['stage'], 'created')
            public = json.dumps(public_receipt(receipt))
            for credential in receipt['credentials'].values():
                self.assertNotIn(credential['password'], public)
            with self.assertRaises(ValueError):
                load_receipt(site)

    def test_completed_receipt_cannot_follow_a_foreign_database_symlink(self):
        with tempfile.TemporaryDirectory() as folder:
            base = Path(folder).resolve()
            site = base / 'site'
            (site / 'database').mkdir(parents=True)
            foreign = base / 'owner.sqlite'
            foreign.write_bytes(b'preserve-owner-data')
            (site / 'database/opendash.sqlite').symlink_to(foreign)
            write_receipt(site, {'fixture_id':'opendash-starter-blog','fixture_version':1,'state':'complete'})
            with self.assertRaises(ValueError):
                load_receipt(site)
            self.assertEqual(foreign.read_bytes(), b'preserve-owner-data')

    def test_reproducibility_rejects_wrong_builder_form_reference(self):
        from starter_blog.fixtures import normalize_form_refs
        valid=[{'block_id':'core/contact-form','props':{'form_id':'7'}}]
        normalize_form_refs(valid,7)
        self.assertEqual(valid[0]['props']['form_id'],'starter-contact')
        with self.assertRaises(ValueError):
            normalize_form_refs([{'block_id':'core/contact-form','props':{'form_id':'8'}}],7)

    def test_partial_and_foreign_receipts_rejected(self):
        with tempfile.TemporaryDirectory() as folder:
            site = Path(folder).resolve()
            for receipt in [{'fixture_id':'foreign','state':'complete'}, {'fixture_id':'opendash-starter-blog','state':'failed'}]:
                write_receipt(site, receipt)
                with self.assertRaises(ValueError):
                    load_receipt(site)
            if __import__('os').name != 'nt':
                self.assertEqual((site / 'seed-meta.json').stat().st_mode & 0o777, 0o600)


if __name__ == '__main__':
    unittest.main()
