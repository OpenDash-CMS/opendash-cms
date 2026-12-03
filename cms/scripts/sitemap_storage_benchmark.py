#!/usr/bin/env python3
"""Measure observed WAL high-water and real encrypted (Stored ZIP) backup size.

Uses disposable copies of marked scale fixtures. The baseline copy deliberately
empties only derived index data; it is a storage comparison, not a crawl fixture.
No production backup or restore limits are changed.
"""
from __future__ import annotations

import argparse
from contextlib import closing
import hashlib
import json
import pathlib
import shutil
import sqlite3
import threading
import time

from sitemap_scale_benchmark import Server

DERIVED = ('sitemap_index_dependencies', 'sitemap_index_rows',
           'sitemap_index_parts', 'sitemap_dirty', 'sitemap_source_versions')


class WalSampler:
    def __init__(self, db):
        self.path = pathlib.Path(str(db) + '-wal')
        self.done = threading.Event()
        self.samples = []
        self.thread = threading.Thread(target=self.run, daemon=True)
        self.thread.start()

    def run(self):
        while not self.done.is_set():
            try:
                size = self.path.stat().st_size
            except FileNotFoundError:
                size = 0
            self.samples.append(size)
            self.done.wait(.02)

    def stop(self):
        self.done.set()
        self.thread.join()
        return dict(observed_peak_bytes=max(self.samples, default=0),
                    samples=len(self.samples), sample_interval_ms=20)


def backup(server, root):
    # A test-only passphrase, never a credential for a real site.
    passphrase = 'SitemapStorageFixturePassphrase123!'
    start = time.monotonic()
    job, _ = server.api('/api/admin/operations/backups', 'POST',
                        dict(passphrase=passphrase, confirm_passphrase=passphrase,
                             reason='PR670 isolated storage measurement'), 202)
    job_id = job['id']
    until = time.monotonic() + 300
    while time.monotonic() < until:
        state, _ = server.api('/api/admin/operations/jobs/' + job_id)
        if state['state'] in ('succeeded', 'failed', 'cancelled'):
            break
        time.sleep(.2)
    else:
        raise AssertionError('backup did not finish within300s')
    assert state['state'] == 'succeeded', state
    files = list((root/'backups/artifacts').glob('*.odbackup.age'))
    assert len(files) == 1, files
    return dict(state=state['state'], seconds=time.monotonic()-start,
                archive_bytes=files[0].stat().st_size,
                compression='ZIP Stored (no compression), then age encryption')


def run(args):
    marker = json.loads((args.fixture/'.sitemap-scale-fixture.json').read_text())
    assert marker['kind'] == 'sitemap_scale_benchmark'
    args.output.mkdir(parents=True, exist_ok=False)
    receipt = dict(status='failed', entries=marker['entries'],
                   binary_sha256=hashlib.file_digest(args.binary.open('rb'), 'sha256').hexdigest(),
                   baseline='same source/media/FTS; derived rows cleared; VACUUM on both copies')
    try:
        for mode in ('without_index', 'with_index'):
            root = args.output/mode
            shutil.copytree(args.fixture, root, ignore=shutil.ignore_patterns(
                'backups', 'runtime', '*.log', '*-wal', '*-shm'))
            dbpath = root/'database/opendash.sqlite'
            with closing(sqlite3.connect(dbpath)) as db:
                if mode == 'without_index':
                    for table in DERIVED:
                        db.execute('DELETE FROM ' + table)
                    # Empty derived data is intentionally held ready on this
                    # isolated storage baseline so startup cannot repopulate it.
                    db.execute("UPDATE sitemap_index_state SET phase='ready',queue_count=0,last_error_code=NULL WHERE id=1")
                db.commit()
                db.execute('VACUUM')
                db.execute('PRAGMA wal_checkpoint(TRUNCATE)')
            result = dict(database_start_bytes=dbpath.stat().st_size)
            receipt[mode] = result
            server = None
            sampler = WalSampler(dbpath)
            try:
                server = Server(args.binary, root)
                server.login()
                result['startup_wal'] = sampler.stop()
                sampler = WalSampler(dbpath)
                if mode == 'with_index':
                    began = time.monotonic()
                    server.api('/api/admin/seo/sitemap/rebuild', 'POST', expected=202)
                    server.settled(180)
                    result['rebuild_seconds'] = time.monotonic()-began
                    result['rebuild_wal'] = sampler.stop()
                    sampler = WalSampler(dbpath)
                else:
                    with closing(sqlite3.connect(dbpath)) as db:
                        assert db.execute('SELECT COUNT(*) FROM sitemap_index_rows').fetchone()[0] == 0
                with closing(sqlite3.connect(dbpath)) as db:
                    digest = hashlib.sha256()
                    for row in db.execute('SELECT * FROM content_entries ORDER BY id'):
                        digest.update(json.dumps(row, ensure_ascii=False).encode())
                    result['source_entries_sha256'] = digest.hexdigest()
                result['backup'] = backup(server, root)
                result['backup_wal'] = sampler.stop()
                sampler = None
                if mode == 'with_index':
                    sampler = WalSampler(dbpath)
                    begun = time.monotonic()
                    for n in range(args.steady_seconds):
                        remaining = begun+n-time.monotonic()
                        if remaining > 0:
                            time.sleep(remaining)
                        with closing(sqlite3.connect(dbpath, timeout=3)) as db, db:
                            db.execute("UPDATE content_entries SET title=?,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'),version=version+1 WHERE id=(SELECT id FROM content_entries WHERE slug LIKE 'scale-%' ORDER BY id LIMIT 1 OFFSET ?)",
                                       ('WAL sample '+str(n), (n*97) % marker['entries']))
                        state, _ = server.api('/api/admin/seo/sitemap/status')
                        assert state['oldest_pending_age_seconds'] <= 30, state
                    server.settled(30)
                    result['steady_seconds'] = args.steady_seconds
                    result['steady_wal'] = sampler.stop()
                    sampler = None
                result['database_end_bytes'] = dbpath.stat().st_size
            finally:
                if sampler:
                    result['interrupted_wal'] = sampler.stop()
                if server:
                    server.stop()
            print(json.dumps(dict(event=mode, result=result)), flush=True)
        assert receipt['with_index']['source_entries_sha256'] == receipt['without_index']['source_entries_sha256'], 'source snapshots differ'
        receipt['archive_growth_bytes'] = (receipt['with_index']['backup']['archive_bytes'] -
                                           receipt['without_index']['backup']['archive_bytes'])
        receipt['status'] = 'passed'
    finally:
        (args.output/'receipt.json').write_text(json.dumps(receipt, indent=2))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=pathlib.Path, required=True)
    parser.add_argument('--fixture', type=pathlib.Path, required=True)
    parser.add_argument('--output', type=pathlib.Path, required=True)
    parser.add_argument('--steady-seconds', type=int, default=600)
    options = parser.parse_args()
    options.binary = options.binary.resolve(strict=True)
    options.fixture = options.fixture.resolve(strict=True)
    options.output = options.output.resolve()
    assert options.steady_seconds >= 0
    run(options)
