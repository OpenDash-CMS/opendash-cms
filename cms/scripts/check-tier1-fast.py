#!/usr/bin/env python3
"""Run static OpenDash Tier-1 governance and self-test checks in parallel."""

from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
from dataclasses import dataclass
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest


ROOT = Path(__file__).resolve().parents[2]


@dataclass(frozen=True)
class CheckResult:
    name: str
    command: tuple[str, ...]
    returncode: int
    elapsed_sec: float
    stdout: str
    stderr: str


def build_check_specs(root: Path, *, skip_i18n: bool = False) -> list[tuple[str, tuple[str, ...]]]:
    specs: list[tuple[str, tuple[str, ...]]] = [
        ("standards", (sys.executable, str(root / "cms/scripts/check-standards.py"))),
        (
            "standards-self-test",
            (sys.executable, str(root / "cms/scripts/check-standards.py"), "--self-test"),
        ),
        ("theme-catalog", ("cargo", "run", "--locked", "--manifest-path", str(root / "cms/Cargo.toml"),
                           "-p", "opendash-core", "--example", "theme_catalog", "--", "--check")),
        ("icons", (sys.executable, str(root / "cms/scripts/generate-icons.py"), "--check")),
        ("skills-repo", (sys.executable, str(root / "cms/scripts/test_skills_repo.py"))),
        ("plans", (sys.executable, str(root / "cms/scripts/check-plans.py"))),
        (
            "plans-self-test",
            (sys.executable, str(root / "cms/scripts/check-plans.py"), "--self-test"),
        ),
        (
            "public-docs",
            (sys.executable, str(root / "cms/scripts/check_public_docs.py"), "--self-test"),
        ),
        ("studio-blocks", (sys.executable, str(root / "cms/scripts/check-studio-blocks.py"))),
        ("agent-artifacts", (sys.executable, str(root / ".agents/scripts/check-agent-artifacts.py"))),
        (
            "bump-version-self-test",
            (sys.executable, str(root / "cms/scripts/bump-version.py"), "--self-test"),
        ),
        ("run-tests-self-test", (sys.executable, str(root / "cms/scripts/run-tests.py"), "--self-test")),
        ("run-e2e-self-test", (sys.executable, str(root / "cms/scripts/run-e2e.py"), "--self-test")),
        ("worktree-self-test", (sys.executable, str(root / "cms/scripts/worktree.py"), "--self-test")),
        (
            "cargo-fmt",
            ("cargo", "fmt", "--manifest-path", str(root / "cms/Cargo.toml"), "--all", "--check"),
        ),
    ]
    if not skip_i18n:
        specs.append(("i18n-strict", ("node", str(root / "cms/scripts/check-i18n.mjs"), "--strict")))
        specs.append(("sdk-package-parity", ("node", str(root / "cms/packages/opendash-sdk/test.mjs"))))
        admin_test_files = tuple(str(p) for p in sorted((root / "cms/admin/scripts").glob("test-*.mjs")))
        specs.append(
            ("admin-unit-tests", ("node", "--test", *admin_test_files) if admin_test_files else ("node", "--version"))
        )
    specs.append(("git-diff-check", ("git", "diff", "--check")))
    return specs


def verify_i18n_prereq(root: Path) -> str | None:
    ts_pkg = root / "cms" / "admin" / "node_modules" / "typescript"
    if ts_pkg.exists():
        return None
    return (
        "Missing cms/admin/node_modules/typescript (required by cms/scripts/check-i18n.mjs --strict). "
        "Run `npm --prefix cms/admin ci` (or `worktree.py create` with matching package-lock.json), "
        "or pass `--skip-i18n` for Rust/script-only checks."
    )


def execute_checks(
    root: Path,
    *,
    workers: int = 4,
    skip_i18n: bool = False,
    dry_run: bool = False,
    runner=subprocess.run,
) -> tuple[int, list[CheckResult]]:
    specs = build_check_specs(root, skip_i18n=skip_i18n)
    if dry_run:
        results = [
            CheckResult(name=name, command=cmd, returncode=0, elapsed_sec=0.0, stdout="", stderr="")
            for name, cmd in specs
        ]
        return 0, results

    if not skip_i18n:
        missing_err = verify_i18n_prereq(root)
        if missing_err is not None:
            return 1, [
                CheckResult(
                    name="i18n-strict",
                    command=("node", str(root / "cms/scripts/check-i18n.mjs"), "--strict"),
                    returncode=1,
                    elapsed_sec=0.0,
                    stdout="",
                    stderr=missing_err,
                )
            ]

    def _run_one(item: tuple[str, tuple[str, ...]]) -> CheckResult:
        name, cmd = item
        started = time.monotonic()
        proc = runner(list(cmd), cwd=str(root), capture_output=True, text=True, check=False)
        return CheckResult(
            name=name,
            command=cmd,
            returncode=proc.returncode,
            elapsed_sec=round(time.monotonic() - started, 3),
            stdout=proc.stdout or "",
            stderr=proc.stderr or "",
        )

    by_name: dict[str, CheckResult] = {}
    with ThreadPoolExecutor(max_workers=max(1, workers)) as pool:
        futures = {pool.submit(_run_one, spec): spec[0] for spec in specs}
        for fut in as_completed(futures):
            res = fut.result()
            by_name[res.name] = res

    ordered = [by_name[name] for name, _ in specs]
    exit_code = 0 if all(item.returncode == 0 for item in ordered) else 1
    return exit_code, ordered


