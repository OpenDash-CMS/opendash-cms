"""Offline readiness regressions. Ephemeral test key, no production signer."""
import base64
import json
import subprocess
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from pathlib import Path
from unittest.mock import patch

import updates_readiness as u


def release(version="0.6.0"):
    tag = "v" + version
    names = ["SHA256SUMS.txt", "release-index.json"]
    for arch in ("aarch64", "x86_64"):
        for os in ("apple-darwin", "unknown-linux-musl"):
            names.append(f"opendash-{tag}-{arch}-{os}.tar.gz")
    names.append(f"opendash-{tag}-x86_64-pc-windows-msvc.zip")
    return dict(tag_name=tag, html_url=u.RELEASES + tag, draft=False, prerelease=False,
                published_at="2026-12-19T13:40:22Z",
                assets=[dict(name=name, state="uploaded", size=10) for name in names])


class Readiness(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.source = self.root / "updates-v1"
        self.out = self.root / "stage"

    def build(self, folder, version):
        src = self.root / "fixture"
        src.mkdir(exist_ok=True)
        (src / "theme.json").write_text(json.dumps(dict(theme_id="one-theme", version=version)))
        cfg = self.root / "config.json"
        cfg.write_text(json.dumps(dict(core=dict(latest_version="0.2.1", release_url=u.RELEASES+"v0.2.1"),
                                       themes=[dict(source=str(src))])))
        u.builder["build_feed"](cfg, folder)
        return json.loads((folder / "index.json").read_bytes())

    def sign(self, index):
        raw = json.dumps(index).encode()
        (self.source / "index.json").write_bytes(raw)
        key, signature = subprocess.check_output(["node", "-e", """
            const c = require('node:crypto');
            const {publicKey,privateKey} = c.generateKeyPairSync('ed25519');
            console.log(publicKey.export({format:'jwk'}).x);
            console.log(c.sign(null,require('node:fs').readFileSync(0),privateKey).toString('base64'));
        """], input=b"opendash-updates-v1\0" + raw).decode().split()
        (self.source / "index.json.sig").write_text(json.dumps(dict(
            schema_version=1, key_id="opendash-2026-primary", algorithm="ed25519", signature_base64=signature)))
        pin = patch.object(u, "PRIMARY", base64.urlsafe_b64decode(key + "=").hex())
        pin.start()
        self.addCleanup(pin.stop)

    def test_renew(self):
        index = self.build(self.source, "1.0.0")
        index.update(generated_at="2020-01-01T00:00:00Z", expires_at="2020-01-08T00:00:00Z")
        package = index["packages"][0]
        archive = self.source / package["download_url"]
        package["download_url"] = u.BASE + package["download_url"]
        self.sign(index)
        original = (self.source / "index.json").read_bytes()
        with self.assertRaises(ValueError):
            u.prepare(self.source, self.out, 2, release())
        result = u.prepare(self.source, self.out, 1, release())
        self.assertEqual((result["core"], result["sequence"]), ("0.6.0", 2))
        dest = self.out / "updates-v1"
        self.assertFalse((dest / "index.json.sig").exists())
        self.assertEqual((dest / archive.relative_to(self.source)).read_bytes(), archive.read_bytes())
        self.assertEqual((self.source / "index.json").read_bytes(), original)
        with self.assertRaises(ValueError):
            u.prepare(self.source, self.out, 1, release())
        (self.source / "index.json").write_bytes(original + b" ")
        with self.assertRaisesRegex(ValueError, "signature"):
            u.signed_index(self.source)

    def test_upgrade(self):
        old = self.build(self.source, "1.0.0")
        self.sign(old)
        delta = self.root / "delta" / "updates-v1"
        self.build(delta, "1.0.0")
        with self.assertRaises(ValueError):
            u.prepare(self.source, self.out, 1, release(), delta)
        self.assertFalse(self.out.exists())
        self.build(delta, "2.0.0")
        u.prepare(self.source, self.out, 1, release(), delta)
        pkg = json.loads((self.out / "updates-v1/index.json").read_bytes())["packages"][0]
        self.assertEqual(pkg["version"], "2.0.0")
        self.assertEqual(pkg["known_version_digests"]["1.0.0"], old["packages"][0]["content_digest"])

    def test_same_core_repairs_url_and_preserves_advisory(self):
        index = self.build(self.source, "1.0.0")
        index["core"].update(latest_version="0.6.0", security_advisory=True)
        self.sign(index)
        with self.assertRaisesRegex(ValueError, "downgrade"):
            u.prepare(self.source, self.out, 1, release("0.5.0"))
        u.prepare(self.source, self.out, 1, release())
        core = json.loads((self.out / "updates-v1/index.json").read_bytes())["core"]
        self.assertEqual(core["release_url"], release()["html_url"])
        self.assertTrue(core["security_advisory"])

    def test_archive_changed(self):
        index = self.build(self.source, "1.0.0")
        self.sign(index)
        archive = self.source / index["packages"][0]["download_url"]
        archive.write_bytes(archive.read_bytes() + b"unexpected")
        with self.assertRaisesRegex(ValueError, "Size mismatch"):
            u.prepare(self.source, self.out, 1, release())
        self.assertFalse(self.out.exists())

    def test_history(self):
        pkg = dict(version="1.0.0", content_digest="a"*64)
        for history in ({"1.0.0": "b"*64}, {f"0.0.{n}": "b"*64 for n in range(32)}):
            with self.assertRaises(ValueError):
                u.remember(pkg, history)

    def test_release(self):
        for change in (dict(assets=[]), dict(draft=True), dict(prerelease=True), dict(html_url="https://example.org")):
            with self.assertRaises(ValueError):
                u.published({**release(), **change})

    def test_health(self):
        now = datetime.now(timezone.utc)
        index = dict(sequence=1, generated_at=(now-timedelta(days=1)).isoformat(),
                     core=dict(latest_version="0.6.0", release_url=release()["html_url"]))
        for seconds, status in [(0, 1), (1, 2), (72*3600, 2), (72*3600+1, 0)]:
            index["expires_at"] = (now+timedelta(seconds=seconds)).isoformat()
            self.assertEqual(u.health(index, release(), now)[0], status)
        index["expires_at"] = now.isoformat()
        self.assertEqual(u.health(index, release("0.7.0"), now)[1]["issues"], ["expired", "core_mismatch"])
        for days in (-1, 30):
            index["expires_at"] = (now+timedelta(days=days)).isoformat()
            with self.assertRaises(ValueError):
                u.health(index, release(), now)

    def test_v2_strict_envelope_and_unmodified_hub_bytes(self):
        import hashlib
        from updates_v2 import snapshot, candidate, validate
        index = self.build(self.source, "1.0.0")
        index.pop("expires_at")
        index.update(schema_version=2, generated_at="2020-01-01T00:00:00Z")
        approved = snapshot(index)
        validate(self.source, index)
        raw = json.dumps(index, indent=2) + "\n"
        response = dict(raw_index_json=raw, raw_sha256=hashlib.sha256(raw.encode()).hexdigest(),
                        sequence=1, unchanged=False)
        candidate(response, approved, self.out, 0)
        self.assertEqual(self.out.read_bytes(), raw.encode())
        with self.assertRaises(ValueError):
            candidate(response, dict(approved, packages=[]), self.out, 0)
        self.out.unlink()
        candidate(dict(response, unchanged=True), approved, self.out, 1)
        self.assertFalse(self.out.exists())
        for bad in [dict(index, expires_at=None), dict(index, sequence=0),
                    dict(index, generated_at="2999-01-01T00:00:00Z"),
                    dict(index, packages=index["packages"]*2),
                    dict(index, packages=[dict(index["packages"][0], download_url="https://example.org/pkg.zip")])]:
            with self.assertRaises(ValueError):
                validate(self.source, bad)

    def test_monitor_independent_channels(self):
        import updates_v2 as v
        first = self.build(self.source, "1.0.0")
        first["sequence"] = 40
        second = dict(first, sequence=1, schema_version=2, generated_at="2020-01-01T00:00:00Z")
        second.pop("expires_at")
        approved = v.snapshot(first)
        now = datetime.now(timezone.utc)
        first.update(generated_at=(now-timedelta(hours=1)).isoformat())
        for hours, drift, code in [(120, None, 0), (12, None, 2), (12, 2, 1), (120, 1, 1)]:
            first.update(expires_at=(now+timedelta(hours=hours)).isoformat())
            feeds = [first.copy(), second.copy()]
            if drift:
                feeds[drift-1]["packages"] = []
            def read(root, schema):
                feed = feeds[schema-1]
                (root/"index.json").write_text(json.dumps(feed))
                return feed
            with patch.object(v, "signed_index", side_effect=read):
                status, result = v.monitor([self.source]*2, approved, release("0.2.1"))
                self.assertEqual(status, code, result)
                if drift:
                    self.assertIn("error", result[drift])
                    self.assertNotIn("error", result[3-drift])


if __name__ == "__main__":
    unittest.main()
