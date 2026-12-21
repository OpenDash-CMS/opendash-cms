"""Extra Full Page Cache checks. Fault injection runs only on a disposable site."""
import argparse
import http.client
import json
import os
import pathlib
import secrets
import sqlite3
import subprocess
import tempfile
import time
from urllib.parse import urlsplit

from e2e_helpers import StdlibAPI, free_port, make_png
from full_page_cache_benchmark import clear, read, server, setup, stats


def warm(api, conn):
    clear(api)
    before = stats(api)
    for _ in range(5):
        read(conn, "/")
    assert stats(api)["hits"] > before["hits"]


def verify(api, conn, token, db):
    path = "/api/admin/settings/public"
    old = api.json("GET", path)
    for origin in (None, api.base):
        api.update(path, dict(public_origin=origin, content_language=old["content_language"],
                              indexing_enabled=True))
        if origin is None:
            before = stats(api)
            read(conn, "/")
            read(conn, "/")
            assert stats(api)["bypass_by_reason"]["origin"] == before["bypass_by_reason"]["origin"] + 2
            print("Missing public origin PASS")
    seo = api.json("GET", "/api/admin/seo/home")
    warm(api, conn)
    payload = dict(jsonrpc="2.0", id=1, method="tools/call", params=dict(
        name="update_home_seo", arguments=dict(version=seo["version"], allow_public_update=True, title="MCP version")))
    reply = StdlibAPI(api.base).json("POST", "/mcp", payload, headers={"Authorization": f"Bearer {token}"})
    assert not reply["result"].get("isError"), reply
    assert b"MCP version" in read(conn, "/")[0]
    print("MCP PASS")
    media = api.json("POST", "/api/admin/media", make_png(), content_type="image/png",
                     headers={"X-File-Name": "cache.png"})
    path = "/api/admin/media/" + media["id"]
    _, headers = api.request("GET", path)
    tag = next(v for k, v in headers.items() if k.lower() == "etag")
    warm(api, conn)
    before = stats(api)
    api.json("DELETE", path, headers={"If-Match": tag}, expected=(200, 202, 204))
    read(conn, "/")
    assert stats(api)["hits"] == before["hits"]
    print("Media delete PASS")
    for hot in (False, True):
        if hot:
            warm(api, conn)
        else:
            clear(api)
        before = stats(api)
        # SQLx must fail to decode this BLOB as String, even though SQLite accepts it.
        with sqlite3.connect(db) as fixture:
            fixture.execute("INSERT OR REPLACE INTO site_global_option_values(option_key,value_json) "
                            "VALUES('_commerce_enabled', x'FF')")
        read(conn, "/", code=500)
        after = stats(api)
        assert after["bypass_by_reason"]["error"] == before["bypass_by_reason"]["error"] + 1, after
        assert all(after[k] == before[k] for k in ("hits", "misses"))
        with fixture:
            fixture.execute("DELETE FROM site_global_option_values WHERE option_key='_commerce_enabled'")
        fixture.close()
        print("Commerce read failure PASS", hot)


def wait_job(api, job):
    for _ in range(600):
        result = api.json("GET", "/api/admin/operations/jobs/" + job)
        if result["state"] == "succeeded":
            return result
        assert result["state"] != "failed", job
        time.sleep(.2)
    raise TimeoutError(job)


def backup_restore(api):
    ops = "/api/admin/operations/"
    key = secrets.token_hex(16)
    job = api.json("POST", ops + "backups", dict(passphrase=key, confirm_passphrase=key,
                   reason="Cache test"), expected=(202,))["id"]
    wait_job(api, job)
    data = api.json("GET", ops + "backups/" + job + "/file")
    upload = api.json("POST", ops + "restore-uploads", data, content_type="application/octet-stream")
    restore = api.json("POST", ops + "restores", dict(upload_id=upload["upload_id"], passphrase=key,
                       reason="Cache test"), expected=(202,))["id"]
    target = json.loads(wait_job(api, restore)["summary_json"])["target_root"]
    return pathlib.Path(target).resolve(), restore


def check_safe_mode(api, password, generation):
    api.login("admin", password)
    conn = http.client.HTTPConnection(urlsplit(api.base).netloc, timeout=30)
    try:
        before = stats(api)
        read(conn, "/")
        read(conn, "/")
        after = stats(api)
        assert not after["entries"] and not after["hits"]
        assert after["bypass_by_reason"]["mode"] == before["bypass_by_reason"]["mode"] + 2
        api.json("POST", "/api/admin/operations/recovery/activate",
                 dict(password=password, expected_generation=generation))
        warm(api, conn)
        assert b"MCP version" in read(conn, "/")[0]
        print("Restore, Safe Mode and activation PASS")
    finally:
        conn.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=pathlib.Path)
    binary = parser.parse_args().binary.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="opendash-writers-") as root:
        site = pathlib.Path(root).resolve()
        db = site / "database/opendash.sqlite"
        port = free_port()
        password = secrets.token_hex(16) + "aA!"
        with server(binary, site, port, True) as (api, _):
            setup(api, password)
            env = {k: v for k, v in os.environ.items() if not k.startswith("OPENDASH_")}
            env.update(OPENDASH_SITE_ROOT=str(site), OPENDASH_DB_PATH=str(db))
            result = subprocess.run([str(binary), "token", "create", "--name", "cache-test",
                                     "--preset", "full_stack_developer", "--json"],
                                    cwd=site, env=env, capture_output=True, check=True)
            conn = http.client.HTTPConnection(urlsplit(api.base).netloc, timeout=30)
            try:
                verify(api, conn, json.loads(result.stdout)["token"], db)
            finally:
                conn.close()
            restored, generation = backup_restore(api)
        assert site in restored.parents
        with server(binary, restored, port, True) as (api, _):
            check_safe_mode(api, password, generation)
        with server(binary, site, port, True, "--dev") as (api, _):
            api.login("admin", password)
            conn = http.client.HTTPConnection(urlsplit(api.base).netloc, timeout=30)
            try:
                before = stats(api)
                read(conn, "/")
                read(conn, "/")
                assert stats(api)["bypass_by_reason"]["mode"] == before["bypass_by_reason"]["mode"] + 2
                print("Dev mode PASS")
            finally:
                conn.close()


if __name__ == "__main__":
    main()
