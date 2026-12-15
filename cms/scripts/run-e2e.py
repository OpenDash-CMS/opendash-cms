#!/usr/bin/env python3
"""Unified discovery, import validation, and execution runner for OpenDash E2E suites.

Python 3.11+ standard library only. Examples:
    python3 cms/scripts/run-e2e.py --list
    python3 cms/scripts/run-e2e.py --check-imports
    python3 cms/scripts/run-e2e.py --domain admin --dry-run
    python3 cms/scripts/run-e2e.py --suite direct_storage --binary cms/target/debug/opendash
    python3 cms/scripts/run-e2e.py --self-test
"""

from __future__ import annotations

import argparse
import ast
from dataclasses import dataclass
import os
from pathlib import Path
import py_compile
import re
import subprocess
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]
SCRIPTS_DIR = Path(__file__).resolve().parent
E2E_DIR = SCRIPTS_DIR / "e2e"
if str(E2E_DIR) not in sys.path:
    sys.path.insert(0, str(E2E_DIR))

from _env import DOMAINS, e2e_pythonpath_entries  # noqa: E402


TOP_LEVEL_SUITES = frozenset({"commerce/commerce_upgrade_check.py"})
BAD_PARENT_TARGETS = frozenset({"target", "migrations", "admin", "examples", "crates", "docs", "database"})
BINARY_FLAG_RE = re.compile(r"""--binary|['"]--['"]\s*\+\s*name.*['"]binary['"]""")


@dataclass(frozen=True)
class Suite:
    domain: str
    name: str
    rel_path: str
    accepts_binary: bool
    path: Path


def _has_main_guard(src: str) -> bool:
    tree = ast.parse(src)
    for node in tree.body:
        if isinstance(node, ast.If):
            cond = ast.unparse(node.test)
            if "__name__" in cond and "__main__" in cond:
                return True
    return False


def _suite_name(path: Path) -> str:
    stem = path.stem
    return stem[:-4] if stem.endswith("_e2e") else stem


def discover_suites(e2e_dir: Path = E2E_DIR) -> list[Suite]:
    """Return sorted runnable E2E suites organized under cms/scripts/e2e/<domain>/."""
    suites: list[Suite] = []
    for domain in DOMAINS:
        ddir = e2e_dir / domain
        if not ddir.is_dir():
            continue
        for py in sorted(ddir.glob("*.py")):
            if py.name.startswith("_"):
                continue
            rel = f"{domain}/{py.name}"
            src = py.read_text(encoding="utf-8")
            if rel in TOP_LEVEL_SUITES or _has_main_guard(src):
                suites.append(
                    Suite(
                        domain=domain,
                        name=_suite_name(py),
                        rel_path=rel,
                        accepts_binary=bool(BINARY_FLAG_RE.search(src)),
                        path=py,
                    )
                )
    return suites


def default_binary(repo_root: Path = ROOT) -> Path:
    suffix = ".exe" if sys.platform == "win32" else ""
    return repo_root / "cms" / "target" / "debug" / f"opendash{suffix}"


def resolve_python(explicit: str | None = None, repo_root: Path = ROOT) -> str:
    """Prefer workspace .venv-e2e Python when available; otherwise fall back cleanly."""
    if explicit:
        return explicit
    rel_bin = Path("Scripts/python.exe") if os.name == "nt" else Path("bin/python")
    for base in (repo_root.parent, repo_root.parent.parent):
        cand = base / ".venv-e2e" / rel_bin
        if cand.is_file():
            return str(cand)
    return sys.executable


def _parse_domains(raw: str | None) -> set[str] | None:
    if not raw or raw.strip().lower() == "all":
        return None
    chosen = {part.strip().lower() for part in raw.split(",") if part.strip()}
    unknown = sorted(chosen - set(DOMAINS))
    if unknown:
        raise ValueError(f"Unknown E2E domain(s): {', '.join(unknown)}. Valid: {', '.join(DOMAINS)}")
    return chosen


def select_suites(
    suites: list[Suite],
    *,
    domains: set[str] | None = None,
    queries: list[str] | None = None,
) -> list[Suite]:
    """Filter suites by domain and --suite exact name or unambiguous substring."""
    pool = [s for s in suites if domains is None or s.domain in domains]
    if not queries:
        return pool
    selected: list[Suite] = []
    seen: set[str] = set()
    for q in queries:
        qn = q.strip().lower()
        exact = [s for s in pool if qn in {s.name.lower(), s.path.stem.lower(), s.rel_path.lower()}]
        matches = exact if exact else [s for s in pool if qn in s.name.lower() or qn in s.rel_path.lower()]
        if not matches:
            raise ValueError(f"No E2E suite matched '{q}'. Run `--list` to inspect available suites.")
        for s in matches:
            if s.rel_path not in seen:
                seen.add(s.rel_path)
                selected.append(s)
    return selected


