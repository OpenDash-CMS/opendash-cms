#!/usr/bin/env python3
"""Native isolated sitemap qualification. A503 is a failed ready-site sample."""
from __future__ import annotations
import platform
import argparse, concurrent.futures, hashlib, json, os, pathlib, shutil, sqlite3, statistics
import re, subprocess, tempfile, threading, time, urllib.error, urllib.request, urllib.parse, xml.etree.ElementTree as ET
from e2e_helpers import free_port, make_png
NS = {'s': 'http://www.sitemaps.org/schemas/sitemap/0.9'}

class Server:
    def __init__(self, binary, root):
        self.root = root
        self.base = 'http://127.0.0.1:' + str(free_port())
        env = os.environ.copy()
        env.update(OPENDASH_SITE_ROOT=str(root), OPENDASH_DB_PATH=str(root/'database/opendash.sqlite'), OPENDASH_HOST='127.0.0.1', OPENDASH_PORT=self.base.rsplit(':', 1)[1])
        env.pop('OPENDASH_PUBLIC_ORIGIN', None)
        self.log = (root/'server.log').open('ab')
        self.process = subprocess.Popen([str(binary)], env=env, stdout=self.log, stderr=self.log)
        self.rss = []
        self.done = threading.Event()
        self.sampler = threading.Thread(target=self.sample, daemon=True)
        self.sampler.start()
        until = time.monotonic() + 60
        try:
            while time.monotonic() < until:
                if self.process.poll() is not None:
                    raise AssertionError('server exited: ' + str(self.process.returncode))
                try:
                    if self.request('/api/health')[0] == 200:
                        break
                except (OSError, TimeoutError):
                    pass
                time.sleep(.05)
            else:
                raise AssertionError('health startup exceeded60s')
        except BaseException:
            self.stop()
            raise
        self.cookie = ''
        self.csrf = ''

    def sample(self):
        while not self.done.is_set():
            try:
                rss = subprocess.check_output(['ps', '-o', 'rss=', '-p', str(self.process.pid)], text=True).strip()
                if rss:
                    self.rss.append(int(rss)*1024)
            except (OSError, ValueError, subprocess.CalledProcessError):
                pass
            self.done.wait(.2)

    def stop(self):
        self.done.set()
        if self.process.poll() is None:
            self.process.terminate()
            try:
                self.process.wait(timeout=15)
            except subprocess.TimeoutExpired:
                self.process.kill(); self.process.wait()
        self.sampler.join(timeout=1)
        self.log.close()

    def request(self, path, method='GET', data=None, headers=None):
        extra = dict(headers or {})
        if hasattr(self, 'cookie') and self.cookie and path.startswith(('/api/', '/auth/')):
            extra.update(Cookie=self.cookie, **{'X-CSRF-Token': self.csrf, 'Origin': self.base})
        if data is not None and not isinstance(data, bytes):
            data = json.dumps(data).encode(); extra['Content-Type'] = 'application/json'
        req = urllib.request.Request(self.base+path, method=method, data=data, headers=extra)
        try:
            with urllib.request.urlopen(req, timeout=getattr(self,"request_timeout",5)) as r:
                return r.status, r.headers, r.read(48*1024*1024+1)
        except urllib.error.HTTPError as e:
            return e.code, e.headers, e.read()

    def api(self, path, method='GET', data=None, expected=200, headers=None):
        status, response_headers, body = self.request(path, method, data, headers)
        assert status == expected, (path, status, body[:400])
        return (json.loads(body) if body.strip() else None), response_headers

    def login(self, setup=False):
        credentials = dict(username='scale_admin', password='ScaleFixturePassword123!')
        if setup:
            self.api('/auth/setup', 'POST', credentials, 201)
        value, headers = self.api('/auth/login', 'POST', credentials)
        self.cookie = '; '.join(v.split(';')[0] for v in headers.get_all('Set-Cookie', []))
        self.csrf = value['csrf_token']

    def settled(self, timeout=180):
        until = time.monotonic()+timeout
        last = None
        while time.monotonic() < until:
            last, _ = self.api('/api/admin/seo/sitemap/status')
            if last['phase'] == 'ready' and last['dirty_count'] == 0:
                assert last['failed_count'] == 0 and not last['error_codes'], last
                return last
            time.sleep(.1)
        raise AssertionError(('index did not settle', last))