class Tier1FastTests(unittest.TestCase):
    def test_build_check_specs_uses_sys_executable_and_skip_i18n(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            full_specs = dict(build_check_specs(root, skip_i18n=False))
            self.assertIn("i18n-strict", full_specs)
            self.assertIn("admin-unit-tests", full_specs)
            self.assertIn("worktree-self-test", full_specs)
            self.assertEqual(full_specs["standards"][0], sys.executable)

            no_i18n = dict(build_check_specs(root, skip_i18n=True))
            self.assertNotIn("i18n-strict", no_i18n)
            self.assertNotIn("admin-unit-tests", no_i18n)

    def test_missing_typescript_prereq_fails_closed(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            code, results = execute_checks(Path(tmp), skip_i18n=False)
            self.assertEqual(code, 1)
            self.assertEqual(results[0].name, "i18n-strict")
            self.assertIn("cms/admin/node_modules/typescript", results[0].stderr)

    def test_parallel_execution_aggregates_pass_and_failure(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "cms" / "admin" / "node_modules" / "typescript").mkdir(parents=True)

            def ok_runner(cmd, cwd=None, capture_output=True, text=True, check=False):
                return subprocess.CompletedProcess(cmd, 0, stdout=f"ok:{Path(cmd[-1]).name}\n", stderr="")

            code, results = execute_checks(root, workers=4, runner=ok_runner)
            self.assertEqual(code, 0)
            self.assertEqual(len(results), 19)

            def fail_runner(cmd, cwd=None, capture_output=True, text=True, check=False):
                rc = 1 if "--self-test" in cmd and "worktree.py" in cmd[1] else 0
                return subprocess.CompletedProcess(cmd, rc, stdout="", stderr="boom" if rc else "")

            fail_code, fail_results = execute_checks(root, workers=4, runner=fail_runner)
            self.assertEqual(fail_code, 1)
            failed = [r for r in fail_results if r.returncode != 0]
            self.assertEqual([r.name for r in failed], ["worktree-self-test"])


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT, help="Repository root.")
    parser.add_argument("--workers", type=int, default=4, help="Parallel worker count (default: 4).")
    parser.add_argument("--skip-i18n", action="store_true", help="Skip check-i18n.mjs --strict.")
    parser.add_argument("--json", action="store_true", help="Emit structured JSON summary.")
    parser.add_argument("--dry-run", action="store_true", help="Print planned commands without executing.")
    parser.add_argument("--self-test", action="store_true", help="Run built-in unit tests.")
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    if args.self_test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(Tier1FastTests)
        result = unittest.TextTestRunner(verbosity=2).run(suite)
        return 0 if result.wasSuccessful() else 1

    root = args.root.resolve()
    started = time.monotonic()
    exit_code, results = execute_checks(
        root,
        workers=args.workers,
        skip_i18n=args.skip_i18n,
        dry_run=args.dry_run,
    )
    total_elapsed = round(time.monotonic() - started, 3)

    if args.json:
        payload = {
            "status": "pass" if exit_code == 0 else "fail",
            "elapsed_sec": total_elapsed,
            "checks": [
                {
                    "name": item.name,
                    "command": list(item.command),
                    "returncode": item.returncode,
                    "elapsed_sec": item.elapsed_sec,
                    "stdout": item.stdout.strip(),
                    "stderr": item.stderr.strip(),
                }
                for item in results
            ],
        }
        print(json.dumps(payload, indent=2))
        return exit_code

    for item in results:
        tag = "DRY " if args.dry_run else ("PASS" if item.returncode == 0 else "FAIL")
        print(f"[{tag}] {item.name:<22} ({item.elapsed_sec:.2f}s) {' '.join(item.command)}")
        if item.returncode != 0:
            if item.stdout.strip():
                print(item.stdout.strip())
            if item.stderr.strip():
                print(item.stderr.strip(), file=sys.stderr)
    summary = "PASSED" if exit_code == 0 else "FAILED"
    print(f"\nTier-1 static checks {summary} ({len(results)} checks in {total_elapsed:.2f}s).")
    return exit_code


if __name__ == "__main__":
    raise SystemExit(main())
