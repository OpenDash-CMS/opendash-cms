#!/usr/bin/env python3
"""Bundle `.agents/skills/opendash-*` into a standalone Antigravity Plugin (`opendash-theme-kit`).

Avoids duplicating skill markdown and scripts in Git while producing a verified,
self-contained plugin directory or `.zip` archive with zero broken Markdown links.

Usage:
  python3 pack-plugin.py --out <dest_dir_or_zip>
  python3 pack-plugin.py --verify
  python3 pack-plugin.py --self-test
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
import shutil
import sys
import tempfile
import unittest
from urllib.parse import unquote, urlsplit
import zipfile

SKILL_NAMES = (
    "opendash-theme",
    "opendash-theme-design",
    "opendash-stitch-to-theme",
    "opendash-theme-authoring",
    "opendash-plugin-authoring",
    "opendash-theme-qa",
    "opendash-theme-release",
)
MARKDOWN_LINK_RE = re.compile(r"\]\(([^)]+)\)")
FENCE_RE = re.compile(r"^\s*(?:`{3,}|~{3,})")
FRONTMATTER_RE = re.compile(r"\A---\r?\n(.*?)\r?\n---\r?\n", re.DOTALL)


def _active_md_lines(md_file: Path) -> list[tuple[int, str]]:
    out: list[tuple[int, str]] = []
    in_fence = False
    for idx, line in enumerate(md_file.read_text(encoding="utf-8").splitlines(), 1):
        if FENCE_RE.match(line):
            in_fence = not in_fence
            continue
        if not in_fence:
            out.append((idx, line))
    return out


def verify_exported_plugin_dir(plugin_dir: Path) -> list[str]:
    errors: list[str] = []
    pjson = plugin_dir / "plugin.json"
    if not pjson.is_file():
        return ["Missing plugin.json"]
    try:
        manifest = json.loads(pjson.read_text(encoding="utf-8"))
    except Exception as exc:
        return [f"Invalid plugin.json: {exc}"]
    if manifest.get("name") != "opendash-theme-kit":
        errors.append(f"Unexpected plugin name: {manifest.get('name')!r}")

    if not (plugin_dir / "rules" / "AGENTS.md").is_file():
        errors.append("Missing rules/AGENTS.md")

    catalog = plugin_dir / "skills/opendash-theme-authoring/references/core-catalog.json"
    if not catalog.is_file():
        errors.append("Missing offline Core catalog")
    else:
        try:
            data = json.loads(catalog.read_text(encoding="utf-8"))
            for key in ("blocks", "field_types", "field_sets"):
                if not isinstance(data, dict) or not isinstance(data.get(key), dict) or not data[key]:
                    errors.append(f"Missing catalog records: {key}")
        except ValueError as exc:
            errors.append(f"Invalid offline catalog: {exc}")

    for required in ("opendash-theme-authoring/examples/remote_theme_client.py",
                     "opendash-theme-qa/scripts/visual_qa_runner.py",
                     "opendash-theme/scripts/checkpoint.py",
                     "opendash-theme/references/continuity.md",
                     "opendash-theme-qa/scripts/verification.py",
                     "opendash-theme-qa/references/verification-matrix.md",
                     "opendash-theme-release/references/handoff.md"):
        if not (plugin_dir / "skills" / required).is_file():
            errors.append(f"Missing {required}")

    source_catalog = Path(__file__).resolve().parents[2] / ".agents/skills/opendash-theme-authoring/references/core-catalog.json"
    if source_catalog.is_file() and catalog.is_file() and source_catalog.read_bytes() != catalog.read_bytes():
        errors.append("Packaged catalog differs from source")

    for case in ("service", "shop"):
        recipe = plugin_dir / "skills/opendash-theme-authoring/examples" / case / "recipe.json"
        if not recipe.is_file():
            errors.append(f"Missing {case} recipe")

    for sname in SKILL_NAMES:
        skill_md = plugin_dir / "skills" / sname / "SKILL.md"
        if not skill_md.is_file():
            errors.append(f"Missing skills/{sname}/SKILL.md")
            continue
        text = skill_md.read_text(encoding="utf-8")
        fm = FRONTMATTER_RE.match(text)
        if not fm:
            errors.append(f"skills/{sname}/SKILL.md: missing YAML frontmatter")
            continue
        meta = fm.group(1)
        if not re.search(rf"(?m)^name:\s*{re.escape(sname)}\s*$", meta):
            errors.append(f"skills/{sname}/SKILL.md: mismatched frontmatter name")
        if not re.search(r"(?m)^description:\s*\S.{20,}\s*$", meta):
            errors.append(f"skills/{sname}/SKILL.md: missing single-line description")

    # Verify every relative Markdown link inside the exported plugin resolves inside plugin_dir!
    root_resolved = plugin_dir.resolve()
    for md_file in sorted(plugin_dir.rglob("*.md")):
        for lineno, line in _active_md_lines(md_file):
            for match in MARKDOWN_LINK_RE.finditer(line):
                raw_link = match.group(1).strip().split(" ", 1)[0].strip("<>")
                parsed = urlsplit(raw_link)
                if parsed.scheme or parsed.netloc or not parsed.path:
                    continue
                if parsed.path.startswith("/"):
                    errors.append(f"{md_file.relative_to(plugin_dir)}:{lineno}: absolute link {raw_link}")
                    continue
                target = (md_file.parent / unquote(parsed.path)).resolve()
                try:
                    target.relative_to(root_resolved)
                except ValueError:
                    errors.append(
                        f"{md_file.relative_to(plugin_dir)}:{lineno}: link escapes plugin bundle ({raw_link})"
                    )
                    continue
                if not target.exists():
                    errors.append(
                        f"{md_file.relative_to(plugin_dir)}:{lineno}: broken link in exported plugin ({raw_link})"
                    )

    return errors


def _copy_clean_tree(src: Path, dst: Path) -> None:
    shutil.copytree(
        src,
        dst,
        ignore=shutil.ignore_patterns("__pycache__", "*.pyc", ".DS_Store"),
    )


def build_plugin_dir(kit_dir: Path, skills_root: Path, dest_dir: Path) -> None:
    if dest_dir.exists():
        shutil.rmtree(dest_dir)
    dest_dir.mkdir(parents=True, exist_ok=True)
    shutil.copy2(kit_dir / "plugin.json", dest_dir / "plugin.json")
    shutil.copy2(kit_dir / "README.md", dest_dir / "README.md")
    shutil.copy2(kit_dir / "pack-plugin.py", dest_dir / "pack-plugin.py")
    _copy_clean_tree(kit_dir / "rules", dest_dir / "rules")
    out_skills = dest_dir / "skills"
    out_skills.mkdir(parents=True, exist_ok=True)
    for sname in SKILL_NAMES:
        src_skill = skills_root / sname
        if not src_skill.is_dir():
            raise FileNotFoundError(f"Required source skill directory missing: {src_skill}")
        _copy_clean_tree(src_skill, out_skills / sname)


def export_plugin(kit_dir: Path, skills_root: Path, out_path: Path) -> dict[str, object]:
    if out_path.suffix.lower() == ".zip":
        with tempfile.TemporaryDirectory() as tmp:
            staged = Path(tmp) / "opendash-theme-kit"
            build_plugin_dir(kit_dir, skills_root, staged)
            errors = verify_exported_plugin_dir(staged)
            if errors:
                return {"ok": False, "out": str(out_path), "errors": errors}
            out_path.parent.mkdir(parents=True, exist_ok=True)
            file_count = 0
            with zipfile.ZipFile(out_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
                for item in sorted(staged.rglob("*")):
                    if item.is_file():
                        arcname = f"opendash-theme-kit/{item.relative_to(staged).as_posix()}"
                        zf.write(item, arcname)
                        file_count += 1
            return {"ok": True, "format": "zip", "out": str(out_path), "files": file_count, "errors": []}

    build_plugin_dir(kit_dir, skills_root, out_path)
    errors = verify_exported_plugin_dir(out_path)
    file_count = sum(1 for p in out_path.rglob("*") if p.is_file())
    return {
        "ok": len(errors) == 0,
        "format": "directory",
        "out": str(out_path),
        "files": file_count,
        "errors": errors,
    }


class _SelfTests(unittest.TestCase):
    def test_catalog_and_remote_examples(self) -> None:
        repo = Path(__file__).resolve().parents[3]
        refs = repo / ".agents/skills/opendash-theme-authoring/references"
        catalog = json.loads((refs / "core-catalog.json").read_text(encoding="utf-8"))
        blocks = catalog["blocks"]
        sources = repo / "cms/crates/opendash-server/src/builtin_blocks"
        manifests = [json.loads(p.read_text(encoding="utf-8")) for p in sources.glob("*/block.json")]
        self.assertEqual(len(manifests), len(blocks))
        self.assertEqual({m["id"]: m for m in manifests}, {k: v["manifest"] for k, v in blocks.items()})
        self.assertIn("select", catalog["field_types"])
        self.assertIn("core/section_header", catalog["field_sets"])

        def check_node(node):
            schema = blocks[node["block_id"]]["schema"]
            fields = {field["key"]: field for field in schema["fields"]}
            for key, value in node.get("props", {}).items():
                self.assertIn(key, fields, node)
                if fields[key].get("options"):
                    self.assertIn(value, [option["value"] for option in fields[key]["options"]])
            for child in node.get("children", []):
                check_node(child)

        for name in ("commerce-remote.md", "remote-operations.md"):
            text = (refs / name).read_text(encoding="utf-8")
            examples = re.findall(r"```json\n(.*?)\n```", text, re.S)
            self.assertTrue(examples, name)
            for example in examples:
                obj = json.loads(example)
                if isinstance(obj, dict):
                    for key in obj.get("arguments", {}).get("block_ids", []):
                        self.assertIn(key, blocks)
                    obj = obj.get("blocks", [])
                for node in obj:
                    check_node(node)

    def test_exports_both_directory_and_zip_cleanly(self) -> None:
        kit_dir = Path(__file__).resolve().parent
        repo_root = kit_dir.parents[2]
        skills_root = repo_root / ".agents" / "skills"
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            dir_res = export_plugin(kit_dir, skills_root, tmp_path / "opendash-theme-kit")
            self.assertTrue(dir_res["ok"], dir_res)
            self.assertGreaterEqual(int(dir_res["files"]), 15)  # type: ignore[arg-type]

            zip_target = tmp_path / "opendash-theme-kit.zip"
            zip_res = export_plugin(kit_dir, skills_root, zip_target)
            self.assertTrue(zip_res["ok"], zip_res)
            with zipfile.ZipFile(zip_target, "r") as zf:
                names = set(zf.namelist())
                extracted = tmp_path / "extracted"
                zf.extractall(extracted)
            root = extracted / "opendash-theme-kit" / "skills"
            self.assertEqual(
                {f.parent.name for f in root.glob("*/SKILL.md")},
                {"opendash-theme", "opendash-theme-design", "opendash-stitch-to-theme",
                 "opendash-theme-authoring", "opendash-theme-qa", "opendash-plugin-authoring", "opendash-theme-release"},
            )
            self.assertTrue((root / "opendash-stitch-to-theme/scripts/audit_stitch_html.py").is_file())
            self.assertIn("opendash-theme-kit/plugin.json", names)
            self.assertIn("opendash-theme-kit/rules/AGENTS.md", names)
            self.assertIn("opendash-theme-kit/skills/opendash-stitch-to-theme/SKILL.md", names)
            self.assertIn("opendash-theme-kit/skills/opendash-theme-authoring/SKILL.md", names)
            self.assertIn("opendash-theme-kit/skills/opendash-theme-authoring/references/remote-site-assembly.md", names)
            self.assertIn("opendash-theme-kit/skills/opendash-plugin-authoring/SKILL.md", names)
            self.assertIn("opendash-theme-kit/skills/opendash-theme-qa/SKILL.md", names)

            # Confirm broken link detection works
            bad_md = tmp_path / "opendash-theme-kit" / "skills" / "opendash-theme-qa" / "SKILL.md"
            bad_md.write_text(
                bad_md.read_text(encoding="utf-8") + "\nSee [missing](./does-not-exist.md).\n",
                encoding="utf-8",
            )
            errs = verify_exported_plugin_dir(tmp_path / "opendash-theme-kit")
            self.assertTrue(any("does-not-exist.md" in e for e in errs))


def main(argv: list[str] | None = None) -> int:
    for _stream in (sys.stdout, sys.stderr):
        if hasattr(_stream, "reconfigure"):
            _stream.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description="Package opendash-theme-kit Antigravity Plugin.")
    parser.add_argument("--out", help="Output directory or .zip file path.")
    parser.add_argument("--verify", action="store_true", help="Stage into a temporary directory and verify bundle.")
    parser.add_argument("--self-test", action="store_true", help="Run built-in unit tests.")
    args = parser.parse_args(argv)

    if args.self_test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(_SelfTests)
        suite.addTests(unittest.defaultTestLoader.discover(str(Path(__file__).parent), pattern="test_delivery.py"))
        result = unittest.TextTestRunner(verbosity=2).run(suite)
        return 0 if result.wasSuccessful() else 1

    kit_dir = Path(__file__).resolve().parent
    repo_root = kit_dir.parents[2]
    skills_root = repo_root / ".agents" / "skills"

    if args.verify:
        with tempfile.TemporaryDirectory() as tmp:
            res = export_plugin(kit_dir, skills_root, Path(tmp) / "opendash-theme-kit")
        print(json.dumps(res, indent=2, ensure_ascii=False))
        return 0 if res["ok"] else 1

    if not args.out:
        parser.error("--out <dest>, --verify, or --self-test is required.")

    res = export_plugin(kit_dir, skills_root, Path(args.out).expanduser().resolve())
    print(json.dumps(res, indent=2, ensure_ascii=False))
    return 0 if res["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