def seed(root, count, locale_count, media):
    db = sqlite3.connect(root/'database/opendash.sqlite', timeout=10)
    db.execute('PRAGMA foreign_keys=ON')
    default = db.execute('SELECT code FROM site_locales WHERE is_default=1').fetchone()[0]
    locales = [default]+[v for v in ['fr', 'de', 'ja', 'es', 'en', 'vi'] if v != default][:locale_count-1]
    with db:
        for i, locale in enumerate(locales[1:], 1):
            db.execute('INSERT OR IGNORE INTO site_locales(code,bcp47_tag,label,is_default,enabled,position) VALUES(?,?,?,0,1,?)', (locale, locale, locale, i))
        db.execute('UPDATE site_locales_state SET multilingual_enabled=? WHERE id=1', (locale_count>1,))
        # Claims and configured permalink patterns must agree. Otherwise the
        # first Editor save legitimately repairs every seeded claim, turning
        # an ordinary-save experiment into a100k-route migration.
        db.execute("UPDATE site_permalink_settings SET post_structure='/posts/%postname%',content_type_bases_json=? WHERE id=1",(json.dumps({'scale_news':'scale-news'}),))
        definition = json.loads(db.execute("SELECT definition_json FROM content_types WHERE key='post'").fetchone()[0])
        definition.update(key='scale_news', label='Scale News')
        db.execute("INSERT INTO content_types(key,definition_json,owner_kind,provider_status,declaration_state) VALUES(?,?,'user','active','declared')", ('scale_news', json.dumps(definition)))
        db.execute("INSERT INTO content_field_group_targets(group_id,target_kind,target_key,association_state) SELECT group_id,target_kind,'scale_news',association_state FROM content_field_group_targets WHERE target_kind='content_type' AND target_key='post'")
        db.execute("INSERT OR IGNORE INTO content_type_taxonomy_eligibility(content_type_key,taxonomy_kind,owner_kind,owner_id,provider_status,declaration_state) SELECT 'scale_news',taxonomy_kind,owner_kind,owner_id,provider_status,declaration_state FROM content_type_taxonomy_eligibility WHERE content_type_key='post'")
        for locale in locales:
            prefix = '' if locale == default else '/'+locale
            db.execute("INSERT OR REPLACE INTO permalink_route_claims(path,target_kind,target_id,locale) VALUES(?,'home','site',?)", (prefix or '/',locale))
            db.execute("INSERT OR REPLACE INTO permalink_route_claims(path,target_kind,target_id,locale) VALUES(?,'archive','post',?)", (prefix+'/posts',locale))
            db.execute("INSERT OR REPLACE INTO permalink_route_claims(path,target_kind,target_id,locale) VALUES(?,'archive','scale_news',?)", (prefix+'/scale-news', locale))
        terms = []
        for locale in locales:
            for n in range(10):
                tid = db.execute("INSERT INTO taxonomy_terms(kind,locale,translation_group_id,name,slug) VALUES('category',?,?,?,?) RETURNING id", (locale, 'scale-term-'+str(n), 'Danh mục '+str(n), 'scale-term-'+str(n))).fetchone()[0]
                prefix = '' if locale == default else '/'+locale
                db.execute("INSERT INTO permalink_route_claims(path,target_kind,target_id,locale) VALUES(?,'term',?,?)", (prefix+'/category/scale-term-'+str(n), str(tid), locale))
                terms.append((locale, n, tid))
        term_map = {(l, n): tid for l, n, tid in terms}
        bodies = {size: json.dumps({'body': '<h2>Thiết kế CMS</h2><p>'+'nội dung hữu ích '*(size//23)+'</p>'}, ensure_ascii=False) for size in [4096, 16384]}
        inserted = []
        started = time.monotonic()
        for n in range(count):
            locale = locales[n%locale_count]
            # Translation peers always share type as well as group.
            group = n//locale_count
            typ = 'scale_news' if group%5 == 0 else 'post'
            slug = 'scale-'+str(n)
            raw = bodies[16384 if n%20 == 0 else 4096]
            eid = db.execute("INSERT INTO content_entries(content_type_key,slug,title,publication_status,values_json,version,locale,translation_group_id) VALUES(?,?,?,'draft',?,1,?,?) RETURNING id", (typ, slug, 'Thiết kế CMS '+str(n), raw, locale, 'scale-group-'+str(group))).fetchone()[0]
            prefix = '' if locale == default else '/'+locale
            path = prefix+('/scale-news/' if typ == 'scale_news' else '/posts/')+slug
            db.execute("UPDATE content_entries SET publication_status='published' WHERE id=?", (eid,))
            db.execute("INSERT INTO permalink_route_claims(path,target_kind,target_id,locale) VALUES(?,'entry',?,?)", (path, str(eid), locale))
            db.execute('INSERT INTO entry_terms(entry_id,term_id) VALUES(?,?)', (eid, term_map[(locale, group%10)]))
            if n%10 == 0:
                mid = media[(n//10)%len(media)]['id']
                db.execute('INSERT INTO entry_seo(entry_id,og_image_id,noindex) VALUES(?,?,0)', (eid, mid))
                db.execute("INSERT OR IGNORE INTO seo_public_media_refs(source_kind,source_id,media_id) VALUES('entry_seo',?,?)", (eid, mid))
            # Ordinary content writers maintain FTS as well. Keep this fixture
            # consistent so CMS startup does not perform an unrelated full
            # search-index repair before the sitemap worker can even start.
            plain = ' '.join(re.sub(r'<[^>]+>', ' ', json.loads(raw)['body']).split())
            db.execute("INSERT INTO entry_search_fts(rowid,title,summary,body,terms) VALUES(?,?, '',?,?)", (eid, 'Thiết kế CMS '+str(n), plain.replace('đ','d').replace('Đ','D'), 'Danh mục '+str(group%10)))
            inserted.append((eid, typ, locale, path))
        seed_projections(db)
        db.execute("UPDATE site_public_settings SET indexing_enabled=1,public_origin='https://scale.example' WHERE id=1")
    print(json.dumps({'event':'seeded','count':count,'seconds':round(time.monotonic()-started,3)}), flush=True)
    db.execute('PRAGMA wal_checkpoint(TRUNCATE)')
    db.close()
    return locales, inserted

def seed_projections(db):
    for pid, enabled in [('scale-projection',1),('scale-disabled',0)]:
        db.execute("INSERT OR IGNORE INTO plugins(id,version,name,manifest_json,wasm_blob,enabled) VALUES(?,'1.0.0','Scale Projection','{}',X'0061736d01000000',?)", (pid,enabled))
        db.execute("INSERT OR IGNORE INTO plugin_entry_projections(entry_id,owner_kind,plugin_id,locale,seo_json) SELECT id,'plugin',?,locale,? FROM content_entries WHERE slug LIKE 'scale-%' AND id%10=0", (pid,'{}' if enabled else '{"noindex":true}'))


def p95(samples):
    return sorted(samples)[max(0, int(len(samples)*.95+.999)-1)]

def sample(server, path):
    start = time.monotonic(); status, headers, body = server.request(path); elapsed = time.monotonic()-start
    assert status == 200, (path, status, body[:250])
    assert headers['Cache-Control'] == 'no-store', headers
    assert elapsed <= 3, (path, elapsed)
    return elapsed, body

def run_one(args, count, locale_count):
    if args.reuse_site:
        root=args.reuse_site.resolve(strict=True)
        marker=json.loads((root/'.sitemap-scale-fixture.json').read_text())
        assert root.is_relative_to(args.artifact_dir) and marker==dict(kind='sitemap_scale_benchmark',entries=count,locales=locale_count)
    else:
        root = pathlib.Path(tempfile.mkdtemp(prefix=f'sitemap-{count}-', dir=args.artifact_dir)).resolve()
        (root/'.sitemap-scale-fixture.json').write_text(json.dumps(dict(kind='sitemap_scale_benchmark',entries=count,locales=locale_count)))
    server = None
    receipt = dict(entries=count, locale_count=locale_count, status='failed', site_root=str(root), host=dict(platform=platform.platform(), machine=platform.machine(), logical_cpus=os.cpu_count(), load_average=os.getloadavg()))
    try:
        if args.reuse_site:
            db=sqlite3.connect(root/'database/opendash.sqlite')
            locales=[r[0] for r in db.execute('SELECT code FROM site_locales WHERE enabled=1 ORDER BY is_default DESC,position,code')]
            entries=db.execute("SELECT e.id,e.content_type_key,e.locale,c.path FROM content_entries e JOIN permalink_route_claims c ON c.target_kind='entry' AND c.target_id=CAST(e.id AS TEXT) AND c.locale=e.locale WHERE e.slug LIKE 'scale-%' ORDER BY e.id").fetchall()
            assert len(entries)==count and len(locales)==locale_count
            with db: seed_projections(db)
            db.close()
        else:
            server = Server(args.binary, root); server.login(True)
            media = []
            for seed_value in [11, 33, 77]:
                value, _ = server.api('/api/admin/media', 'POST', make_png(seed_value), 201, {'Content-Type':'image/png','X-Media-Filename':f'scale-{seed_value}.png'})
                media.append(value)
            server.stop(); server = None
            locales, entries = seed(root, count, locale_count, media)
        before_path=root/'database/opendash.sqlite'
        receipt['before_index_database_bytes']=before_path.stat().st_size
        receipt['before_index_wal_bytes']=pathlib.Path(str(before_path)+'-wal').stat().st_size if pathlib.Path(str(before_path)+'-wal').exists() else 0
        startup = time.monotonic()
        server = Server(args.binary, root); server.login()
        receipt['startup_seconds']=time.monotonic()-startup
        baseline_rss = min(server.rss[-5:],default=0)
        started = time.monotonic()
        server.api('/api/admin/seo/sitemap/rebuild','POST',expected=202)
        status = server.settled(180 if count >= 100000 else 30)
        receipt['bootstrap_seconds'] = time.monotonic()-started
        assert receipt['bootstrap_seconds'] <= (180 if count >= 100000 else 30), receipt
        receipt['baseline_rss_bytes']=baseline_rss
        receipt['bootstrap_peak_rss_bytes']=max(server.rss,default=0)
        receipt['bootstrap_peak_rss_delta_bytes'] = max(0,max(server.rss, default=0)-baseline_rss)
        receipt['index_status'] = status
        _, root_xml = sample(server, '/sitemap.xml')
        locations = [n.text for n in ET.fromstring(root_xml).findall('s:sitemap/s:loc', NS)]
        parts = [urllib.parse.urlsplit(loc).path for loc in locations]
        assert parts and len(parts) <= 200, parts
        all_paths = set(); image_count = alternate_count = xml_bytes = 0
        for part in parts:
            _, body = sample(server, part); xml_bytes += len(body)
            parsed = ET.fromstring(body)
            nodes = parsed.findall('s:url', NS); assert len(nodes) <= 5000
            for node in nodes:
                loc = node.find('s:loc', NS).text
                assert loc not in all_paths, ('duplicate', loc)
                all_paths.add(loc)
            image_count += body.count(b'<image:image>'); alternate_count += body.count(b'xhtml:link')
        for _, _, _, path in entries:
            assert 'https://scale.example'+path in all_paths, ('missing', path)
        assert image_count > 0, 'managed images missing'
        if locale_count > 1:
            assert alternate_count > count, ('hreflang missing', alternate_count)
        for typ in ['post','scale_news']:
            path=next(row[3] for row in entries if row[1]==typ)
            response,_,_=server.request(path)
            assert response==200,('public fixture route',typ,path,response)
        receipt.update(served_urls=len(all_paths), parts=len(parts), image_annotations=image_count, alternate_annotations=alternate_count, emitted_xml_bytes=xml_bytes)
        root_times = []; part_times = []; html_times = []
        for n in range(30):
            root_times.append(sample(server, '/sitemap.xml')[0])
            part_times.append(sample(server, parts[n%len(parts)])[0])
            html_times.append(sample(server, '/sitemaps/html')[0])
        receipt.update(root_p95_ms=p95(root_times)*1000, part_p95_ms=p95(part_times)*1000, html_p95_ms=p95(html_times)*1000)
        assert p95(root_times) <= .25 and p95(part_times) <= 2, receipt
        with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
            concurrent_times = list(pool.map(lambda n: sample(server, parts[n%len(parts)])[0], range(32)))
        receipt['four_crawls_p95_ms'] = p95(concurrent_times)*1000
        # A restart must preserve ready state and prepared fragments.
        before_status = status
        server.stop(); server = None
        restart = time.monotonic(); server = Server(args.binary, root); server.login(); status = server.settled(10)
        receipt['restart_seconds'] = time.monotonic()-restart
        assert status['last_completed_at'] == before_status['last_completed_at'], ('restart rebuilt index', before_status, status)
        sample(server, '/sitemap.xml')
        if count >= 100000 and args.steady_seconds:
            ages = []; latency = []; begun = time.monotonic()
            for n in range(args.steady_seconds):
                tick = begun+n
                if time.monotonic()<tick: time.sleep(tick-time.monotonic())
                eid, typ, _, path = entries[(n*97)%len(entries)]
                db = sqlite3.connect(root/'database/opendash.sqlite', timeout=3)
                with db:
                    db.execute("UPDATE content_entries SET title=?,updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now'),version=version+1 WHERE id=?", ('Updated '+str(n), eid))
                db.close()
                _, body = sample(server, parts[n%len(parts)])
                state, _ = server.api('/api/admin/seo/sitemap/status')
                ages.append(state['oldest_pending_age_seconds'])
                latency.append(time.monotonic()-tick)
                if n%60 == 0: print(json.dumps({'event':'steady','count':count,'elapsed':n,'oldest':ages[-1]}), flush=True)
            server.settled(30)
            receipt.update(steady_seconds=args.steady_seconds, queue_age_p95_seconds=p95(ages), queue_age_max_seconds=max(ages), steady_tick_p95_seconds=p95(latency))
            assert p95(ages) <= 5 and max(ages) <= 30, receipt
        db = sqlite3.connect(root/'database/opendash.sqlite')
        receipt['fixture_sqlite_version'] = db.execute('SELECT sqlite_version()').fetchone()[0]
        receipt['database_bytes'] = db.execute('PRAGMA page_count').fetchone()[0]*db.execute('PRAGMA page_size').fetchone()[0]
        receipt['active_projection_rows']=db.execute("SELECT COUNT(*) FROM plugin_entry_projections p JOIN plugins g ON g.id=p.plugin_id WHERE g.enabled=1").fetchone()[0]
        assert receipt['active_projection_rows']>0
        receipt['source_json_bytes']=db.execute("SELECT SUM(length(CAST(values_json AS BLOB))) FROM content_entries WHERE slug LIKE 'scale-%'").fetchone()[0]
        receipt['schema_objects'] = db.execute('SELECT COUNT(*) FROM sqlite_schema').fetchone()[0]
        receipt['sql_explain_part'] = [row[-1] for row in db.execute('EXPLAIN QUERY PLAN SELECT xml_fragment FROM sitemap_index_rows WHERE part_id=1 ORDER BY route_kind,numeric_id,entity_key,locale LIMIT 5001')]
        receipt['derived_bytes'] = db.execute("SELECT COALESCE(SUM(pgsize),0) FROM dbstat WHERE name IN(SELECT name FROM sqlite_schema WHERE tbl_name IN('sitemap_index_state','sitemap_source_versions','sitemap_dirty','sitemap_index_parts','sitemap_index_rows','sitemap_index_dependencies'))").fetchone()[0]
        receipt['derived_size_review_threshold_bytes']=2*xml_bytes+100*1024*1024
        receipt['derived_size_requires_analysis']=receipt['derived_bytes']>receipt['derived_size_review_threshold_bytes']
        wal=pathlib.Path(str(root/'database/opendash.sqlite')+'-wal')
        receipt['wal_bytes_after_crawls']=wal.stat().st_size if wal.exists() else 0
        receipt['projection_rows'] = db.execute('SELECT COUNT(*) FROM sitemap_index_rows').fetchone()[0]
        db.close()
        receipt['status'] = 'passed'
        return receipt
    except BaseException as error:
        receipt['error'] = repr(error)
        raise
    finally:
        if server: server.stop()
        (args.artifact_dir/f'{args.profile}-{count}-{locale_count}.json').write_text(json.dumps(receipt, indent=2, ensure_ascii=False))
        if receipt['status'] == 'passed' and not args.keep_sites:
            shutil.rmtree(root)

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--binary', type=pathlib.Path, required=True)
    parser.add_argument('--artifact-dir', type=pathlib.Path, required=True)
    parser.add_argument('--sizes', type=int, nargs='+', default=[10000, 100000])
    parser.add_argument('--locales', type=int, nargs='+', default=[1, 2])
    parser.add_argument('--steady-seconds', type=int, default=600)
    parser.add_argument('--profile', choices=['debug','release'], required=True)
    parser.add_argument('--keep-sites', action='store_true')
    parser.add_argument('--reuse-site',type=pathlib.Path)
    args = parser.parse_args(); args.binary = args.binary.resolve(strict=True); args.artifact_dir = args.artifact_dir.resolve(); args.artifact_dir.mkdir(parents=True, exist_ok=True)
    assert not args.reuse_site or len(args.sizes)==1
    assert len(args.sizes) == len(args.locales) and all(1 <= n <= 5 for n in args.locales)
    results = []
    try:
        for count, locale_count in zip(args.sizes, args.locales):
            result = run_one(args, count, locale_count); results.append(result)
            print(json.dumps({'event':'qualified','entries':count,'root_p95_ms':result['root_p95_ms'],'part_p95_ms':result['part_p95_ms'],'bootstrap_seconds':result['bootstrap_seconds']}), flush=True)
    finally:
        (args.artifact_dir/'summary.json').write_text(json.dumps(dict(binary_sha256=hashlib.sha256(args.binary.read_bytes()).hexdigest(),profile=args.profile,results=results),indent=2,ensure_ascii=False))

if __name__ == '__main__': main()
