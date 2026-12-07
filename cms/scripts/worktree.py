#!/usr/bin/env python3
"""Cross-platform helper for OpenDash shared-main Git worktrees.

Usage:
  python3 cms/scripts/worktree.py create <slug> --agent <Agent>
  python3 cms/scripts/worktree.py list
  python3 cms/scripts/worktree.py remove <target> [--agent <Agent>] [--delete-branch]
  python3 cms/scripts/worktree.py clean-cache (--agent <Agent> | --all)
  python3 cms/scripts/worktree.py --self-test
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass
import errno
import hashlib
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import time
import unittest
import unittest.mock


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
    parent = main_root.parent
    if parent.name == "repos" and parent.parent != parent:
        return parent.parent / "worktrees"
    return parent / "worktrees"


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


def is_reparse_or_symlink(path: Path) -> bool:
    """Detect POSIX symlinks and Windows symlinks/NTFS junctions without calling .exists()."""
    if path.is_symlink():
        return True
    isjunction = getattr(os.path, "isjunction", None)
    if isjunction is not None and isjunction(path):
        return True
    if os.name == "nt":
        try:
            st = os.lstat(path)
            return bool(getattr(st, "st_file_attributes", 0) & 0x400)
        except OSError:
            return False
    return False


def rmtree_resilient(path: Path, *, retries: int = 5) -> None:
    """Remove a directory tree tolerating read-only files and transient lock/ENOTEMPTY races."""
    def _handle_err(func, p: str, _exc: object) -> None:
        try:
            os.chmod(p, stat.S_IRWXU)
        except OSError:
            pass
        func(p)

    for attempt in range(retries):
        if not path.exists() and not is_reparse_or_symlink(path):
            return
        try:
            if sys.version_info >= (3, 12):
                shutil.rmtree(path, onexc=_handle_err)
            else:
                shutil.rmtree(path, onerror=_handle_err)
            return
        except OSError as exc:
            retriable = exc.errno in {errno.ENOTEMPTY, errno.EBUSY, errno.EACCES, errno.EPERM}
            if not retriable or attempt + 1 >= retries:
                raise
            time.sleep(0.15 * (attempt + 1))


def remove_link_or_tree(path: Path) -> None:
    """Safely remove a symlink/junction (without deleting its target) or a regular tree."""
    if is_reparse_or_symlink(path):
        if os.name == "nt":
            try:
                os.rmdir(path)
                return
            except OSError:
                pass
        path.unlink(missing_ok=True)
        return
    if path.is_dir():
        rmtree_resilient(path)
    else:
        path.unlink(missing_ok=True)


def link_directory(link_path: Path, dest_dir: Path) -> bool:
    """Create a directory symlink (POSIX) or NTFS junction (Windows); return False on fallback."""
    resolved_dest = dest_dir.resolve()
    link_path.parent.mkdir(parents=True, exist_ok=True)
    if os.name == "nt":
        res = subprocess.run(
            ["cmd", "/c", "mklink", "/J", str(link_path), str(resolved_dest)],
            capture_output=True,
            text=True,
            check=False,
        )
        if res.returncode == 0 and is_reparse_or_symlink(link_path):
            return True
        detail = res.stderr.strip() or res.stdout.strip() or f"exit {res.returncode}"
        print(
            f"[warn] Could not create NTFS junction {link_path} -> {resolved_dest} ({detail}); "
            "falling back to isolated directory.",
            file=sys.stderr,
        )
        return False
    link_path.symlink_to(resolved_dest, target_is_directory=True)
    return True


def _shared_cache_dir(worktrees_root: Path, agent: str) -> Path:
    return (worktrees_root / f".cargo-target-{agent.lower()}").resolve()


def _worktree_uses_cache(entry: WorktreeEntry, shared_cache: Path, agent: str) -> bool:
    wt_target = entry.path / "cms" / "target"
    if is_reparse_or_symlink(wt_target):
        try:
            if Path(os.path.realpath(wt_target)).resolve() == shared_cache:
                return True
        except OSError:
            pass
    wt_agent = read_worktree_user_name(entry.path)
    if wt_agent and wt_agent.lower() == agent.lower():
        if not wt_target.exists() or is_reparse_or_symlink(wt_target):
            return True
    return False


def _file_sha256(path: Path) -> str | None:
    if not path.is_file() or is_reparse_or_symlink(path):
        return None
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def _cleanup_worktree_leftovers(target: Path) -> None:
    """Clean safe gitignored runtime/build leftovers after verifying target links are gone."""
    assert not is_reparse_or_symlink(target / "cms" / "target")
    assert not is_reparse_or_symlink(target / "cms" / "admin" / "node_modules")
    for rel in (
        "cms/admin/dist",
        "cms/admin/.vite",
        "cms/admin/coverage",
        "plugins/.staging",
        "plugins/revisions",
    ):
        p = target / rel
        if p.exists() or is_reparse_or_symlink(p):
            remove_link_or_tree(p)
    for root_dir, dirnames, filenames in os.walk(target, topdown=True, followlinks=False):
        root_path = Path(root_dir)
        for d in list(dirnames):
            dp = root_path / d
            if is_reparse_or_symlink(dp):
                dirnames.remove(d)
                continue
            if d == "__pycache__":
                rmtree_resilient(dp)
                dirnames.remove(d)
        for fn in filenames:
            if fn == ".DS_Store":
                fp = root_path / fn
                if not is_reparse_or_symlink(fp):
                    fp.unlink(missing_ok=True)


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

    target_cache_note = "isolated (worktree cms/target)"
    if not getattr(args, "isolated_target", False):
        shared_cache = _shared_cache_dir(worktrees_root, agent)
        active_same_agent = [
            e
            for e in parse_worktree_list(main_root)
            if e.path != main_root and e.path != target and _worktree_uses_cache(e, shared_cache, agent)
        ]
        if active_same_agent and not getattr(args, "force_share_target", False):
            holders = ", ".join(e.path.name for e in active_same_agent)
            print(
                f"[warn] Active worktree(s) ({holders}) already use shared cache {shared_cache}; "
                "using isolated cms/target to avoid Cargo lock / binary collisions "
                "(pass --force-share-target to override).",
                file=sys.stderr,
            )
        else:
            shared_cache.mkdir(parents=True, exist_ok=True)
            if link_directory(target / "cms" / "target", shared_cache):
                target_cache_note = f"shared -> {shared_cache} (pass --site / OPENDASH_SITE_ROOT when running opendash)"

    node_modules_note = "local (install with npm ci if building Admin)"
    if not getattr(args, "no_shared_node_modules", False):
        main_nm = main_root / "cms" / "admin" / "node_modules"
        main_lock = _file_sha256(main_root / "cms" / "admin" / "package-lock.json")
        wt_lock = _file_sha256(target / "cms" / "admin" / "package-lock.json")
        if main_nm.is_dir() and main_lock is not None and main_lock == wt_lock:
            if link_directory(target / "cms" / "admin" / "node_modules", main_nm):
                node_modules_note = f"shared -> {main_nm}"

    base_sha = run_git(target, ["rev-parse", "--short", "HEAD"]).stdout.strip()
    effective_name = run_git(target, ["config", "--get", "user.name"]).stdout.strip()
    print(f"Created worktree: {target}")
    print(f"  Branch:       {branch} (from {args.base} @ {base_sha})")
    print(f"  Agent:        {agent} (effective user.name: {effective_name})")
    print(f"  Cargo target: {target_cache_note}")
    print(f"  node_modules: {node_modules_note}")
    print(f"  Main repo:    {main_root} (keep on 'main' for Demo site; do not edit there)")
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
    if cargo_target.exists() or is_reparse_or_symlink(cargo_target):
        remove_link_or_tree(cargo_target)

    admin_nm = target / "cms" / "admin" / "node_modules"
    if admin_nm.exists() or is_reparse_or_symlink(admin_nm):
        remove_link_or_tree(admin_nm)

    _cleanup_worktree_leftovers(target)

    remove_args = ["worktree", "remove"]
    if args.force:
        remove_args.append("--force")
    remove_args.append(str(target))
    res = run_git(main_root, remove_args, check=False)
    if res.returncode != 0:
        _cleanup_worktree_leftovers(target)
        time.sleep(0.2)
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


def cmd_clean_cache(args: argparse.Namespace) -> int:
    main_root = resolve_main_repo_root(Path.cwd())
    worktrees_root = (
        Path(args.root).expanduser().resolve() if args.root else default_worktrees_root(main_root)
    )
    if not worktrees_root.is_dir():
        print(f"No worktrees directory found at {worktrees_root}.")
        return 0

    if args.all:
        caches = sorted(p for p in worktrees_root.glob(".cargo-target-*") if p.is_dir() and not is_reparse_or_symlink(p))
    else:
        agent = normalize_agent(args.agent, allow_custom=True)
        cache_path = worktrees_root / f".cargo-target-{agent.lower()}"
        caches = [cache_path] if cache_path.is_dir() and not is_reparse_or_symlink(cache_path) else []

    if not caches:
        print("No matching shared .cargo-target-* cache directories to remove.")
        return 0

    linked_entries = [e for e in parse_worktree_list(main_root) if e.path != main_root]
    for cache_dir in caches:
        canon_cache = cache_dir.resolve()
        in_use = [
            e.path
            for e in linked_entries
            if is_reparse_or_symlink(e.path / "cms" / "target")
            and Path(os.path.realpath(e.path / "cms" / "target")).resolve() == canon_cache
        ]
        if in_use:
            joined = ", ".join(str(p) for p in in_use)
            raise WorktreeError(
                f"Refusing to remove shared cache {cache_dir}: still referenced by active worktree(s): {joined}"
            )
        rmtree_resilient(cache_dir)
        print(f"Removed shared Cargo cache: {cache_dir}")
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
                shared_cache = (worktrees_root / ".cargo-target-orion").resolve()
                self.assertTrue(shared_cache.is_dir())
                self.assertTrue(is_reparse_or_symlink(wt_path / "cms" / "target"))
                self.assertEqual(Path(os.path.realpath(wt_path / "cms" / "target")).resolve(), shared_cache)
                main_branch = run_git(main_repo, ["branch", "--show-current"]).stdout.strip()
                self.assertEqual(main_branch, "main")

                # A second concurrent worktree for the same agent auto-isolates cms/target
                second_args = argparse.Namespace(
                    slug="demo-task-2",
                    agent="orion",
                    prefix="feat",
                    base="origin/main",
                    root=str(worktrees_root),
                    no_fetch=True,
                    allow_custom_agent=False,
                    isolated_target=False,
                    force_share_target=False,
                    no_shared_node_modules=False,
                )
                self.assertEqual(cmd_create(second_args), 0)
                wt2_path = (worktrees_root / "orion-demo-task-2").resolve()
                self.assertFalse(is_reparse_or_symlink(wt2_path / "cms" / "target"))

                # clean-cache refuses to delete a shared cache in use by demo-task
                with self.assertRaises(WorktreeError):
                    cmd_clean_cache(argparse.Namespace(agent="orion", all=False, root=str(worktrees_root)))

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

                # Simulate files inside shared_cache + leftover .DS_Store/dist; remove unlinks without destroying cache
                (shared_cache / "dummy.bin").write_text("cached", encoding="utf-8")
                (wt_path / ".DS_Store").write_text("finder", encoding="utf-8")
                (wt_path / "cms" / "admin" / "dist").mkdir(parents=True, exist_ok=True)
                (wt_path / "cms" / "admin" / "dist" / "index.html").write_text("ok", encoding="utf-8")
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
                self.assertTrue((shared_cache / "dummy.bin").is_file())
                branch_check = run_git(
                    main_repo, ["show-ref", "--verify", "--quiet", "refs/heads/feat/demo-task"], check=False
                )
                self.assertNotEqual(branch_check.returncode, 0)

                # clean-cache succeeds once no active worktree links to shared_cache
                self.assertEqual(
                    cmd_clean_cache(argparse.Namespace(agent="orion", all=False, root=str(worktrees_root))),
                    0,
                )
                self.assertFalse(shared_cache.exists())
                self.assertEqual(
                    cmd_remove(
                        argparse.Namespace(
                            target="demo-task-2",
                            agent="Orion",
                            root=str(worktrees_root),
                            delete_branch=True,
                            force=False,
                        )
                    ),
                    0,
                )
            finally:
                os.chdir(prev_cwd)

    def test_node_modules_symlink_requires_matching_package_lock(self) -> None:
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
            (main_repo / "cms" / "admin" / "node_modules").mkdir(parents=True)
            (main_repo / "cms" / "admin" / "node_modules" / "marker.txt").write_text("keep", encoding="utf-8")
            (main_repo / "cms" / "admin" / "package-lock.json").write_text('{"lockfileVersion":3}\n', encoding="utf-8")
            run_git(main_repo, ["add", "cms/admin/package-lock.json"])
            run_git(main_repo, ["commit", "-m", "init lock"])
            run_git(main_repo, ["push", "-u", "origin", "main"])

            prev_cwd = Path.cwd()
            try:
                os.chdir(main_repo)
                self.assertEqual(
                    cmd_create(
                        argparse.Namespace(
                            slug="nm-match",
                            agent="nova",
                            prefix="feat",
                            base="origin/main",
                            root=str(worktrees_root),
                            no_fetch=True,
                            allow_custom_agent=False,
                            isolated_target=True,
                            force_share_target=False,
                            no_shared_node_modules=False,
                        )
                    ),
                    0,
                )
                wt_match = (worktrees_root / "nova-nm-match").resolve()
                self.assertTrue(is_reparse_or_symlink(wt_match / "cms" / "admin" / "node_modules"))
                self.assertEqual(
                    cmd_remove(
                        argparse.Namespace(
                            target="nm-match",
                            agent="Nova",
                            root=str(worktrees_root),
                            delete_branch=True,
                            force=False,
                        )
                    ),
                    0,
                )
                # Removing worktree MUST preserve main repo's real node_modules contents.
                self.assertTrue((main_repo / "cms" / "admin" / "node_modules" / "marker.txt").is_file())

                # Mutating main's package-lock.json breaks SHA equality so worktree does NOT symlink node_modules.
                (main_repo / "cms" / "admin" / "package-lock.json").write_text('{"lockfileVersion":99}\n', encoding="utf-8")
                self.assertEqual(
                    cmd_create(
                        argparse.Namespace(
                            slug="nm-mismatch",
                            agent="nova",
                            prefix="feat",
                            base="origin/main",
                            root=str(worktrees_root),
                            no_fetch=True,
                            allow_custom_agent=False,
                            isolated_target=True,
                            force_share_target=False,
                            no_shared_node_modules=False,
                        )
                    ),
                    0,
                )
                wt_mismatch = (worktrees_root / "nova-nm-mismatch").resolve()
                self.assertFalse(is_reparse_or_symlink(wt_mismatch / "cms" / "admin" / "node_modules"))
                self.assertFalse((wt_mismatch / "cms" / "admin" / "node_modules").exists())
                self.assertEqual(
                    cmd_remove(
                        argparse.Namespace(
                            target="nm-mismatch",
                            agent="Nova",
                            root=str(worktrees_root),
                            delete_branch=True,
                            force=False,
                        )
                    ),
                    0,
                )
            finally:
                os.chdir(prev_cwd)

    def test_default_worktrees_root_supports_flat_and_repos_layout(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp).resolve()
            with unittest.mock.patch.dict(os.environ, {"OPENDASH_WORKTREE_ROOT": ""}, clear=False):
                self.assertEqual(default_worktrees_root(base / "opendash-cms"), base / "worktrees")
                self.assertEqual(
                    default_worktrees_root(base / "repos" / "opendash-cms"),
                    base / "worktrees",
                )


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
    target_cache_group = p_create.add_mutually_exclusive_group()
    target_cache_group.add_argument(
        "--isolated-target",
        action="store_true",
        help="Do not link cms/target to shared .cargo-target-<agent>.",
    )
    target_cache_group.add_argument(
        "--force-share-target",
        action="store_true",
        help="Link shared .cargo-target-<agent> even if another active worktree of the agent exists.",
    )
    p_create.add_argument(
        "--no-shared-node-modules",
        action="store_true",
        help="Do not symlink/junction cms/admin/node_modules from main.",
    )

    sub.add_parser("list", help="List active worktrees and their configured agent names.")

    p_remove = sub.add_parser("remove", help="Remove a linked worktree and clean its cms/target.")
    p_remove.add_argument("target", help="Worktree path, directory name, or slug (with --agent).")
    p_remove.add_argument("--agent", default=None, help="Agent name when passing <slug> as target.")
    p_remove.add_argument("--root", default=None, help="Override worktrees root directory.")
    p_remove.add_argument("--delete-branch", action="store_true", help="Also delete the local branch.")
    p_remove.add_argument("--force", action="store_true", help="Force removal even with local changes.")

    p_clean = sub.add_parser("clean-cache", help="Remove unused shared .cargo-target-<agent> cache directory.")
    clean_scope = p_clean.add_mutually_exclusive_group(required=True)
    clean_scope.add_argument("--agent", help="Clean shared cache for a specific agent.")
    clean_scope.add_argument("--all", action="store_true", help="Clean all unused shared .cargo-target-* caches.")
    p_clean.add_argument("--root", default=None, help="Override worktrees root directory.")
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
        if args.command == "clean-cache":
            return cmd_clean_cache(args)
    except WorktreeError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1
    return 2


if __name__ == "__main__":
    sys.exit(main())
