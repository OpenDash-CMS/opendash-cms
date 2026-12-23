"""Exercise the public init and serve commands in a temporary site."""
import argparse
import os
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile
import time
from urllib.error import URLError

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from _env import setup_paths
setup_paths()
from playwright.sync_api import expect, sync_playwright
from e2e_helpers import StdlibAPI, free_port, stop_server
from full_page_cache_benchmark import create


def check(binary):
    password = secrets.token_hex(16) + "aA3!"
    with tempfile.TemporaryDirectory() as tmp, sync_playwright() as pw:
        site = Path(tmp).resolve() / "my-site"
        port = free_port()
        api = StdlibAPI(f"http://127.0.0.1:{port}")
        env = {k: v for k, v in os.environ.items() if not k.startswith("OPENDASH_")}
        env.update(OPENDASH_PORT=str(port), OPENDASH_UPDATES_DISABLED="1")
        subprocess.run([binary, "init", site], cwd=tmp, env=env, check=True)
        browser = pw.chromium.launch(channel="chrome")
        for start in range(2):
            proc = subprocess.Popen([binary, "serve", "--site", site], cwd=tmp, env=env,
                                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            try:
                for _ in range(600):
                    if proc.poll() is not None:
                        raise RuntimeError("serve stopped")
                    try:
                        api.json("GET", "/api/health")
                        break
                    except URLError:
                        time.sleep(.1)
                else:
                    raise TimeoutError("serve did not become healthy")
                if not start:
                    admin = browser.new_page()
                    admin.goto(api.base + "/admin/")
                    expect(admin.locator("#auth-setup")).to_be_visible()
                    admin.close()
                    api.json("POST", "/auth/setup", {"username": "admin", "password": password})
                    api.login("admin", password)
                    create(api, "page", "quickstart")
                for width, height in [(1440, 900), (390, 844)]:
                    page = browser.new_page(viewport={"width": width, "height": height})
                    assert page.goto(api.base + "/quickstart").status == 200
                    expect(page.locator("body")).to_contain_text("OpenDash quickstart")
                    page.close()
                    print("PASS", width, "restart" if start else "initial publish")
            finally:
                stop_server(proc)
        browser.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", required=True, type=Path)
    check(parser.parse_args().binary.resolve(strict=True))
