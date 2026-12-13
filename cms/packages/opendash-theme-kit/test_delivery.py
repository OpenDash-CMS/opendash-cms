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