def build_command(
    suite: Suite,
    *,
    python_exe: str,
    binary: Path | None,
    extra_args: list[str],
) -> list[str]:
    cmd = [python_exe, str(suite.path)]
    if binary is not None and suite.accepts_binary and "--binary" not in extra_args:
        cmd.extend(["--binary", str(binary)])
    cmd.extend(extra_args)
    return cmd


def build_env(e2e_dir: Path = E2E_DIR) -> dict[str, str]:
    env = os.environ.copy()
    scripts_dir = e2e_dir.parent
    entries = [str(scripts_dir), str(e2e_dir), *(str(e2e_dir / d) for d in DOMAINS if (e2e_dir / d).is_dir())]
    existing = env.get("PYTHONPATH", "")
    env["PYTHONPATH"] = os.pathsep.join(entries + ([existing] if existing else []))
    return env


def check_imports(
    *,
    e2e_dir: Path = E2E_DIR,
    scripts_dir: Path = SCRIPTS_DIR,
    python_exe: str | None = None,
) -> list[str]:
    """Compile all E2E modules, audit __file__ depth + stray root files, and smoke-test imports."""
    errors: list[str] = []
    stray = sorted(p.name for p in scripts_dir.glob("*_e2e.py"))
    if stray:
        errors.append(f"Stray E2E files in {scripts_dir}: {', '.join(stray)}")

    py_files = sorted(e2e_dir.rglob("*.py"))
    if not py_files:
        return [f"No Python files found under {e2e_dir}"]

    local_mods = {p.stem for p in scripts_dir.glob("*.py")} | {p.stem for p in py_files}
    importable_mods: list[str] = []

    for py in py_files:
        try:
            py_compile.compile(str(py), doraise=True)
        except py_compile.PyCompileError as exc:
            errors.append(f"Syntax error in {py}: {exc}")
            continue
        src = py.read_text(encoding="utf-8")
        try:
            tree = ast.parse(src, filename=str(py))
        except SyntaxError as exc:
            errors.append(f"AST error in {py}: {exc}")
            continue
        if py.name != "_env.py":
            for match in re.finditer(r"parents\[(1|2)\]\s*/\s*['\"]([a-zA-Z0-9_-]+)", src):
                target = match.group(2).lower()
                if target in BAD_PARENT_TARGETS or any(target.startswith(p) for p in BAD_PARENT_TARGETS):
                    errors.append(f"Stale __file__ parents[{match.group(1)}] / '{match.group(2)}' in {py}")
            needs_env = any(
                isinstance(n, ast.ImportFrom) and (n.module or "").split(".")[0] in local_mods
                or isinstance(n, ast.Import) and any(a.name.split(".")[0] in local_mods for a in n.names)
                for n in ast.walk(tree)
            )
            if needs_env and "setup_paths()" not in src:
                errors.append(f"Missing _env.setup_paths() bootstrap in {py}")
            rel = py.relative_to(e2e_dir).as_posix()
            if rel not in TOP_LEVEL_SUITES:
                importable_mods.append(py.stem)

    if errors:
        return errors

    exe = python_exe or sys.executable
    env = build_env(e2e_dir)
    probe = (
        "import importlib, importlib.util; "
        "import _env; _env.setup_paths(); "
        "import e2e_helpers; "
        "opts = {'playwright', 'jsonschema', 'PIL'}; "
        "avail = {p: importlib.util.find_spec(p) is not None for p in opts}; "
        f"mods = {importable_mods!r}; "
        "loaded = 0\n"
        "for m in mods:\n"
        "  try:\n"
        "    importlib.import_module(m); loaded += 1\n"
        "  except ModuleNotFoundError as exc:\n"
        "    if exc.name in opts and not avail.get(exc.name, False): continue\n"
        "    raise\n"
        "print(f'ok:{loaded}:{len(mods)}:avail={avail}')\n"
    )
    res = subprocess.run([exe, "-c", probe], env=env, cwd=str(ROOT), capture_output=True, text=True, check=False)
    if res.returncode != 0:
        errors.append(f"Import probe failed ({exe}): {(res.stderr or res.stdout).strip()}")
    return errors


