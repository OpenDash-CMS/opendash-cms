"""Test an unsigned staging candidate on two disposable local CMS sites."""
import argparse
import json
import os
import secrets
import shutil
import subprocess
import tempfile
from pathlib import Path

from e2e_helpers import StdlibAPI, free_port, stop_server, wait_for_health
from full_page_cache_benchmark import setup
from updates_readiness import BASE, builder


def probe(binary, site, url, public, populated):
    port = free_port()
    base = f"http://127.0.0.1:{port}"
    (site / "database").mkdir(parents=True)
    env = {k: v for k, v in os.environ.items() if not k.startswith("OPENDASH_")}
    env.update(OPENDASH_HOST="127.0.0.1", OPENDASH_PORT=str(port), OPENDASH_SITE_ROOT=str(site),
               OPENDASH_DB_PATH=str(site / "database/opendash.sqlite"), OPENDASH_UPDATES_URL=url or base+"/updates/v1/",
               OPENDASH_UPDATES_TEST_PUBKEY_HEX=public, OPENDASH_UPDATES_ALLOW_LOOPBACK="1")
    with (site / "server.log").open("wb") as log:
        proc = subprocess.Popen([str(binary), "--site", str(site)], cwd=site, env=env, stdout=log, stderr=log)
    try:
        wait_for_health(base, proc)
        api = StdlibAPI(base)
        password = secrets.token_hex(16) + "aA!"
        if populated:
            setup(api, password)
        else:
            api.json("POST", "/auth/setup", dict(username="admin", password=password))
            api.login("admin", password)
        result = api.json("GET", "/api/admin/updates?refresh=true")
        assert result["feed_status"] == "fresh" and result["inventory_status"] == "ready", result
        assert not any(p["kind"] == "plugin" for p in result["packages"]), result
        print("PASS", "populated" if populated else "clean", "fresh feed and installed inventory")
        return proc, env["OPENDASH_UPDATES_URL"]
    except BaseException:
        stop_server(proc)
        raise


def smoke(binary, candidate):
    source = builder["resolve_v1_dir"](candidate)
    builder["check_built_feed"](source, BASE)
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp).resolve()
        first = root / "clean"
        dest = first / "updates/v1"
        dest.mkdir(parents=True)
        index = json.loads((source / "index.json").read_bytes())
        # Only the throwaway copy uses loopback-relative URLs and a disposable test key.
        for pkg in index["packages"]:
            pkg["download_url"] = pkg["download_url"].removeprefix(BASE)
            path = dest / pkg["download_url"]
            path.parent.mkdir(exist_ok=True, parents=True)
            shutil.copyfile(source / pkg["download_url"], path)
        doc = dest / "index.json"
        doc.write_text(json.dumps(index, ensure_ascii=False), encoding="utf-8")
        builder["check_built_feed"](dest)
        keys = json.loads(subprocess.check_output([str(binary), "updates", "keygen", "--out-dir",
                                                   str(root/"keys"), "--json"], cwd=root))
        subprocess.run([str(binary), "updates", "sign-index", "--index", str(doc),
                        "--key-file", keys["private_key_path"], "--key-id", "opendash-2026-primary",
                        "--json"], check=True, cwd=root, stdout=subprocess.DEVNULL)
        proc, url = probe(binary, first, None, keys["public_key_hex"], False)
        try:
            second, _ = probe(binary, root / "populated", url, keys["public_key_hex"], True)
            stop_server(second)
        finally:
            stop_server(proc)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--candidate", required=True, type=Path)
    args = parser.parse_args()
    smoke(args.binary.resolve(strict=True), args.candidate)
