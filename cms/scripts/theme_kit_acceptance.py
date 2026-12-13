"""Operator-only transport and artifact checks for disposable kit trials."""
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import socket
import subprocess
import time
import urllib.error
import urllib.request
import zipfile

BRIEFS = {
    "service": ("appointment-steps", "Appointment steps", "opendash-starter"),
    "shop": ("selection-guide", "Selection guide", "opendash-storefront"),
}
SKILLS = {"opendash-" + name for name in (
    "theme", "theme-design", "theme-authoring", "theme-qa", "theme-release",
    "plugin-authoring", "stitch-to-theme")}
ENV_KEYS = ("HOME", "PATH", "TMPDIR", "TEMP", "TMP", "LANG", "SYSTEMROOT",
            "USERPROFILE", "LOCALAPPDATA", "PLAYWRIGHT_BROWSERS_PATH")


def clean_env():
    return {k: os.environ[k] for k in ENV_KEYS if k in os.environ}


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def inspect_zip(path, forbidden=(), theme=False):
    names = set()
    with zipfile.ZipFile(path) as archive:
        for entry in archive.infolist():
            name = entry.filename
            parts = PurePosixPath(name).parts
            require(parts and not name.startswith("/") and "\\" not in name and ":" not in name
                    and all(not p.startswith(".") for p in parts)
                    and name.casefold() not in names and (entry.external_attr >> 28) != 10,
                    "unsafe archive entry")
            names.add(name.casefold())
            if theme:
                require(not set(name.lower().split("/")) & {
                    "database", "runtime", "uploads", "config", "backups", "template_overrides"}
                    and not name.lower().endswith((".sqlite", ".sqlite3", ".db", ".log", ".pem")),
                    "unexpected runtime file")
            data = archive.read(entry)
            require(not any(marker in data for marker in (b"-----BEGIN PRIVATE KEY", *forbidden))
                    and not re.search(rb"od_pat_[a-zA-Z0-9_-]{24,}", data), "sensitive artifact")
    if theme:
        require("theme.json" in names and "index.html" in names, "incomplete theme")
    return sha(path)


def install_kit(path, dest, expected):
    require(inspect_zip(path) == expected, "kit digest mismatch")
    with zipfile.ZipFile(path) as bundle:
        bundle.extractall(dest)
        for item in bundle.namelist():
            if not item.endswith("/"):
                require((dest / item).read_bytes() == bundle.read(item), "extraction mismatch")
    skills = dest / "opendash-theme-kit/skills"
    require({p.parent.name for p in skills.glob("*/SKILL.md")} == SKILLS, "skill inventory")
    return skills


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def api(base, token, path, data=None):
    require(re.fullmatch(r"http://127\.0\.0\.1:[0-9]+", base), "loopback only")
    require(path.startswith("/") and not path.startswith("//"), "invalid route")
    req = urllib.request.Request(base + path, headers={
        "Authorization": "Bearer " + token, "Content-Type": "application/json"},
        data=None if data is None else json.dumps(data).encode())
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect())
    try:
        with opener.open(req, timeout=25) as response:
            raw = response.read()
            require(token.encode() not in raw, "unexpected credential in response")
            return json.loads(raw)
    except urllib.error.HTTPError as error:
        raise ValueError(f"HTTP {error.code}") from None


def allowed(transport, case, path, body):
    slug = "demo-" + case
    source = BRIEFS[case][2]
    if transport == "rest":
        if body is None:
            return bool(re.fullmatch(
                r"/api/v1/(site/overview|openapi\.json|themes|blocks|patterns|field-types"
                r"(/[a-z_]+)?|field-sets(/core/[a-z_]+)?|schemas/[a-z-]+|themes/"
                + slug + r"/(icons|files(/[a-zA-Z0-9_-]+)*(/[a-zA-Z0-9_-]+\.[a-z]+)?))", path))
        if path == "/api/v1/themes/" + source + "/fork":
            return body.get("new_slug") == slug
        return path in {f"/api/v1/themes/{slug}/{suffix}" for suffix in
                        ("files/batch", "preview", "validate")}
    if path != "/mcp" or not isinstance(body, dict):
        return False
    if body.get("method") == "tools/list":
        return True
    if body.get("method") != "tools/call":
        return False
    params = body["params"]
    name, args = params["name"], params.get("arguments", {})
    if name == "fork_theme":
        return args.get("source_slug") == source and args.get("new_slug") == slug
    if name in {"list_theme_files", "read_theme_file", "write_theme_files",
                "preview_theme_route", "validate_theme", "list_theme_icons"}:
        return args.get("slug") == slug
    return name in {"site_overview", "list_themes", "list_blocks", "get_block_schema",
                    "schema_get", "list_field_types", "get_field_type_schema",
                    "list_field_sets", "get_field_set_schema", "list_patterns"}


# Copied to an empty client directory. The agent gets neither a token nor Admin access.
CLIENT = '''import json, socket
from pathlib import Path

def request(path, body=None):
    with socket.socket(socket.AF_UNIX) as sock:
        sock.settimeout(35)
        sock.connect(str(Path(__file__).with_name("operator.sock")))
        sock.sendall(json.dumps([path,body]).encode()+b"\\n")
        response=json.loads(sock.makefile("rb").readline())
        if "error" in response:
            raise RuntimeError(response["error"])
        return response["data"]
'''


def session(folder, base, token, transport, case, seconds=900, ready=print):
    endpoint = folder / "operator.sock"
    helper = folder / "connection.py"
    helper.write_text(CLIENT, encoding="utf-8")
    deadline = time.monotonic() + seconds
    discovery = False
    try:
        with socket.socket(socket.AF_UNIX) as server:
            server.bind(str(endpoint))
            server.listen(1)
            ready(f"READY {case} {transport} {base} {folder}", flush=True)
            while time.monotonic() < deadline:
                server.settimeout(max(0.01, deadline - time.monotonic()))
                client, _ = server.accept()
                with client:
                    client.settimeout(min(30, max(0.01, deadline - time.monotonic())))
                    done = False
                    try:
                        path, data = json.loads(client.makefile("rb").readline(4 * 1024 * 1024))
                        if path == "abort":
                            raise RuntimeError("agent aborted")
                        if path == "done":
                            require(discovery, "discovery required")
                            reply = {"data": "closed"}
                            done = True
                        else:
                            require(allowed(transport, case, path, data), "operation unavailable")
                            result = api(base, token, path, data)
                            if path == "/api/v1/blocks" or (path == "/mcp" and
                                    data.get("params", {}).get("name") == "list_blocks"
                                    and result.get("result") and not result["result"].get("isError")):
                                discovery = True
                            reply = {"data": result}
                    except (ValueError, KeyError, TypeError, AttributeError, OSError):
                        reply = {"error": "Rejected request or CMS error"}
                    client.sendall(json.dumps(reply).encode() + b"\n")
                    if done:
                        return
            raise TimeoutError("session expired")
    finally:
        endpoint.unlink(missing_ok=True)
        helper.unlink(missing_ok=True)
