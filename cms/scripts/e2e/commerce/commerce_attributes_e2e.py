"""Exercise definitions through authenticated remote tools on a disposable shop."""

import pathlib as _pathlib
import sys as _sys

_E2E_DIR = str(_pathlib.Path(__file__).resolve().parents[1])
if _E2E_DIR not in _sys.path:
    _sys.path.insert(0, _E2E_DIR)
from _env import setup_paths  # noqa: E402

setup_paths()

import json
import subprocess

from remote_website_builder_e2e import mcp_call


def prepare(ctx, binary, site, base, bp):
    token = json.loads(
        subprocess.check_output(
            [
                binary,
                "--site",
                site,
                "token",
                "create",
                "--name",
                "attributes",
                "--user",
                "admin",
                "--preset",
                "custom",
                "--scopes",
                "content:read,content:write,mcp:access",
                "--expires-days",
                "1",
                "--json",
            ]
        )
    )["token"]
    headers = {"Authorization": "Bearer " + token}
    for code, choices in [
        ("color", ["red", "blue"]),
        ("size", ["s", "xl"]),
        ("material", ["cotton"]),
    ]:
        data = dict(
            code=code,
            kind="product" if code == "material" else "variant",
            labels={"en": code},
            filterable=True,
            expected_version=0,
            values=[dict(code=v, labels={"en": v}) for v in choices],
        )
        result = ctx.request.put(
            base + "/api/v1/commerce/attributes/" + code, headers=headers, data=data
        )
        assert result.status == 200, (result.status, result.text()[:220])
        assert (
            ctx.request.put(
                base + "/api/v1/commerce/attributes/" + code, headers=headers, data=data
            ).status
            == 412
        )
        data["expected_version"] = 1
        failed, reply = mcp_call(ctx, base, token, "commerce_upsert_attribute", data)
        assert not failed and reply["version"] == 2, reply
    failed, reply = mcp_call(ctx, base, token, "commerce_list_attributes", {})
    assert not failed and len(reply["items"]) == 3
    bp["commerce"]["products"][0]["commerce"].update(
        axes={"1": "color", "2": "size"},
        attributes={"material": ["cotton"]},
        variant_attributes={
            "S01-0": {"color": "red", "size": "s"},
            "S01-B": {"color": "blue", "size": "xl"},
        },
    )


def verify(ctx, base, reader):
    api = base + "/api/public/commerce/products?"
    for q, total in [
        ("attr.color=red", 1),
        ("attr.color=red&attr.size=xl", 0),
        ("attr.color=blue&attr.size=xl&attr.material=cotton", 1),
        ("attr.color=red,blue", 1),
        ("attr.color=unknown", 0),
    ]:
        res = ctx.request.get(api + q)
        assert res.status == 200 and res.json()["total"] == total, (
            q,
            res.status,
            res.text()[:180],
        )
    assert ctx.request.get(api + "attr.color=red!").status == 400
    denied = ctx.request.put(
        base + "/api/v1/commerce/attributes/color",
        headers={"Authorization": "Bearer " + reader},
        data=dict(
            code="color",
            kind="variant",
            labels={"en": "Color"},
            values=[],
            expected_version=2,
        ),
    )
    assert denied.status == 403, denied.status
    page = ctx.new_page()
    resp = page.goto(base + "/shop?attr.color=red&attr.size=xl")
    assert resp.status == 200, resp.status
    assert page.locator('[name="attr.color"][value=red]').first.is_checked()
    assert page.locator('a[href*="/product/sample-0"]').count() == 0
    page.locator('[name="attr.size"][value=xl]').first.uncheck()
    page.locator("[data-od-shop-page] form button[type=submit]").first.click()
    page.wait_for_url(lambda url: "attr.size" not in url, timeout=7000)
    assert page.locator('a[href*="/product/sample-0"]').count()
    page.go_back()
    assert "attr.size=xl" in page.url
    page.close()
    print("PASS REST, MCP, CAS, scope, same-variant attributes, shop GET, Back")


def check_import(admin, base, csrf, pid):
    import csv
    import io
    from e2e_helpers import api_json

    def detail():
        return admin.request.get(f"{base}/api/admin/commerce/products/{pid}").json()

    def export():
        result = admin.request.get(base + "/api/admin/commerce/export/products.csv")
        assert result.status == 200
        return list(csv.reader(io.StringIO(result.text().lstrip("\ufeff"))))

    def load(rows, dry):
        data = io.StringIO()
        csv.writer(data).writerows(rows)
        return api_json(
            admin,
            "POST",
            base,
            "/api/admin/commerce/import/products.csv",
            {"csv_text": data.getvalue(), "dry_run": dry},
            csrf,
        )

    before = detail()
    rows = export()
    assert "variant.color" in rows[0] and "attr.material" in rows[0]
    assert load(rows, True)["ok"]
    assert detail() == before
    broken = [r[:] for r in rows]
    broken[-1][rows[0].index("attr.material")] = "nonexistent"
    assert not load(broken, False)["ok"]
    assert detail() == before
    for _ in range(2):
        report = load(export(), False)
        assert report["ok"], report.get("errors", [])[:1]
        current = detail()
        assert current["assignments"] == before["assignments"]
        assert len(current["assignments"]["variant_attributes"]) == 2
    print("PASS CSV dry-run, rollback and repeated upsert")
