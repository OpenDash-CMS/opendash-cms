import json
import runpy
import tempfile
import unittest
from pathlib import Path

import check_contract as check


class Contracts(unittest.TestCase):
    def test_bad_examples(self):
        catalog = json.loads(check.CATALOG.read_text())
        for bad in ({"block_id": "core/missing"}, {"use_field_set": "core/wrong"},
                    {"block_id": "core/heading", "props": {"broken": True}},
                    {"block_id": "core/product-field", "props": {"source": "wrong"}}):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                check.check_values({"builder_blocks": [bad]}, catalog)

    def test_missing_recipe_reference(self):
        obj = json.loads((check.AUTHOR / "examples/shop/recipe.json").read_text(encoding="utf-8"))
        obj["blueprint"]["media"][0]["key"] = "wrong"
        with self.assertRaisesRegex(ValueError, "unknown media"):
            check.check_recipe("shop", obj, json.loads(check.CATALOG.read_text(encoding="utf-8")))

    def test_invalid_json(self):
        for source in ("{", '{"a":1,"a":2}', "NaN"):
            with self.assertRaises(ValueError):
                check.strict_json(source)

    def test_package_drift(self):
        pack = runpy.run_path(str(check.KIT / "pack-plugin.py"))
        with tempfile.TemporaryDirectory() as tmp:
            kit = Path(tmp) / "kit"
            pack["build_plugin_dir"](check.KIT, check.SKILLS, kit)
            verify = pack["verify_exported_plugin_dir"]
            self.assertEqual(verify(kit), [])
            file = kit / "skills/opendash-theme-authoring/references/core-catalog.json"
            data = json.loads(file.read_text())
            data["blocks"]["core/heading"]["schema"]["fields"][0]["default"] = "changed"
            file.write_text(json.dumps(data))
            self.assertIn("Packaged catalog differs from source", verify(kit))
            file.write_text("{")
            self.assertTrue(any("Invalid offline catalog" in e for e in verify(kit)))
            asset = "opendash-theme-qa/scripts/visual_qa_runner.py"
            (kit / "skills" / asset).unlink()
            self.assertIn("Missing " + asset, verify(kit))


if __name__ == "__main__":
    unittest.main()
