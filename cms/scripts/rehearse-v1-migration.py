"""Exercise all supported historical databases in temporary offline roots."""
import hashlib
import json
import os
from pathlib import Path
import runpy
import sqlite3
import subprocess
import sys
import tempfile

profiles = runpy.run_path(str(Path(__file__).with_name("check-v1-migration-profiles.py")))
binary = Path(sys.argv[1]).resolve()
git, pin = profiles["git"], profiles["PIN"]


def run(*flags, expected=0):
    out = subprocess.run([binary, "migrate-v1", *flags], capture_output=True, timeout=180)
    result = json.loads(out.stdout)
    assert out.returncode == expected, (flags[0], out.returncode, result.get("diagnostics"))
    return result


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def reject_inputs(root, source, args, manifest):
    plan = root / "plan.json"
    file = source / "database/opendash.sqlite"
    original = manifest.read_bytes()
    for name in ["runtime/site.lock", "database/opendash.sqlite-wal", "database/unknown.db"]:
        path = source / name
        path.parent.mkdir(exist_ok=True)
        path.touch()
        try:
            run("plan", *args, expected=2)
        finally:
            path.unlink()
        assert not plan.exists()
    clean = file.read_bytes()
    for sql in [
        "UPDATE _sqlx_migrations SET checksum=zeroblob(48) WHERE version=1",
        "DELETE FROM _sqlx_migrations WHERE version=2",
        "UPDATE site_storage_layout SET format=1",
        "CREATE VIEW unexpected AS SELECT 42",
    ]:
        c = sqlite3.connect(file)
        c.execute(sql)
        c.commit()
        c.close()
        snapshot = json.loads(original)
        snapshot["files"]["database/opendash.sqlite"] = digest(file)
        manifest.write_text(json.dumps(snapshot))
        try:
            run("plan", *args, expected=2)
        finally:
            file.write_bytes(clean)
            manifest.write_bytes(original)
        assert not plan.exists()



def rehearse(src, root, version):
    site = root / "snapshot"
    (site / "database").mkdir(parents=True)
    file = site / "database/opendash.sqlite"
    db = sqlite3.connect(file)
    src.backup(db)
    db.execute("UPDATE site_storage_layout SET format=2")
    db.execute("INSERT INTO users(username,password_hash,role) VALUES ('test','synthetic','admin')")
    for i, kind in enumerate(["page", "post", "post", "page", "pattern"], 1):
        db.execute("""INSERT INTO content_entries(id,content_type_key,locale,translation_group_id,
            slug,title,values_json,publication_status) VALUES (?,?,'vi',?,?,?,'{}','draft')""",
                   (i, kind, str(i), f"sample-{i}", f"Example {i}"))
    db.execute("UPDATE content_entries SET publication_status='published' WHERE id<=3")
    db.execute("UPDATE content_entries SET publication_status='draft' WHERE id=3")
    db.execute("UPDATE content_entries SET trashed_at=datetime('now') WHERE id=4")
    db.execute("UPDATE sqlite_sequence SET seq=100 WHERE name='content_entries'")
    db.commit()
    db.close()
    manifest = root / "snapshot.json"
    old = digest(file)
    manifest.write_text(json.dumps(dict(version=1, source=str(site), offline=True,
                                        files={"database/opendash.sqlite": old})))
    plan = root / "plan.json"
    args = ["--source", site, "--snapshot-manifest", manifest, "--plan", plan]
    if version == 86:
        reject_inputs(root, site, args, manifest)
    result = run("plan", *args)
    assert result["source_profile"] == version
    out = root / "candidate"
    run("build", *args, "--out", out, "--expect-plan-sha256", "0" * 64, expected=2)
    assert not out.exists()
    args += ["--expect-plan-sha256", digest(plan)]
    run("build", *args, "--out", out)
    verify = ["verify", *args, "--candidate", out]
    run(*verify)
    receipt = next(root.glob(".migrate-v1/*/receipt.json"))
    original = receipt.read_bytes()
    receipt.write_bytes(b"{}")
    run(*verify, "--recover-receipt", expected=4)
    receipt.unlink()
    run(*verify, "--recover-receipt", expected=4)
    receipt.with_name("complete").unlink()
    run(*verify, expected=4)
    run(*verify, "--recover-receipt")
    run(*verify, "--recover-receipt")
    assert receipt.read_bytes() == original
    target = out / "database/opendash.sqlite"
    db = sqlite3.connect(target)
    expected_versions = [(int(p.name[:4]),) for p in sorted((profiles["CMS"] / "migrations").glob("*.sql"))]
    assert db.execute("SELECT version FROM _sqlx_migrations ORDER BY version").fetchall() == expected_versions
    assert db.execute("SELECT seq FROM sqlite_sequence WHERE name='content_entries'").fetchone() == (100,)
    assert db.execute("SELECT publication_status,has_been_published FROM content_entries WHERE id=3").fetchone() == ("draft", 1)
    db.execute("UPDATE content_entries SET title='Corrupted' WHERE id=2")
    db.commit()
    db.close()
    run(*verify, expected=4)
    assert old == digest(file)
    print(version, "PASS", flush=True)


def main():
    os.umask(0o077)
    db = sqlite3.connect(":memory:")
    db.execute(profiles["LEDGER"])
    for path in git("ls-tree", "-r", "--name-only", pin, "cms/migrations").decode().splitlines():
        if not path.endswith(".sql"):
            continue
        step = int(Path(path).name[:4])
        raw = git("show", f"{pin}:{path}")
        db.executescript(raw.decode())
        db.execute("INSERT INTO _sqlx_migrations VALUES (?, 'synthetic', CURRENT_TIMESTAMP, 1, ?, 1)",
                   (step, hashlib.sha384(raw).digest()))
        db.commit()
        if step in (72, 80, 84, 86):
            with tempfile.TemporaryDirectory() as parent:
                rehearse(db, Path(parent).resolve(), step)


if __name__ == "__main__":
    main()
