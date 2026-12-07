#!/usr/bin/env python3
"""Unit tests for opendashcms-site runner guardrails and <= 600 LOC enforcement."""
from contextlib import contextmanager
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from opendashcms_site import ROOT
from opendashcms_site.api import ensure_allowed_port
from opendashcms_site.fixtures import load_fixture
from opendashcms_site.receipts import fresh_root, load_receipt, public_receipt, write_receipt


class OpendashCmsSiteRunnerTests(unittest.TestCase):
    def test_rejects_live_main_port_18766_across_api_and_cli(self):
        with self.assertRaisesRegex(ValueError, '18766'):
            ensure_allowed_port(18766)

        cli = ROOT / 'cms/scripts/opendashcms-site.py'
        for cmd in ['seed', 'inspect', 'serve']:
            with self.subTest(cmd=cmd):
                proc = subprocess.run(
                    [sys.executable, str(cli), cmd, '--run-name', 'port-guard', '--port', '18766'],
                    capture_output=True,
                    text=True,
                    check=False,
                )
                self.assertNotEqual(proc.returncode, 0)
                self.assertIn('18766', proc.stderr)

    def test_pinned_fixture_integrity_and_tamper_detection(self):
        data = load_fixture()
        self.assertEqual(len(data['pages']['pages']), 4)
        self.assertEqual(len(data['docs']['sections']), 6)
        self.assertEqual(sum(d['status'] == 'published' for d in data['docs']['docs']), 6)
        self.assertEqual(sum(d['status'] == 'draft' for d in data['docs']['docs']), 1)
        self.assertEqual(sum(i['status'] == 'published' for i in data['hub_catalog']['theme_packages']), 2)
        self.assertEqual(sum(i['status'] == 'published' for i in data['hub_catalog']['plugin_packages']), 2)
        self.assertEqual(sum(i['status'] == 'published' for i in data['hub_catalog']['releases']), 2)
        self.assertEqual(sum(p['status'] == 'published' for p in data['posts']['posts']), 5)

        from opendashcms_site import fixtures
        with patch.object(fixtures, 'digest', return_value='0' * 64):
            with self.assertRaisesRegex(ValueError, 'checksum'):
                load_fixture()

    def test_run_names_existing_dirs_and_symlinks_rejected(self):
        with tempfile.TemporaryDirectory() as folder:
            base = Path(folder).resolve()
            for bad in ['../outside', '/tmp/site', '', 'Upper', '.dot', 'a' * 49]:
                with self.subTest(name=bad), self.assertRaises(ValueError):
                    fresh_root(bad, base)

            site = fresh_root('first-run', base)
            (site / 'keep.txt').write_text('preserve')
            with self.assertRaises(FileExistsError):
                fresh_root('first-run', base)
            self.assertEqual((site / 'keep.txt').read_text(), 'preserve')

            (base / 'sym').symlink_to(base, target_is_directory=True)
            with self.assertRaises(ValueError):
                fresh_root('child', base / 'sym')

    def test_receipt_permissions_and_credential_isolation(self):
        from opendashcms_site import seed as module

        @contextmanager
        def fail_start(*args, **kwargs):
            raise RuntimeError('binary startup aborted')
            yield

        with tempfile.TemporaryDirectory() as folder:
            site = Path(folder).resolve()
            with patch.object(module, 'fresh_root', return_value=site), patch.object(
                module, 'running_server', fail_start,
            ):
                with self.assertRaisesRegex(RuntimeError, 'startup aborted'):
                    module.seed(Path('opendash'), 'fail-run')
            raw = json.loads((site / 'seed-meta.json').read_text())
            self.assertEqual(raw['state'], 'failed')
            pub = json.dumps(public_receipt(raw))
            for cred in raw['credentials'].values():
                self.assertNotIn(cred['password'], pub)
            if os.name != 'nt':
                self.assertEqual((site / 'seed-meta.json').stat().st_mode & 0o777, 0o600)
            with self.assertRaises(ValueError):
                load_receipt(site)

    def test_symlinked_sqlite_database_rejected(self):
        with tempfile.TemporaryDirectory() as folder:
            base = Path(folder).resolve()
            site = base / 'site'
            (site / 'database').mkdir(parents=True)
            victim = base / 'victim.sqlite'
            victim.write_bytes(b'owner-data')
            (site / 'database/opendash.sqlite').symlink_to(victim)
            write_receipt(site, {'fixture_id': 'opendashcms-site', 'fixture_version': 1, 'state': 'complete'})
            with self.assertRaises(ValueError):
                load_receipt(site)
            self.assertEqual(victim.read_bytes(), b'owner-data')

    def test_new_source_files_respect_600_loc_limit(self):
        targets = [
            ROOT / 'cms/crates/opendash-server/tests/theme/opendashcms_theme.rs',
            ROOT / 'cms/scripts/opendashcms-site.py',
            ROOT / 'cms/scripts/test_opendashcms_site_runner.py',
            ROOT / 'cms/scripts/test_opendashcms_theme_browser.mjs',
            ROOT / 'cms/scripts/opendashcms_site_e2e.py',
            *sorted((ROOT / 'cms/scripts/opendashcms_site').glob('*.py')),
            *sorted((ROOT / 'cms/examples/themes/opendashcms-theme/assets').glob('*.mjs')),
        ]
        for path in targets:
            with self.subTest(path=str(path)):
                if path.exists():
                    loc = len(path.read_text(encoding='utf-8').splitlines())
                    self.assertLessEqual(loc, 600, f'{path} exceeds 600 LOC ({loc})')


if __name__ == '__main__':
    unittest.main()
