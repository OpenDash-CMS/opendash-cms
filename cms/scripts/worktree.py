#!/usr/bin/env python3
"""Cross-platform helper for OpenDash shared-main Git worktrees.

Usage:
  python3 cms/scripts/worktree.py create <slug> --agent <Agent>
  python3 cms/scripts/worktree.py list
  python3 cms/scripts/worktree.py remove <target> [--agent <Agent>] [--delete-branch]
  python3 cms/scripts/worktree.py --self-test
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import unittest


KNOWN_AGENTS: dict[str, str] = {
    "atlas": "Atlas",
    "aster": "Aster",
    "nova": "Nova",
    "orion": "Orion",
}
ALLOWED_PREFIXES = ("feat", "fix", "chore", "docs", "refactor")
SLUG_RE = re.compile(r"^[a-z0-9][a-z0-9-]{1,59}$")


class WorktreeError(RuntimeError):
    """Actionable error raised by worktree operations."""


@dataclass(frozen=True)
class WorktreeEntry:
    path: Path
    head: str
    branch: str | None
    is_bare: bool = False
    is_detached: bool = False


def run_git(
    repo_dir: Path,
    args: list[str],
    *,
    check: bool = True,
) -> subprocess.CompletedProcess[str]:
    result = subprocess.run(
        ["git", "-C", str(repo_dir), *args],
        capture_output=True,
        text=True,
        check=False,
    )
    if check and result.returncode != 0:
        detail = result.stderr.strip() or result.stdout.strip() or f"exit {result.returncode}"
        raise WorktreeError(f"git {' '.join(args)} failed: {detail}")
    return result


def validate_slug(slug: str) -> str:
    if not SLUG_RE.fullmatch(slug):
        raise WorktreeError(
            f"Invalid slug '{slug}'. Expected lowercase kebab-case (2-60 chars: a-z, 0-9, '-')."
        )
    return slug


def normalize_agent(agent: str, *, allow_custom: bool = False) -> str:
    key = agent.strip().lower()
    if key in KNOWN_AGENTS:
        return KNOWN_AGENTS[key]
    if allow_custom and re.fullmatch(r"[A-Za-z][A-Za-z0-9_-]{1,31}", agent.strip()):
        return agent.strip()
    known = ", ".join(KNOWN_AGENTS.values())
    raise WorktreeError(
        f"Unknown agent '{agent}'. Expected one of: {known} (or pass --allow-custom-agent)."
    )


def resolve_main_repo_root(cwd: Path) -> Path:
    res = run_git(cwd, ["rev-parse", "--path-format=absolute", "--git-common-dir"], check=False)
    if res.returncode != 0:
        res = run_git(cwd, ["rev-parse", "--git-common-dir"])
        raw = Path(res.stdout.strip())
        common_dir = (cwd / raw).resolve() if not raw.is_absolute() else raw.resolve()
    else:
        common_dir = Path(res.stdout.strip()).resolve()
    if common_dir.name == ".git":
        return common_dir.parent
    raise WorktreeError(f"Unexpected --git-common-dir '{common_dir}' (bare repos are unsupported).")


def default_worktrees_root(main_root: Path) -> Path:
    override = os.environ.get("OPENDASH_WORKTREE_ROOT", "").strip()
    if override:
        return Path(override).expanduser().resolve()
    return main_root.parent / "worktrees"


def parse_worktree_list(main_root: Path) -> list[WorktreeEntry]:
    res = run_git(main_root, ["worktree", "list", "--porcelain"])
    entries: list[WorktreeEntry] = []
    current: dict[str, object] = {}

    def flush() -> None:
        if "path" not in current:
            return
        entries.append(
            WorktreeEntry(
                path=Path(str(current["path"])).resolve(),
                head=str(current.get("head", "")),
                branch=current.get("branch") if isinstance(current.get("branch"), str) else None,
                is_bare=bool(current.get("bare", False)),
                is_detached=bool(current.get("detached", False)),
            )
        )
        current.clear()

    for line in res.stdout.splitlines():
        if not line.strip():
            flush()
            continue
        if line.startswith("worktree "):
            flush()
            current["path"] = line[len("worktree ") :].strip()
        elif line.startswith("HEAD "):
            current["head"] = line[len("HEAD ") :].strip()
        elif line.startswith("branch "):
            ref = line[len("branch ") :].strip()
            current["branch"] = ref.removeprefix("refs/heads/")
        elif line == "bare":
            current["bare"] = True
        elif line == "detached":
            current["detached"] = True
    flush()
    return entries


def read_worktree_user_name(worktree_path: Path) -> str | None:
    res = run_git(worktree_path, ["config", "--worktree", "--get", "user.name"], check=False)
    if res.returncode == 0 and res.stdout.strip():
        return res.stdout.strip()
    return None


def cmd_create(args: argparse.Namespace) -> int:
    main_root = resolve_main_repo_root(Path.cwd())
    slug = validate_slug(args.slug)
    agent = normalize_agent(args.agent, allow_custom=args.allow_custom_agent)
    branch = f"{args.prefix}/{slug}"
    worktrees_root = Path(args.root).expanduser().resolve() if args.root else default_worktrees_root(main_root)
    target = (worktrees_root / f"{agent.lower()}-{slug}").resolve()

    if target.exists():
        raise WorktreeError(f"Target worktree directory already exists: {target}")

    branch_exists = run_git(
        main_root, ["show-ref", "--verify", "--quiet", f"refs/heads/{branch}"], check=False
    )
    if branch_exists.returncode == 0:
        raise WorktreeError(f"Local branch '{branch}' already exists. Choose a new slug or remove it first.")

    if not args.no_fetch:
        run_git(main_root, ["fetch", "origin"])

    run_git(main_root, ["config", "--local", "extensions.worktreeConfig", "true"])

    shared_local_name = run_git(main_root, ["config", "--local", "--get", "user.name"], check=False)
    if shared_local_name.returncode == 0 and shared_local_name.stdout.strip():
        print(
            f"[warn] Shared .git/config has local user.name='{shared_local_name.stdout.strip()}'. "
            "Consider running `git config --local --unset user.name` so each worktree uses its own config.worktree.",
            file=sys.stderr,
        )

    existing_linked = [e for e in parse_worktree_list(main_root) if e.path != main_root]
    if len(existing_linked) >= 3:
        print(
            f"[warn] {len(existing_linked)} linked worktrees already active. "
            "Keep <= 2-3 active worktrees per machine and remove merged ones.",
            file=sys.stderr,
        )

    worktrees_root.mkdir(parents=True, exist_ok=True)
    run_git(main_root, ["worktree", "add", "-b", branch, str(target), args.base])
    run_git(target, ["config", "--worktree", "user.name", agent])

    base_sha = run_git(target, ["rev-parse", "--short", "HEAD"]).stdout.strip()
    effective_name = run_git(target, ["config", "--get", "user.name"]).stdout.strip()
    print(f"Created worktree: {target}")
    print(f"  Branch:    {branch} (from {args.base} @ {base_sha})")
    print(f"  Agent:     {agent} (effective user.name: {effective_name})")
    print(f"  Main repo: {main_root} (keep on 'main' for Demo site; do not edit there)")
    return 0


def cmd_list(_args: argparse.Namespace) -> int:
    main_root = resolve_main_repo_root(Path.cwd())
    entries = parse_worktree_list(main_root)
    for entry in entries:
        role = "main  " if entry.path == main_root else "linked"
        ref = entry.branch or ("detached" if entry.is_detached else "unknown")
        short_sha = entry.head[:8] if entry.head else "--------"
        wt_user = read_worktree_user_name(entry.path) or "-"
        print(f"[{role}] {ref:36s} {short_sha}  agent={wt_user:8s}  {entry.path}")
    return 0


def resolve_remove_target(
    main_root: Path,
    raw_target: str,
    agent: str | None,
    root_override: str | None,
) -> Path:
    worktrees_root = (
        Path(root_override).expanduser().resolve()
        if root_override
        else default_worktrees_root(main_root)
    )
    direct = Path(raw_target).expanduser()
    if direct.exists():
        return direct.resolve()
    if agent:
        norm_agent = normalize_agent(agent, allow_custom=True).lower()
        candidate = (worktrees_root / f"{norm_agent}-{raw_target}").resolve()
        if candidate.exists():
            return candidate
    candidate = (worktrees_root / raw_target).resolve()
    if candidate.exists():
        return candidate
    raise WorktreeError(f"Could not find worktree matching '{raw_target}'.")


def cmd_remove(args: argparse.Namespace) -> int:
    main_root = resolve_main_repo_root(Path.cwd())
    target = resolve_remove_target(main_root, args.target, args.agent, args.root)
    if target == main_root:
        raise WorktreeError(f"Refusing to remove the main repository worktree: {main_root}")

    entries = {e.path: e for e in parse_worktree_list(main_root)}
    entry = entries.get(target)
    branch_to_delete = entry.branch if entry else None

    cargo_target = target / "cms" / "target"
    if cargo_target.exists():
        shutil.rmtree(cargo_target, ignore_errors=False)

    remove_args = ["worktree", "remove"]
    if args.force:
        remove_args.append("--force")
    remove_args.append(str(target))
    run_git(main_root, remove_args)
    run_git(main_root, ["worktree", "prune"])

    if args.delete_branch and branch_to_delete and branch_to_delete != "main":
        flag = "-D" if args.force else "-d"
        del_res = run_git(main_root, ["branch", flag, branch_to_delete], check=False)
        if del_res.returncode != 0:
            run_git(main_root, ["branch", "-D", branch_to_delete])
        print(f"Removed worktree {target} and deleted branch '{branch_to_delete}'.")
    else:
        print(f"Removed worktree {target}.")
    return 0


class WorktreeScriptTests(unittest.TestCase):
    def test_validate_slug_and_agent(self) -> None:
        self.assertEqual(validate_slug("my-feature-1"), "my-feature-1")
        with self.assertRaises(WorktreeError):
            validate_slug("Bad_Slug")
        self.assertEqual(normalize_agent("orion"), "Orion")
        with self.assertRaises(WorktreeError):
            normalize_agent("unknown-bot")

    def test_create_list_remove_lifecycle(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp).resolve()
            origin = base / "origin.git"
            main_repo = base / "opendash-cms"
            worktrees_root = base / "worktrees"

            subprocess.run(["git", "init", "--bare", str(origin)], check=True, capture_output=True)
            subprocess.run(["git", "clone", str(origin), str(main_repo)], check=True, capture_output=True)
            run_git(main_repo, ["config", "user.name", "Test User"])
            run_git(main_repo, ["config", "user.email", "test@example.com"])
            run_git(main_repo, ["checkout", "-B", "main"])
            (main_repo / "README.md").write_text("hello\n", encoding="utf-8")
            run_git(main_repo, ["add", "README.md"])
            run_git(main_repo, ["commit", "-m", "init"])
            run_git(main_repo, ["push", "-u", "origin", "main"])

            prev_cwd = Path.cwd()
            try:
                os.chdir(main_repo)
                create_args = argparse.Namespace(
                    slug="demo-task",
                    agent="orion",
                    prefix="feat",
                    base="origin/main",
                    root=str(worktrees_root),
                    no_fetch=False,
                    allow_custom_agent=False,
                )
                self.assertEqual(cmd_create(create_args), 0)

                wt_path = (worktrees_root / "orion-demo-task").resolve()
                self.assertTrue(wt_path.is_dir())
                self.assertEqual(read_worktree_user_name(wt_path), "Orion")
                main_branch = run_git(main_repo, ["branch", "--show-current"]).stdout.strip()
                self.assertEqual(main_branch, "main")

                # Refuse removing main_repo
                with self.assertRaises(WorktreeError):
                    cmd_remove(
                        argparse.Namespace(
                            target=str(main_repo),
                            agent=None,
                            root=str(worktrees_root),
                            delete_branch=False,
                            force=False,
                        )
                    )

                # Simulate cms/target cleanup and remove linked worktree + branch
                (wt_path / "cms" / "target").mkdir(parents=True)
                (wt_path / "cms" / "target" / "dummy.bin").write_text("x", encoding="utf-8")
                self.assertEqual(
                    cmd_remove(
                        argparse.Namespace(
                            target="demo-task",
                            agent="Orion",
                            root=str(worktrees_root),
                            delete_branch=True,
                            force=False,
                        )
                    ),
                    0,
                )
                self.assertFalse(wt_path.exists())
                branch_check = run_git(
                    main_repo, ["show-ref", "--verify", "--quiet", "refs/heads/feat/demo-task"], check=False
                )
                self.assertNotEqual(branch_check.returncode, 0)
            finally:
                os.chdir(prev_cwd)


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="OpenDash shared-main Git worktree helper.")
    parser.add_argument("--self-test", action="store_true", help="Run built-in unit tests.")
    sub = parser.add_subparsers(dest="command")

    p_create = sub.add_parser("create", help="Create a new sibling worktree from origin/main.")
    p_create.add_argument("slug", help="Kebab-case feature/task slug.")
    p_create.add_argument("--agent", required=True, help="Agent name (Atlas, Aster, Nova, Orion).")
    p_create.add_argument("--prefix", default="feat", choices=ALLOWED_PREFIXES, help="Branch prefix.")
    p_create.add_argument("--base", default="origin/main", help="Base ref (default: origin/main).")
    p_create.add_argument("--root", default=None, help="Override worktrees root directory.")
    p_create.add_argument("--no-fetch", action="store_true", help="Skip `git fetch origin`.")
    p_create.add_argument("--allow-custom-agent", action="store_true", help="Allow non-standard agent name.")

    sub.add_parser("list", help="List active worktrees and their configured agent names.")

    p_remove = sub.add_parser("remove", help="Remove a linked worktree and clean its cms/target.")
    p_remove.add_argument("target", help="Worktree path, directory name, or slug (with --agent).")
    p_remove.add_argument("--agent", default=None, help="Agent name when passing <slug> as target.")
    p_remove.add_argument("--root", default=None, help="Override worktrees root directory.")
    p_remove.add_argument("--delete-branch", action="store_true", help="Also delete the local branch.")
    p_remove.add_argument("--force", action="store_true", help="Force removal even with local changes.")
    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    if args.self_test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(WorktreeScriptTests)
        result = unittest.TextTestRunner(verbosity=2).run(suite)
        return 0 if result.wasSuccessful() else 1
    if not args.command:
        parser.print_help()
        return 2
    try:
        if args.command == "create":
            return cmd_create(args)
        if args.command == "list":
            return cmd_list(args)
        if args.command == "remove":
            return cmd_remove(args)
    except WorktreeError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1
    return 2


if __name__ == "__main__":
    sys.exit(main())
