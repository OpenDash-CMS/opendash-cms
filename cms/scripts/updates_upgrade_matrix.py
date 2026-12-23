"""Run actual releases against the same disposable SQLite sites and two signed local feeds."""
import argparse
import json
import os
import secrets
import subprocess
import tempfile
from datetime import datetime, timedelta, timezone
from pathlib import Path

from e2e_helpers import StdlibAPI, free_port, wait_for_health, stop_server
from updates_v2_fixture import serve

URL = "/api/admin/updates"


def sign(binary, root, keys, protocol, sequence, advisory=False):
    folder = root / "feeds" / protocol
    folder.mkdir(parents=True, exist_ok=True)
    index = folder / "index.json"
    now = datetime.now(timezone.utc).replace(microsecond=0)
    fixture = Path(__file__).resolve().parents[1] / "crates/opendash-server/tests/fixtures/updates-v2.json"
    data = json.loads(fixture.read_bytes())
    data.update(schema_version=int(protocol[-1]), sequence=sequence)
    data["core"]["security_advisory"] = advisory
    if protocol == "v1":
        data.update(generated_at=now.isoformat().replace("+00:00", "Z"),
                    expires_at=(now + timedelta(days=28)).isoformat().replace("+00:00", "Z"))
    index.write_text(json.dumps(data))
    index.with_suffix(".json.sig").unlink(missing_ok=True)
    subprocess.run([binary, "updates", "sign-index", "--protocol", protocol, "--index", index,
                    "--key-file", keys["private_key_path"], "--key-id", "opendash-2026-primary",
                    "--json"], cwd=root, check=True, stdout=subprocess.DEVNULL)


def boot(site, password, binary, version, url, key, protocol, sequence, error=False, allow=True, after=None):
    port = free_port()
    base = f"http://127.0.0.1:{port}"
    new = not site.exists()
    (site / "database").mkdir(parents=True, exist_ok=True)
    env = {k: v for k, v in os.environ.items() if not k.startswith("OPENDASH_")}
    env.update(OPENDASH_SITE_ROOT=str(site), OPENDASH_HOST="127.0.0.1", OPENDASH_PORT=str(port),
               OPENDASH_DB_PATH=str(site / "database/opendash.sqlite"),
               OPENDASH_UPDATES_PROTOCOL=protocol, OPENDASH_UPDATES_URL=url + protocol + "/")
    if key:
        env["OPENDASH_UPDATES_TEST_PUBKEY_HEX"] = key
    if allow:
        env["OPENDASH_UPDATES_ALLOW_LOOPBACK"] = "1"
    with (site / "server.log").open("wb") as log:
        proc = subprocess.Popen([binary, "--site", site], cwd=site, env=env, stdout=log, stderr=log)
    try:
        wait_for_health(base, proc)
        api = StdlibAPI(base)
        if new:
            api.json("POST", "/auth/setup", dict(username="admin", password=password))
        api.login("admin", password)
        result = api.json("GET", URL + "?refresh=true" + ("&include_status=true" if error else ""))
        state, core = result["state"], result["core_notice"]
        assert core["current_version"] == version, core
        assert state["last_verified_sequence"] == sequence, state
        if error:
            assert result["feed_status"] != "fresh" and not state["signature_verified"], result
            assert result["degraded_error"] or state["last_error"], state
        else:
            # 0.6.0 predates feed_status. Verify its original authenticated fields directly.
            assert state["signature_verified"] and not state["stale"] and not state["last_error"], state
            assert not result["degraded_error"], result["degraded_error"]
            if version != "0.6.0":
                assert result["feed_status"] == "fresh", state
            assert core["latest_version"] == "0.7.1" and core["update_available"] == (version != "0.7.1"), core
            if version == "0.7.1":
                assert state["feed_protocol"] == protocol and state["last_success_at"] and not state["failure_since"]
        print("PASS", site.name, version, protocol, sequence, "blocked" if error else "fresh", flush=True)
        if after:
            after(api)
    finally:
        stop_server(proc)


