"""Generate or verify the squashed V1 baseline database fixture (cms/fixtures/baseline_0001.sqlite).

Rebuild command:
  python3 cms/scripts/make_baseline_fixture.py --destination cms/fixtures/baseline_0001.sqlite
"""

import argparse
import hashlib
from pathlib import Path
import sqlite3
import sys

ROOT = Path(__file__).resolve().parents[2]
BASELINE_SQL = ROOT / "cms/migrations/0001_v1_baseline.sql"
SQLX_MIGRATIONS_DDL = """CREATE TABLE _sqlx_migrations (
    version BIGINT PRIMARY KEY,
    description TEXT NOT NULL,
    installed_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    success BOOLEAN NOT NULL,
    checksum BLOB NOT NULL,
    execution_time BIGINT NOT NULL
)"""


def verify_baseline_db(conn: sqlite3.Connection) -> None:
    assert conn.execute("PRAGMA integrity_check").fetchone() == ("ok",)
    fk_rows = conn.execute("PRAGMA foreign_key_check").fetchall()
    assert not fk_rows, f"Foreign key violations in baseline fixture: {fk_rows}"

    fmt = conn.execute("SELECT format FROM site_storage_layout WHERE id = 1").fetchone()
    assert fmt == (2,), f"Expected Format 2 site_storage_layout, got {fmt}"

    tables = {
        r[0]
        for r in conn.execute("SELECT name FROM sqlite_master WHERE type='table'").fetchall()
    }
    for required in ("_sqlx_migrations", "installed_packages", "content_entries", "entry_search_fts"):
        assert required in tables, f"Missing baseline table: {required}"
    assert "import_runs" not in tables, "Dead table import_runs must stay excluded from baseline"

    views = {
        r[0]
        for r in conn.execute("SELECT name FROM sqlite_master WHERE type='view'").fetchall()
    }
    for required_view in (
        "runtime_theme_revisions",
        "runtime_theme_selection",
        "runtime_plugin_revisions",
        "theme_media_locales",
    ):
        assert required_view in views, f"Missing baseline view: {required_view}"

    mig_row = conn.execute(
        "SELECT version, description, success, checksum FROM _sqlx_migrations"
    ).fetchone()
    expected_checksum = hashlib.sha384(BASELINE_SQL.read_bytes()).digest()
    assert mig_row == (1, "v1 baseline", 1, expected_checksum), (
        f"Unexpected _sqlx_migrations row: {mig_row}"
    )


def create_or_verify_baseline_fixture(destination: Path, verify_only: bool = False) -> None:
    destination = destination.resolve()
    if verify_only:
        if not destination.exists():
            print(f"Error: Fixture file not found at {destination}", file=sys.stderr)
            sys.exit(1)
        conn = sqlite3.connect(destination)
        try:
            verify_baseline_db(conn)
        finally:
            conn.close()
        print(f"PASS: Verified baseline fixture at {destination} ({destination.stat().st_size} bytes)")
        return

    destination.parent.mkdir(parents=True, exist_ok=True)
    sql_bytes = BASELINE_SQL.read_bytes()
    sql_text = sql_bytes.decode("utf-8")
    checksum = hashlib.sha384(sql_bytes).digest()

    mem = sqlite3.connect(":memory:")
    mem.execute("PRAGMA foreign_keys = ON;")
    mem.executescript(sql_text)
    mem.execute(SQLX_MIGRATIONS_DDL)
    mem.execute(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) VALUES (?, ?, ?, ?, ?)",
        (1, "v1 baseline", 1, checksum, 0),
    )
    mem.commit()
    verify_baseline_db(mem)

    tmp_dest = destination.with_suffix(".sqlite.tmp")
    if tmp_dest.exists():
        tmp_dest.unlink()
    dst = sqlite3.connect(tmp_dest)
    mem.backup(dst)
    dst.close()
    mem.close()
    tmp_dest.replace(destination)

    check = sqlite3.connect(destination)
    try:
        verify_baseline_db(check)
    finally:
        check.close()
    print(f"PASS: Baseline fixture ready at {destination} ({destination.stat().st_size} bytes)")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--destination",
        type=Path,
        default=ROOT / "cms/fixtures/baseline_0001.sqlite",
    )
    parser.add_argument(
        "--verify",
        action="store_true",
        help="Verify the existing fixture matches cms/migrations/0001_v1_baseline.sql without overwriting it",
    )
    args = parser.parse_args()
    create_or_verify_baseline_fixture(args.destination, verify_only=args.verify)
