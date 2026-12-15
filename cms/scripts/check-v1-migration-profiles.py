"""Reproduce compiled offline profiles using only the pinned historical Git tree."""
import argparse
import hashlib
import json
from pathlib import Path
import sqlite3
import subprocess

CMS = Path(__file__).resolve().parents[1]
PIN = "feaf27cc13b8c657739e1a19338c0d53474b075f"
EXPIRE = set("sessions customer_sessions admin_api_tokens oauth_clients oauth_tokens oauth_auth_codes password_reset_tokens auth_login_challenges".split())
REBUILD = {"permalink_route_claims"}
LEDGER = """CREATE TABLE _sqlx_migrations (
    version BIGINT PRIMARY KEY,
    description TEXT NOT NULL,
    installed_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    success BOOLEAN NOT NULL,
    checksum BLOB NOT NULL,
    execution_time BIGINT NOT NULL
)"""


def schema_hash(db):
    rows = list(db.execute("SELECT type,name,tbl_name,coalesce(sql,'') FROM sqlite_schema WHERE name!='sqlite_sequence' ORDER BY 1,2,3"))
    return hashlib.sha256(json.dumps(rows, ensure_ascii=False, separators=(",", ":")).encode()).hexdigest()


def tables(db):
    return {name: list(db.execute(f'PRAGMA table_info("{name}")'))
            for name, in db.execute("SELECT name FROM sqlite_schema WHERE type='table' AND name!='_sqlx_migrations'")}


def policy(name):
    if name in EXPIRE:
        return "expire"
    if name == "sqlite_sequence":
        return "sequence"
    if name in REBUILD or name.startswith(("entry_search_fts", "sitemap_", "theme_media_")):
        return "derive"
    if name == "builder_block_definitions":
        return "registrations"
    if name == "content_entries":
        return "draft_first"
    if name in {"site_smtp_settings", "contact_form_sheet_configs", "users"}:
        return "sanitize"
    return "copy"


def profile(db, target, ledger, baseline):
    src, dst = tables(db), tables(target)
    assert src.keys() - dst.keys() == {"import_runs"}
    matrix = []
    for name, columns in dst.items():
        old = [c[1] for c in src.get(name, [])]
        new = [c[1] for c in columns]
        assert set(old) <= set(new)
        defaults = {c[1]: c[4] for c in columns if c[1] not in old} if old else {}
        keys = [c[1] for c in sorted(columns, key=lambda x: x[5]) if c[5]]
        matrix.append(dict(name=name, columns=new, keys=keys, defaults=defaults,
                           rule=policy(name) if old else "new"))
    return dict(revision=1, baseline=baseline, ledger=ledger, schema=schema_hash(db),
                tables=matrix, retired=["import_runs"],
                triggers=[n for n, in target.execute("SELECT name FROM sqlite_schema WHERE type='trigger' ORDER BY name")])


def git(*args):
    return subprocess.check_output(["git", *args], cwd=CMS.parent)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    target = sqlite3.connect(":memory:")
    sql = (CMS / "migrations/0001_v1_baseline.sql").read_bytes()
    target.executescript(sql.decode())
    db = sqlite3.connect(":memory:")
    db.execute(LEDGER)
    ledger = {}
    for path in git("ls-tree", "-r", "--name-only", PIN, "cms/migrations").decode().splitlines():
        if not path.endswith(".sql"):
            continue
        step = int(Path(path).name[:4])
        raw = git("show", f"{PIN}:{path}")
        db.executescript(raw.decode())
        ledger[step] = hashlib.sha384(raw).hexdigest()
        if step in (72, 80, 84, 86):
            data = profile(db, target, ledger, hashlib.sha384(sql).hexdigest())
            output = CMS / "contracts/v1-migration" / f"{step:04}.json"
            encoded = json.dumps(data, indent=2) + "\n"
            if args.write:
                output.parent.mkdir(exist_ok=True, parents=True)
                output.write_text(encoded)
            if output.read_text() != encoded:
                raise SystemExit(f"Profile drift at {step}")
            print(step, len(data["tables"]), "verified")
    assert set(ledger) == set(range(1, 87)) - {16, 78, 79}


if __name__ == "__main__":
    main()