def conditional_checks(root, binary, pw, key):
    """A cold 304 gets one unconditional retry. Never trust a 304 after a failed check."""
    import time
    from updates_v2_fixture import Handler
    calls = []
    class Conditional(Handler):
        fail = False

        def do_GET(self):
            if self.path != "/v2/index.json":
                return super().do_GET()
            tag = self.headers.get("If-None-Match")
            calls.append(tag)
            if len(calls) == 1 or tag or self.fail:
                self.send_response(304)
                self.end_headers()
                return
            self.send_response(200)
            self.send_header("ETag", '"verified"')
            self.end_headers()
            self.wfile.write((root / "feeds/v2/index.json").read_bytes())

    def verify(api):
        assert calls == [None, None], calls
        api.json("GET", URL + "/summary")
        api.json("GET", URL + "?refresh=true")
        assert len(calls) == 2
        time.sleep(15.2)
        assert api.json("GET", URL + "?refresh=true")["feed_status"] == "fresh"
        assert calls == [None, None, '"verified"'], calls
        print("PASS cold 304 recovery, summary, cooldown and warm 304", flush=True)

    with serve(root / "feeds", Conditional) as url:
        boot(root/"conditional", pw, binary, "0.7.1", url, key, "v2", 1, after=verify)
        Conditional.fail = True
        calls.clear()
        boot(root/"conditional", pw, binary, "0.7.1", url, key, "v2", 1, True)
        assert calls == [None, None], calls


def run(binaries):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp).resolve()
        binary = binaries["0.7.1"]
        keys = json.loads(subprocess.check_output([binary, "updates", "keygen", "--out-dir", root / "keys",
                                                   "--json"], cwd=root))
        key = keys["public_key_hex"]
        pw = secrets.token_hex(16) + "aA!"
        sign(binary, root, keys, "v1", 40)
        sign(binary, root, keys, "v2", 1)
        conditional_checks(root, binary, pw, key)
        with serve(root / "feeds") as url:
            for site, path in [("step", ["0.6.0", "0.7.0", "0.7.1", "0.7.0", "0.6.0", "0.7.1"]),
                               ("direct", ["0.6.0", "0.7.1", "0.6.0"])]:
                for version in path:
                    modern = version == "0.7.1"
                    boot(root/site, pw, binaries[version], version, url, key,
                         "v2" if modern else "v1", 1 if modern else 40)
            boot(root/"step", pw, binary, "0.7.1", url, key, "v1", 40)
            boot(root/"untrusted", pw, binary, "0.7.1", url, None, "v2", 0, True)
            boot(root/"no-http", pw, binary, "0.7.1", url, key, "v2", 0, True, False)
            for seq, advisory, expected, blocked in [(1, True, 1, True), (41, False, 41, False),
                                                       (40, False, 41, True), (41, False, 41, False)]:
                sign(binary, root, keys, "v2", seq, advisory)
                boot(root/"step", pw, binary, "0.7.1", url, key, "v2", expected, blocked)
            boot(root/"step", pw, binaries["0.7.0"], "0.7.0", url, key, "v1", 40)
            # V1 retains its original same-sequence policy, independent of V2's hash binding.
            for seq, advisory, expected, blocked in [(39, False, 40, True), (40, True, 40, False),
                                                      (41, False, 41, False)]:
                sign(binary, root, keys, "v1", seq, advisory)
                boot(root/"step", pw, binary, "0.7.1", url, key, "v1", expected, blocked)
            boot(root/"step", pw, binaries["0.6.0"], "0.6.0", url, key, "v1", 41)
            # A second mirror reuses identical V2 bytes and the same persistent site anchor.
            with serve(root / "feeds") as mirror:
                boot(root/"step", pw, binary, "0.7.1", mirror, key, "v2", 41)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binaries", type=Path, nargs=3, help="Paths in order 0.6.0 0.7.0 0.7.1")
    args = parser.parse_args()
    run(dict(zip(["0.6.0", "0.7.0", "0.7.1"], [p.resolve(strict=True) for p in args.binaries])))
