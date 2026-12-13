"""Offline release and project-update tests. No checkout required for fixtures."""
import io
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock
import zipfile

import distribution as d


def fixture(v):
    data = {k: b"fixture" for k in d.BASE}
    data["plugin.json"] = d.encode(dict(name=d.KIT, version=v))
    data.update({f"skills/{s}/SKILL.md": (s+v).encode() for s in d.SKILLS})
    return data


def candidate(v):
    files = {k[7:]: b for k, b in fixture(v).items() if k.startswith("skills/")}
    return dict(version=v, metadata=d.digest(v.encode()),
                files={k: d.digest(b) for k, b in files.items()}), files


class Tests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.state = self.root/".agents"/d.KIT
        self.live = self.root/".agents/skills"
        self.first = candidate("1.3.0")
        self.second = candidate("1.4.0")

    def run_action(self, action, package=None):
        return d.manage(self.root, action, package)

    def test_inventory(self):
        here = Path(__file__).parent
        pack = runpy.run_path(str(here/"pack-plugin.py"))
        self.assertEqual(sorted(pack["SKILL_NAMES"]), d.SKILLS)
        output = self.root/"test"
        pack["build_plugin_dir"](here, here.parents[2]/".agents/skills", output)
        self.assertEqual(sorted(p.relative_to(output).as_posix() for p in output.rglob("*")
                                if p.is_file()), d.decode((here/"distribution-files.json").read_bytes()))

    def test_sources(self):
        kit = self.root/"package"
        files = fixture("1.4.0")
        for name, value in files.items():
            path = (kit if name in d.BASE else self.root/".agents")/name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(value)
        (kit/"distribution-files.json").write_bytes(d.encode(sorted(files)))
        def git(*args):
            subprocess.run(["git", "-c", "core.autocrlf=false", "-c", "user.name=Test",
                            "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false",
                            *args], cwd=self.root, check=True, capture_output=True)
        git("init")
        git("add", ".")
        git("commit", "-m", "fixture")
        def collect():
            return d.source_files(self.root, kit, "HEAD")
        self.assertEqual(collect(), files)
        extra = kit/"rules/.env"
        extra.write_bytes(b"extra")
        with self.assertRaises(ValueError):
            collect()
        extra.unlink()
        (kit/"plugin.json").write_bytes(b"dirty")
        with self.assertRaises(ValueError):
            collect()
        (kit/"plugin.json").unlink()
        with self.assertRaises(ValueError):
            collect()

    def test_limits(self):
        d.bounds([d.MEMBER]*4)
        d.bounds([0]*256)
        for sizes in ([1]*257, [d.MEMBER+1], [d.MEMBER]*4+[1]):
            with self.assertRaises(ValueError):
                d.bounds(sizes)
        for size in (d.META, d.ZIP):
            path = self.root/"size"
            with path.open("wb") as stream:
                stream.truncate(size)
            self.assertEqual(len(d.read(path, size)), size)
            with self.assertRaises(ValueError):
                d.read(path, size-1)
        for v in ("1", "v1.2.3", "../", "1.0.00"):
            with self.assertRaises(ValueError):
                d.version(v)

    def test_pins(self):
        self.assertEqual(d.check_tag("1.4.0", None), "theme-kit-v1.4.0")
        for tag in ("v1.4.0", "theme-kit-v1.3.0", "latest", ""):
            with self.assertRaises(ValueError):
                d.check_tag("1.4.0", tag)
        with self.assertRaises(ValueError):
            d.artifacts(fixture("1.4.0"), "HEAD")

    def test_archive(self):
        for key in ("../bad", "/bad", "skills/fake/a", "skills/opendash-theme/CON",
                    "skills/opendash-theme/skill.md", "skills/opendash-theme/..\\a"):
            with self.assertRaises(ValueError):
                d.inventory([*fixture("1.4.0"), key])
        package = d.artifacts(fixture("1.4.0"), "a"*40)
        self.assertEqual(package, d.artifacts(fixture("1.4.0"), "a"*40))
        for k, content in package.items():
            (self.root/k).write_bytes(content)
        meta = self.root/f"{d.KIT}-1.4.0.json"
        pin = d.digest(meta.read_bytes())
        d.verify(meta, pin)
        with self.assertRaises(ValueError):
            d.verify(meta, "b"*64)
        for name, content in package.items():
            (self.root/name).write_bytes(content+b"!")
            with self.assertRaises(ValueError):
                d.verify(meta, pin)
            (self.root/name).write_bytes(content)
        m = d.decode(meta.read_bytes())
        buf = io.BytesIO()
        with zipfile.ZipFile(buf, "w") as z:
            z.writestr("../evil", b"bad")
        archive = buf.getvalue()
        (self.root/m["archive"]).write_bytes(archive)
        m.update(size=len(archive), sha256=d.digest(archive))
        meta.write_bytes(d.encode(m))
        (self.root/"SHA256SUMS").write_bytes(d.checksums(meta.stem, d.encode(m), archive))
        with self.assertRaisesRegex(ValueError, "unexpected archive"):
            d.verify(meta, d.digest(meta.read_bytes()))

    def test_update(self):
        sentinel = self.live/"other/SKILL.md"
        sentinel.parent.mkdir(parents=True)
        sentinel.write_bytes(b"keep")
        self.run_action("install", self.first)
        self.run_action("install", self.first)
        with self.assertRaises(ValueError):
            self.run_action("install", self.second)
        self.run_action("update", self.second)
        self.assertEqual(self.run_action("status"), self.second[0])
        self.assertEqual(self.run_action("rollback"), self.first[0])
        self.assertEqual(sentinel.read_bytes(), b"keep")
        with d.locked(self.state):
            with self.assertRaises(ValueError):
                self.run_action("status")

    def test_refusal(self):
        folder = self.live/d.SKILLS[0]
        folder.mkdir(parents=True)
        with self.assertRaises(ValueError):
            self.run_action("install", self.first)
        folder.rmdir()
        self.run_action("install", self.first)
        extra = folder/"custom"
        extra.write_bytes(b"local")
        with self.assertRaises(ValueError):
            self.run_action("update", self.second)
        extra.unlink()
        (folder/"SKILL.md").write_bytes(b"custom")
        with self.assertRaises(ValueError):
            self.run_action("update", self.second)
        path = self.state/"receipt.json"
        obj = d.decode(path.read_bytes())
        obj["current"]["files"]["other/file"] = "a"*64
        path.write_bytes(d.encode(obj))
        with self.assertRaisesRegex(ValueError, "unknown skill"):
            self.run_action("status")

    def test_link(self):
        real = self.root/"real"
        real.mkdir()
        alias = self.root/".agents"
        if os.name == "nt":
            subprocess.run(["cmd", "/c", "mklink", "/J", alias, real], check=True)
        else:
            alias.symlink_to(real, target_is_directory=True)
        with self.assertRaises(ValueError):
            self.run_action("install", self.first)
        self.assertEqual(list(real.iterdir()), [])

    def test_moves(self):
        original = Path.rename
        for action, moves in (("install", 7), ("update", 14), ("rollback", 14)):
            for index in range(moves):
                with self.subTest(action=action, index=index):
                    if (self.root/".agents").exists():
                        shutil.rmtree(self.root/".agents")
                    if action != "install":
                        self.run_action("install", self.first)
                    if action == "rollback":
                        self.run_action("update", self.second)
                    def crash(src, dest):
                        nonlocal index
                        original(src, dest)
                        if index == 0:
                            raise InterruptedError
                        index -= 1
                    with mock.patch.object(Path, "rename", crash), self.assertRaises(InterruptedError):
                        self.run_action(action, self.second)
                    if action == "install":
                        self.run_action("install", self.first)
                    expected = self.second if action == "rollback" else self.first
                    self.assertEqual(self.run_action("status"), expected[0])

    def test_process_kill(self):
        self.run_action("install", self.first)
        for mode in ("before", "after"):
            code = """
import os
from test_distribution import d, candidate, Path
original = d.atomic
def crash(path, obj):
    if path.name == 'receipt.json':
        if MODE == 'after':
            original(path, obj)
        os._exit(47)
    original(path, obj)
d.atomic = crash
d.manage(Path(PROJECT), 'update', candidate('1.4.0'))
"""
            result = subprocess.run([sys.executable, "-c",
                f"MODE={mode!r}; PROJECT={str(self.root)!r}\n"+code], cwd=Path(__file__).parent)
            self.assertEqual(result.returncode, 47)
            if mode == "before":
                target = self.live/d.SKILLS[0]/"SKILL.md"
                original = target.read_bytes()
                target.write_bytes(b"customer")
                with self.assertRaises(ValueError):
                    self.run_action("status")
                self.assertEqual(target.read_bytes(), b"customer")
                target.write_bytes(original)
            expected = self.first if mode == "before" else self.second
            self.assertEqual(self.run_action("status"), expected[0])


if __name__ == "__main__":
    unittest.main()
