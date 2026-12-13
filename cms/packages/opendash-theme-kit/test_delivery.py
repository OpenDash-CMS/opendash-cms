"""Exercise the kit as a user from an unrelated working directory."""
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SKILLS = Path(__file__).resolve().parents[3] / ".agents/skills"
QA = SKILLS / "opendash-theme-qa/scripts/verification.py"


class Delivery(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    def cli(self, script, args, data=None, code=0):
        result = subprocess.run([sys.executable, script, *args], cwd=self.root,
                                input=json.dumps(data), capture_output=True, text=True)
        self.assertEqual(result.returncode, code, result.stderr + result.stdout)
        return json.loads(result.stdout) if result.stdout else None

    def test_matrix(self):
        archive = self.root / "candidate.zip"
        for delivery in ("site", "theme"):
            for profile in ("content", "shop", "service"):
                args = ["--target", "demo", "--revision", "r1", "--profile", profile,
                        "--delivery", delivery, "--route", "home", "--route", "detail"]
                if delivery == "theme":
                    archive.write_bytes(b"first")
                    args.extend(["--zip", archive])
                report = self.cli(QA, ["template", *args])
                rows = report["checks"]
                self.assertEqual(sum(r["id"].startswith("render:") for r in rows), 8)
                for row in rows:
                    row.update(status="PASS", evidence="proof")
                def check(code, values=args):
                    self.cli(QA, ["evaluate", *values], report, code)
                check(0)
                check(1, [v if v != "demo" else "another" for v in args])
                check(1, [v if v != "r1" else "r2" for v in args])
                if profile == "content":
                    check(1, ["shop" if v == "content" else v for v in args])
                if delivery == "theme":
                    archive.write_bytes(b"changed")
                    check(1)
                    archive.write_bytes(b"first")
                rows[-1]["evidence"] = ""
                check(1)
                rows[-1].update(status="NOT APPLICABLE", reason="skip")
                check(1)
                rows.pop()
                check(1)
                rows.append(rows[0])
                check(2)

    def test_site_recovery_and_package_install_are_required(self):
        for kind, key in [("site", "recovery"), ("theme", "install")]:
            args = ["--target", "sandbox", "--revision", "r1", "--profile", "shop",
                    "--delivery", kind, "--route", "home"]
            if kind == "theme":
                path = self.root / "theme.zip"
                path.write_bytes(b"fixture")
                args.extend(["--zip", path])
            report = self.cli(QA, ["template", *args])
            for row in report["checks"]:
                row.update(status="BLOCKED" if row["id"] == key else "PASS", evidence="test")
            self.assertEqual(self.cli(QA, ["evaluate", *args], report, 1)["issues"], [key])

    def test_checkpoint(self):
        tool = SKILLS / "opendash-theme/scripts/checkpoint.py"
        sample = (SKILLS / "opendash-theme/references/continuity.md").read_text(encoding="utf-8")
        obj = json.loads(sample.split("```json")[1].split("```")[0])
        obj["target"] = "sensitive-id"
        first = self.cli(tool, ["snapshot"], obj)
        self.assertNotIn("sensitive-id", json.dumps(first))
        self.cli(tool, ["snapshot"], dict(obj, password="bad"), 2)
        self.cli(tool, ["snapshot"], dict(obj, capabilities={}), 2)
        if sys.platform == "win32":
            self.cli(tool, ["history", self.root], None, 2)
            return
        directory = self.root.resolve()
        diff = ["diff", directory]
        accept = ["accept", directory]
        self.assertEqual(self.cli(tool, diff, obj, 1)["base"], "none")
        accepted = self.cli(tool, [*accept, "none", first["observation"]], obj)
        path = directory / "history.json"
        self.assertEqual(path.stat().st_mode & 0o777, 0o600)
        original = path.read_bytes()
        self.assertNotIn(b"sensitive-id", original)
        self.assertEqual(self.cli(tool, diff, obj)["changes"], {})
        change = dict(obj, overrides={"header": "revision-2"})
        for _ in range(2):
            info = self.cli(tool, diff, change, 1)
            self.assertEqual(info["changes"]["overrides"]["added"], 1)
            self.assertEqual(path.read_bytes(), original)
        self.cli(tool, [*accept, info["base"], info["observation"]], obj, 1)
        other = dict(obj, target="foreign")
        token = self.cli(tool, diff, other, 1)["observation"]
        self.cli(tool, [*accept, accepted["base"], token], other, 1)
        self.cli(tool, [*accept, info["base"], info["observation"]], change)
        self.cli(tool, [*accept, info["base"], info["observation"]], change, 1)
        self.cli(tool, diff, change)
        path.write_bytes(original.replace(b'"home"', b'"build"'))
        self.cli(tool, diff, obj, 2)
        self.cli(tool, [*accept, "none", first["observation"]], obj, 2)

    def test_normalization(self):
        tool = SKILLS / "opendash-theme/scripts/checkpoint.py"
        sample = (SKILLS / "opendash-theme/references/continuity.md").read_text(encoding="utf-8")
        obj = json.loads(sample.split("```json")[1].split("```")[0])
        def observe():
            return self.cli(tool, ["snapshot"], obj)["observation"]
        obj["capabilities"] = {"read": "yes", "write": "yes"}
        before = observe()
        obj["capabilities"] = {"write": "yes", "read": "yes"}
        self.assertEqual(observe(), before)
        del obj["capabilities"]["write"]
        self.assertNotEqual(observe(), before)
        before = observe()
        obj["blocks"]["core/heading"].reverse()
        self.assertNotEqual(observe(), before)

    def test_shop_forms_and_bad_input(self):
        args = ["--target", "sandbox", "--revision", "r1", "--profile", "shop",
                "--delivery", "site", "--route", "home", "--forms"]
        report = self.cli(QA, ["template", *args])
        for row in report["checks"]:
            row.update(status="PASS", evidence="test")
        forms = next(r for r in report["checks"] if r["id"] == "forms")
        forms.update(status="NOT APPLICABLE", reason="skip")
        self.cli(QA, ["evaluate", *args], report, 1)
        forms.update(status="PASS")
        report["checks"].append(dict(forms, id="optional:other", status="NOT APPLICABLE"))
        self.cli(QA, ["evaluate", *args], report)
        self.cli(QA, ["evaluate", *args], dict(report, version=True), 2)
        self.cli(QA, ["evaluate", *args], dict(report, unexpected=True), 2)
