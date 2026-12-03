#!/usr/bin/env python3
"""Paired native full-save overhead on marked, disposable sitemap fixtures only."""
import argparse, hashlib, json, pathlib, shutil, sqlite3, statistics, tempfile, time
from sitemap_scale_benchmark import Server, p95

def measure(binary, root, mode, samples):
    db=sqlite3.connect(root/'database/opendash.sqlite')
    trigger_count=db.execute("SELECT COUNT(*) FROM sqlite_schema WHERE type='trigger' AND name LIKE 'sitemap_%'").fetchone()[0]
    if mode=='baseline_without_sitemap_triggers':
        with db:
            for (name,) in db.execute("SELECT name FROM sqlite_schema WHERE type='trigger' AND name LIKE 'sitemap_%'").fetchall():
                assert name.replace('_','').isalnum()
                db.execute('DROP TRIGGER "'+name+'"')
    rows=db.execute("SELECT id,content_type_key,slug,values_json,version,locale FROM content_entries WHERE slug LIKE 'scale-%' AND content_type_key='post' AND locale=(SELECT code FROM site_locales WHERE is_default=1) ORDER BY id LIMIT ?",(samples+5,)).fetchall()
    assert len(rows)==samples+5
    db.close()
    server=Server(binary,root)
    try:
        server.request_timeout=60
        server.login()
        server.settled()
        schema,_=server.api('/api/admin/content-types/post/effective-editor-config')
        durations=[]
        before_policy=None
        for n,(eid,typ,slug,raw,version,locale) in enumerate(rows):
            if n==5:
                # Untimed real saves reconcile any old fixture aliases. Begin
                # steady-state measurement only after background work settles.
                server.settled()
                check=sqlite3.connect(root/'database/opendash.sqlite')
                before_policy=check.execute('SELECT policy_revision FROM sitemap_index_state').fetchone()[0]
                before_claims=check.execute('SELECT COUNT(*) FROM permalink_route_claims').fetchone()[0]
                check.close()
            path=f'/api/admin/content-types/{typ}/entries/{eid}/composite'
            payload=dict(expected_version=version,expected_schema_token=schema['schema_token'],title='Write benchmark '+str(n),slug=slug,values=json.loads(raw))
            started=time.monotonic()
            server.api(path,'PUT',payload)
            elapsed=time.monotonic()-started
            if n>=5:durations.append(elapsed)
            if n%10==0:print(json.dumps(dict(event='write_progress',mode=mode,sample=n,seconds=elapsed)),flush=True)
            time.sleep(max(0,1-elapsed))
        server.settled(30)
        check=sqlite3.connect(root/'database/opendash.sqlite')
        after_policy=check.execute('SELECT policy_revision FROM sitemap_index_state').fetchone()[0]
        after_claims=check.execute('SELECT COUNT(*) FROM permalink_route_claims').fetchone()[0]
        check.close()
        assert (before_policy,before_claims)==(after_policy,after_claims),'timed ordinary saves must not migrate claims or rebuild globally'
        print(json.dumps(dict(event='write_case_complete',mode=mode,samples=len(durations),p95_ms=p95(durations)*1000)),flush=True)
        return dict(mode=mode,samples=len(durations),median_ms=statistics.median(durations)*1000,p95_ms=p95(durations)*1000,trigger_count=trigger_count)
    except BaseException:
        print((root/'server.log').read_text(errors='replace')[-12000:],flush=True)
        raise
    finally:server.stop()

def main():
    p=argparse.ArgumentParser();p.add_argument('--binary',type=pathlib.Path,required=True);p.add_argument('--fixture',type=pathlib.Path,required=True);p.add_argument('--artifact-dir',type=pathlib.Path,required=True);p.add_argument('--samples',type=int,default=30);a=p.parse_args()
    assert a.samples>=30
    root=a.fixture.resolve(strict=True);artifacts=a.artifact_dir.resolve();artifacts.mkdir(parents=True,exist_ok=True)
    marker=json.loads((root/'.sitemap-scale-fixture.json').read_text());assert marker['kind']=='sitemap_scale_benchmark'
    # Both cases start from the same offline source/index snapshot. Neither the
    # baseline's dropped triggers nor its stale derived rows leave this sandbox.
    results=[]
    with tempfile.TemporaryDirectory(prefix='paired-writes-',dir=artifacts) as tmp:
        for mode in ['baseline_without_sitemap_triggers','with_sitemap_triggers_and_worker']:
            copy=pathlib.Path(tmp)/mode;shutil.copytree(root,copy)
            results.append(measure(a.binary.resolve(strict=True),copy,mode,a.samples))
    overhead=(results[1]['p95_ms']/results[0]['p95_ms']-1)*100
    receipt=dict(binary_sha256=hashlib.sha256(a.binary.read_bytes()).hexdigest(),fixture_entries=marker['entries'],producer_interval_seconds=1,cases=results,source_save_p95_overhead_percent=overhead,target_percent=20,status='passed' if overhead<=20 else 'failed')
    (artifacts/'source-write-overhead.json').write_text(json.dumps(receipt,indent=2));print(json.dumps(receipt),flush=True)
    assert overhead<=20,receipt
if __name__=='__main__':main()
