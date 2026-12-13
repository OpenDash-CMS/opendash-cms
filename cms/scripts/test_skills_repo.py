from pathlib import Path
import tempfile
import unittest

from skills_repo import ASSETS, PACK, SKILLS, checkout, package_source


class SkillsRepo(unittest.TestCase):
    def test_checkout(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            paths = [root/item for item in ASSETS] + [root/"skills"/s/"SKILL.md" for s in SKILLS]
            for path in paths:
                path.parent.mkdir(parents=True, exist_ok=True)
                path.touch()
            self.assertEqual(package_source(root, None, None), root/PACK)
            for path in paths:
                path.unlink()
                with self.assertRaises(ValueError):
                    checkout(root)
                path.touch()
            with self.assertRaises(ValueError):
                checkout(root/"skills")

    def test_zip_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            kit = Path(tmp)/"bundle.zip"
            kit.touch()
            digest = "a"*64
            self.assertIsNone(package_source(None, kit, digest))
            for args in [(None, kit, None), (None, None, digest), (None, None, None),
                         (kit.parent, kit, digest), (None, kit, "short")]:
                with self.assertRaises(ValueError):
                    package_source(*args)


if __name__ == "__main__":
    unittest.main()