class RunE2ETests(unittest.TestCase):
    def test_discovery_domains_and_zero_stray_root_e2e_files(self) -> None:
        suites = discover_suites(E2E_DIR)
        self.assertGreaterEqual(len(suites), 65)
        self.assertEqual(sorted(p.name for p in SCRIPTS_DIR.glob("*_e2e.py")), [])
        domains_found = {s.domain for s in suites}
        self.assertEqual(domains_found, set(DOMAINS))
        by_name = {s.name: s for s in suites}
        self.assertEqual(by_name["direct_storage"].domain, "admin")
        self.assertEqual(by_name["commerce_upgrade_check"].domain, "commerce")
        self.assertFalse(by_name["commerce_upgrade_check"].accepts_binary)
        self.assertTrue(by_name["commerce_core"].accepts_binary)

    def test_filtering_and_command_assembly(self) -> None:
        suites = discover_suites(E2E_DIR)
        commerce_only = select_suites(suites, domains={"commerce"})
        self.assertTrue(commerce_only and all(s.domain == "commerce" for s in commerce_only))
        one = select_suites(suites, queries=["direct_storage"])
        self.assertEqual(len(one), 1)
        cmd = build_command(one[0], python_exe="py", binary=Path("/tmp/opendash"), extra_args=["--verbose"])
        self.assertEqual(cmd, ["py", str(one[0].path), "--binary", "/tmp/opendash", "--verbose"])
        entries = e2e_pythonpath_entries()
        self.assertEqual(len(entries), 2 + len(DOMAINS))

    def test_check_imports_clean(self) -> None:
        errs = check_imports(e2e_dir=E2E_DIR, scripts_dir=SCRIPTS_DIR, python_exe=sys.executable)
        self.assertEqual(errs, [])

    def test_dry_run_mode(self) -> None:
        self.assertEqual(main(["--domain", "plugins", "--dry-run"]), 0)
        with tempfile.TemporaryDirectory() as tmp:
            fake_root = Path(tmp)
            self.assertEqual(resolve_python(None, fake_root), sys.executable)


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--list", action="store_true", help="List discovered E2E suites by domain.")
    parser.add_argument("--domain", help=f"Comma-separated domain filter ({', '.join(DOMAINS)}, or 'all').")
    parser.add_argument("--suite", action="append", default=[], help="Suite name or substring (repeatable).")
    parser.add_argument("--binary", type=Path, help="Path to opendash binary passed via --binary when supported.")
    parser.add_argument("--python", help="Python interpreter used to run suites (defaults to .venv-e2e if present).")
    parser.add_argument("--dry-run", action="store_true", help="Print planned commands without executing.")
    parser.add_argument("--check-imports", action="store_true", help="Validate syntax, path depth, and imports.")
    parser.add_argument("--self-test", action="store_true", help="Run built-in unit tests.")
    args, extra = parser.parse_known_args(argv)
    if extra and extra[0] == "--":
        extra = extra[1:]
    args.extra_args = extra
    return args


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    if args.self_test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(RunE2ETests)
        result = unittest.TextTestRunner(verbosity=2).run(suite)
        return 0 if result.wasSuccessful() else 1

    py_exe = resolve_python(args.python, ROOT)
    if args.check_imports:
        errs = check_imports(e2e_dir=E2E_DIR, scripts_dir=SCRIPTS_DIR, python_exe=py_exe)
        if errs:
            for err in errs:
                print(f"[FAIL] {err}", file=sys.stderr)
            return 1
        print(f"PASS E2E static & import validation across {E2E_DIR} (python={py_exe})")
        return 0

    try:
        domains = _parse_domains(args.domain)
        selected = select_suites(discover_suites(E2E_DIR), domains=domains, queries=args.suite)
    except ValueError as exc:
        print(f"[ERROR] {exc}", file=sys.stderr)
        return 2

    if args.list:
        by_dom: dict[str, list[Suite]] = {}
        for s in selected:
            by_dom.setdefault(s.domain, []).append(s)
        for dom in DOMAINS:
            items = by_dom.get(dom, [])
            if not items:
                continue
            print(f"[{dom}] ({len(items)})")
            for item in items:
                bin_tag = "" if item.accepts_binary else " (no --binary)"
                print(f"  - {item.name:<42} {item.rel_path}{bin_tag}")
        print(f"Total runnable E2E suites: {len(selected)}")
        return 0

    if not args.domain and not args.suite:
        print("Specify --domain <domain|all> or --suite <name> (or --list / --check-imports / --self-test).", file=sys.stderr)
        return 2

    binary = args.binary.resolve() if args.binary else default_binary(ROOT)
    env = build_env(E2E_DIR)
    for suite in selected:
        cmd = build_command(
            suite,
            python_exe=py_exe,
            binary=binary if (args.binary or default_binary(ROOT).exists()) else None,
            extra_args=args.extra_args,
        )
        print(f"[{'DRY' if args.dry_run else 'RUN'}] {suite.rel_path}: {' '.join(cmd)}")
        if args.dry_run:
            continue
        res = subprocess.run(cmd, cwd=str(ROOT), env=env, check=False)
        if res.returncode != 0:
            print(f"[FAIL] {suite.rel_path} exited with {res.returncode}", file=sys.stderr)
            return res.returncode

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
