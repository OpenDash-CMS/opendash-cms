"""Exercise the 0084 storefront upgrade and backup on synthetic in-memory databases."""

import pathlib
import sqlite3

db = sqlite3.connect(":memory:")
for p in sorted(
    (pathlib.Path(__file__).resolve().parents[1] / "migrations").glob("*.sql")
):
    if p.name.startswith("0085"):
        break
    try:
        db.executescript(p.read_text())
    except Exception:
        print(p)
        raise
db.executescript("""
PRAGMA foreign_keys=ON;
INSERT INTO content_types(key,definition_json,owner_kind,provider_status,declaration_state,version)
VALUES ('product','{}','core','active','declared',1);
INSERT INTO taxonomy_definitions(key,label,hierarchical,public,settings_json,owner_kind,provider_status,declaration_state)
VALUES('product_tag','Product tags',0,1,'{}','core','active','declared');
INSERT INTO content_type_taxonomy_eligibility(content_type_key,taxonomy_kind,owner_kind,provider_status,declaration_state)
VALUES ('product','product_tag','core','active','declared');
""")
for occupied in (False, True):
    with sqlite3.connect(":memory:") as shop:
        db.backup(shop)
        shop.execute("pragma foreign_keys=on")
        if occupied:
            shop.execute(
                "INSERT INTO taxonomy_definitions(key,label,hierarchical,public,settings_json,owner_kind,provider_status,declaration_state) VALUES('product_brand','Existing',0,1,'{}','user','active','declared')"
            )
        shop.executescript(p.read_text())
        assert shop.execute(
            "SELECT label FROM taxonomy_definitions WHERE key='product_brand'"
        ).fetchone()[0] == ("Existing" if occupied else "Brands")
        assert shop.execute(
            "SELECT count(*) FROM content_type_taxonomy_eligibility WHERE content_type_key='product'"
        ).fetchone()[0] == (2 if occupied else 3)
        assert not list(shop.execute("PRAGMA foreign_key_check"))
        restored = sqlite3.connect(":memory:")
        shop.backup(restored)
        assert restored.execute("PRAGMA integrity_check").fetchone() == ("ok",)
        assert restored.execute(
            "SELECT count(*) FROM commerce_attributes"
        ).fetchone() == (0,)
        print("PASS 0084 -> 0085, SQLite backup, occupied =", occupied)
