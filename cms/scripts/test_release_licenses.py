import json
import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from release_licenses import packed, safe, revision, digest
from release_gate import next_step, TARGETS, HELPERS, validate


class Release(unittest.TestCase):
    def test_archive_public_inputs(self):
        import tarfile
        from release_licenses import PUBLIC_INPUTS, ROOT, source

        # Run the real archive filter over a small synthetic Git tree.
        media = {name for name in json.loads(
            (ROOT/"docs/operations/licensing/assets.json").read_text()
        ) if name.startswith("docs/verification/performance-media/")}
        expected = media | {
            "CONTRIBUTING.md", "CODE_OF_CONDUCT.md", "SECURITY.md", "docs/ROADMAP.md",
            ".github/PULL_REQUEST_TEMPLATE.md", ".github/ISSUE_TEMPLATE/bug.yml",
            ".github/ISSUE_TEMPLATE/feature.yml",
        }
        self.assertEqual(PUBLIC_INPUTS, expected)
        excluded = {"docs/verification/performance-media/private.png", ".github/private.md"}
        tree = "".join(f"100644 blob dummy\t{name}\0" for name in sorted(expected | excluded))
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in expected | excluded:
                (root/name).parent.mkdir(parents=True, exist_ok=True)
                (root/name).write_bytes(b"fixture")
            with (patch("release_licenses.ROOT", root),
                  patch("release_licenses.git", side_effect=["", "1", "a"*40, tree]),
                  patch("release_licenses.revision", return_value="b"*40),
                  patch("release_licenses.check_assets"),
                  patch("release_licenses.collect", return_value=[]),
                  patch("release_licenses.supplement", return_value=[])):
                evidence = root/"docs/verification/open-source-foundation-v1"
                evidence.mkdir(parents=True)
                for name in ("archive-inventory.json", "rust.tsv", "npm.tsv"):
                    (evidence/name).write_bytes(b"fixture")
                archive = source("v0.7.1", root/"out", root/"cache")
            with tarfile.open(archive) as tar:
                self.assertTrue(expected.issubset(tar.getnames()))
                self.assertTrue(excluded.isdisjoint(tar.getnames()))

    def test_notice_formatting(self):
        from release_licenses import format_notices
        raw = b"Title  \r\n\t  indented  text\t\n  \nCopyright \xc2\xa9 2026\r\n\r\n"
        expected = b"Title\n\t  indented  text\n\nCopyright \xc2\xa9 2026\n"
        self.assertEqual(format_notices(raw), expected)
        self.assertEqual(format_notices(expected), expected)

    def test_non_git(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp)
            (path/"SOURCE-REVISION.json").write_text(json.dumps(dict(commit="f"*40, tag="v1.2.3")))
            with patch.dict(os.environ, OPENDASH_SOURCE_SHA="f"*40, OPENDASH_SOURCE_TAG="v1.2.3"):
                self.assertEqual("f"*40, revision(path))
                os.environ["OPENDASH_SOURCE_SHA"] = "0"*40
                self.assertRaises(ValueError, revision, path)

    def test_input(self):
        for name in ("../outside", "db.sqlite", "a.pem", "/root/file", "runtime/log", "a\\b"):
            self.assertRaises(ValueError, safe, name, b"")
        self.assertRaises(ValueError, safe, "readme.md", b"-----BEGIN "+b"PRIVATE KEY-----")
        with tempfile.TemporaryDirectory() as tmp:
            a, b = Path(tmp)/"a", Path(tmp)/"b"
            for path in (a,b):
                packed(path, [("cms/file", b"test", 0o644)], 100)
            self.assertEqual(a.read_bytes(), b.read_bytes())
            self.assertRaises(ValueError, packed, Path(tmp)/"c", [("a",b"",420)]*2, 100)

    def test_reconcile(self):
        old = [1, "v0.6.0", "abc"]
        new = [2, "v0.7.0", "def"]
        self.assertEqual(next_step(old,new,old),"github")
        self.assertEqual(next_step(old,new,new[:2]+old[2:]),"image")
        self.assertEqual(next_step(old,new,new),"done")
        self.assertRaises(ValueError,next_step,old,new,[3,"v0.8.0","ghi"])
        self.assertRaises(ValueError,next_step,new,old,new)

    def test_assets(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            tag = "v1.0.0"
            def asset(name):
                p = folder/name
                p.write_bytes(b"asset")
                return dict(sha256=digest(p),size_bytes=5)
            targets = {}
            for t in TARGETS:
                name = "opendash-"+tag+"-"+t+(".zip" if "windows" in t else ".tar.gz")
                targets[t] = dict(archive=name, **asset(name))
            assets = {name:asset(name) for name in HELPERS | {"opendash-source-v1.0.0.tar.gz"}}
            (folder/"release-index.json").write_text(json.dumps(dict(tag=tag,targets=targets,assets=assets)))
            lines = [digest(p)+"  "+p.name+"\n" for p in folder.iterdir()]
            sums = folder/"SHA256SUMS.txt"
            sums.write_text("".join(lines))
            self.assertEqual(len(validate(folder,tag)),14)
            for bad in (lines+lines[:1], lines[1:], lines[:-1]+["0  fake\n"]):
                sums.write_text("".join(bad))
                self.assertRaises(ValueError,validate,folder,tag)

    def test_bundle_coverage(self):
        from release_licenses import FILES, verify_checksums
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            for name in (*FILES, "opendash.exe"):
                (folder/name).write_bytes(name.encode())
            manifest = dict(target="x86_64-pc-windows-msvc", source_sha="commit",
                            binary_sha256=digest(folder/"opendash.exe"))
            (folder/"release-manifest.json").write_text(json.dumps(manifest))
            lines = [digest(p)+"  "+p.name+"\n" for p in folder.iterdir()]
            sums = folder/"checksums.txt"
            sums.write_text("".join(lines))
            verify_checksums(folder, "commit")
            self.assertRaises(ValueError, verify_checksums, folder, "another")
            for bad in (lines+lines[:1], lines[1:]):
                sums.write_text("".join(bad))
                self.assertRaises(ValueError, verify_checksums, folder, "commit")
            sums.write_text("".join(lines))
            (folder/"NOTICE").write_bytes(b"changed")
            self.assertRaises(ValueError, verify_checksums, folder, "commit")

    def test_substituted_supplement(self):
        import license_evidence as evidence
        with tempfile.TemporaryDirectory() as tmp:
            cache = Path(tmp)
            dest = cache/"supplement"
            dest.mkdir()
            name = next(iter(evidence.read(evidence.SUPPLEMENT)))
            (dest/name).write_bytes(b"unreviewed")
            with self.assertRaisesRegex(ValueError, "supplement drift"):
                next(evidence.supplement(cache))
