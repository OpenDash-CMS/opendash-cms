"""Verify squashed V1 baseline commerce tables, attribute filter seeding, and SQLite backup integrity."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import pathlib
import sqlite3

db = sqlite3.connect(":memory:")
mig_dir = pathlib.Path(__file__).resolve().parents[3] / "migrations"
sql_files = sorted(mig_dir.glob("*.sql"))
assert sql_files, f"No SQL migrations found in {mig_dir}"
for p in sql_files:
    db.executescript(p.read_text(encoding="utf-8"))

db.execute("PRAGMA foreign_keys = ON")
assert db.execute("PRAGMA integrity_check").fetchone() == ("ok",)
assert not list(db.execute("PRAGMA foreign_key_check"))

for table in (
    "commerce_product_meta",
    "commerce_variants",
    "commerce_orders",
    "commerce_attributes",
    "commerce_attribute_values",
):
    found = db.execute(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name = ?",
        (table,),
    ).fetchone()
    assert found is not None, f"Missing commerce table: {table}"

db.execute(
    "INSERT INTO commerce_attributes(id, code, labels, filterable, kind) VALUES (1, 'color', '{}', 1, 'variant')"
)
db.commit()
restored = sqlite3.connect(":memory:")
db.backup(restored)
assert restored.execute("PRAGMA integrity_check").fetchone() == ("ok",)
assert not list(restored.execute("PRAGMA foreign_key_check"))
assert restored.execute("SELECT count(*) FROM commerce_attributes").fetchone() == (1,)
print("PASS V1 baseline commerce schema and SQLite backup check")
