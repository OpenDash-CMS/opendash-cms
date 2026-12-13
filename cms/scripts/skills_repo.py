"""Explicit local Skills checkout for operator browser tests only."""
from pathlib import Path
import re

from theme_kit_acceptance import SKILLS

QA = "skills/opendash-theme-qa/scripts/visual_qa_runner.py"
PACK = "packages/opendash-theme-kit/pack-plugin.py"
ASSETS = (QA, PACK,
          "skills/opendash-theme-authoring/references/core-catalog.json",
          "skills/opendash-theme-authoring/examples/remote_theme_client.py",
          "skills/opendash-theme-authoring/examples/service/recipe.json",
          "skills/opendash-theme-authoring/examples/shop/recipe.json")


def checkout(root):
    if not root:
        raise ValueError("Supply --skills-repo pointing to a reviewed opendash-skills checkout")
    base = Path(root).resolve(strict=True)
    for name in (*ASSETS, *(f"skills/{s}/SKILL.md" for s in sorted(SKILLS))):
        asset = base/name
        if not asset.is_file() or asset.resolve() != asset:
            raise ValueError(f"Missing or linked Skills asset: {name}")
    return base


def package_source(repo, kit, sha256):
    if kit is not None or sha256 is not None:
        if repo is not None or not kit or not re.fullmatch("[0-9a-f]{64}", sha256 or ""):
            raise ValueError("Choose --kit FILE --sha256 HEX or --skills-repo DIR")
        if not kit.is_file():
            raise ValueError("Missing kit ZIP")
        return None
    return checkout(repo)/PACK
