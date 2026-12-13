"""Executable recipes for disposable local hosts. No repo, site files or CLI needed."""
import json
import os
from pathlib import Path
import re
import sys
from urllib.request import Request, build_opener, HTTPRedirectHandler, ProxyHandler
from urllib.error import HTTPError


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def request(path, body=None):
    headers = {"Authorization": "Bearer " + os.environ["OPENDASH_TOKEN"],
               "Content-Type": "application/json"}
    data = None if body is None else json.dumps(body).encode()
    with build_opener(ProxyHandler({}), NoRedirect()).open(Request(base + path, data=data, headers=headers), timeout=45) as r:
        return json.load(r)


def call(tool, args, path, data=None, reject=False):
    if transport == "rest":
        try:
            result = request("/api/v1/" + path, data)
        except HTTPError as err:
            if reject and err.code in (400, 422):
                return
            raise RuntimeError((path, err.code)) from None
    else:
        reply = request("/mcp", {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                                 "params": {"name": tool, "arguments": args}})
        result = reply["result"]
        if result.get("isError"):
            if reject:
                return
            raise RuntimeError((tool, "tool failed"))
        result = json.loads(result["content"][0]["text"])
    if reject:
        raise AssertionError("Malformed declaration accepted")
    return result


def run(recipe):
    source, slug = recipe["source_slug"], recipe["new_slug"]
    prefix = "themes/" + slug
    args = {"slug": slug}
    before = call("list_themes", {}, "themes")["selection"]
    types = call("list_field_types", {}, "field-types")["items"]
    groups = call("list_field_sets", {}, "field-sets")["items"]
    assert any(row["id"] == "repeater" for row in types)
    assert any(row["id"] == "core/section_header" for row in groups)
    repeat = call("get_field_type_schema", {"type": "repeater"}, "field-types/repeater")
    assert "studio_block" in repeat["contexts"]
    group = call("get_field_set_schema", {"id": "core/section_header"}, "field-sets/core/section_header")
    assert "heading" in [field["key"] for field in group["fields"]]
    for kind in ("field", "field-set", "block", "theme", "builder"):
        assert "$defs" in call("schema_get", {"kind": kind}, "schemas/" + kind)

    call("fork_theme", {"source_slug": source, "new_slug": slug},
         "themes/" + source + "/fork", {"new_slug": slug})

    def read(path):
        return call("read_theme_file", dict(args, path=path), prefix + "/files/" + path)["content"]

    def batch(files, reject=False):
        return call("write_theme_files", dict(args, files=files), prefix + "/files/batch",
                    {"files": files}, reject)

    def file(path, content):
        return {"path": path, "content": content if isinstance(content, str) else json.dumps(content)}

    manifest = json.loads(read("theme.json"))
    assert manifest["theme_id"] == slug
    manifest.setdefault("options", []).append({"type": "text", "key": "banner_note",
                                               "label": "Banner note", "default": "Visit us", "public": True})
    block = {"schema_version": 1, "category": "content", "id": slug + "/highlights",
             "render": "render.html", "title": "Highlights", "fields": [
                 {"use_field_set": group["id"], "pick": ["heading"], "flatten": True},
                 {"key": "cards", "label": "Cards", "type": "repeater", "max_items": 4,
                  "fields": [{"type": "text", "key": "caption", "label": "Caption"}]}]}
    props = {"heading": recipe["heading"], "cards": [{"caption": "By appointment"}]}
    marker = "<!-- od:" + block["id"] + " " + json.dumps({"id": "highlights", "props": props}) + " /-->"
    home = read("index.html")
    anchor = "<!-- /od:core/column -->"
    assert anchor in home
    home = home.replace(anchor, marker + "\n" + anchor, 1)
    template = ('<aside class="remote-highlights"><h2>{{ heading }}</h2>'
                '{% for card in cards %}<p>{{ card.caption }}</p>{% endfor %}</aside>')
    block_path = "blocks/highlights/block.json"
    render = file("blocks/highlights/render.html", template)
    batch([file(block_path, dict(block, fields=[{"use_field_set": "core/unknown"}])), render], True)
    pattern = {"schema_version": 1, "title": "Welcome", "blocks": [
        {"id": "welcome", "block_id": "core/section", "children": [
            {"id": "welcome-title", "block_id": "core/heading", "props": {"text": recipe["heading"]}}]}]}
    batch([file("theme.json", manifest), file("index.html", home), file(block_path, block), render,
           file("patterns/welcome.json", pattern),
           {"path": "assets/swatch.png", "content_base64": recipe["blueprint"]["media"][0]["data_base64"]}])
    assert read("blocks/highlights/render.html") == template
    check = call("validate_theme", args, prefix + "/validate", {})
    assert check["valid"] and not check["diagnostics"], check
    bp = recipe["blueprint"]
    for dry in (True, False):
        call("blueprint_apply", {"blueprint": bp, "mode": "upsert", "dry_run": dry},
             "blueprint/apply?mode=upsert&dry_run=" + str(dry).lower(), bp)
    detail = bp["menus"][0]["items"][1]
    for route, expected in [("/", recipe["heading"]), ("/inquiry", "Send inquiry"),
                            (detail["url"], detail["label"])]:
        preview = call("preview_theme_route", dict(args, route=route), prefix + "/preview", {"route": route})
        assert preview["status"] == 200 and expected in preview["html"], (route, preview["status"], expected)
        if route == "/":
            assert "By appointment" in preview["html"]
    assert before == call("list_themes", {}, "themes")["selection"]
    print("PASS", transport, slug, "validated, seeded and previewed without activation", flush=True)


if __name__ == "__main__":
    base, transport, case = sys.argv[1:]
    if not re.fullmatch(r"http://127\.0\.0\.1:[0-9]+", base) or case not in ("service", "shop") or transport not in ("rest", "mcp"):
        raise SystemExit("Use a disposable loopback site, rest|mcp and service|shop")
    run(json.loads((Path(__file__).parent / case / "recipe.json").read_text()))
