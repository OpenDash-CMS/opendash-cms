import unittest
import audit_licenses as audit


class Audit(unittest.TestCase):
    def test_pins(self):
        data = audit.read(audit.POLICY.with_name("rights.json"))
        actual = audit.inventory(audit.ROOT)
        self.assertEqual(data["inputs"], actual)
        policy = audit.read(audit.POLICY)
        for key in data["reviews"]:
            data["reviews"][key] = dict(status="cleared", evidence="fixture", reviewer_role="test")
        self.assertEqual(audit.check(policy, data, actual), [])
        actual.pop(next(iter(actual)))
        self.assertTrue(audit.check(policy, data, actual))
        data["reviews"]["assets"]["evidence"] = None
        self.assertIn("pending: assets", audit.check(policy, data, data["inputs"]))

    def test_scope_and_decision(self):
        data = audit.read(audit.POLICY.with_name("rights.json"))
        observed = audit.scopes(audit.ROOT)
        for row in data["records"].values():
            row.update(status="cleared", selected="fixture", reviewer_role="test",
                       evidence="fixture", preferred_source="fixture", role="build")
        self.assertEqual(audit.review_inputs(data, observed), [])
        key = next(iter(observed))
        data["records"][key]["status"] = "excluded"
        self.assertTrue(audit.review_inputs(data, observed))
        data["records"][key]["reason"] = "test only"
        observed[key]["targets"] = ["unexpected"]
        self.assertEqual(audit.review_inputs(data, observed), ["scope drift: "+key])

    def test_review_evidence(self):
        from license_evidence import check_assets, validate_decisions
        rights = audit.read(audit.POLICY.with_name("rights.json"))
        check_assets()
        validate_decisions(rights)
        cases = [("cargo:ring@0.17.14", "selected", "ISC"),
                 ("cargo:self_cell@1.3.0", "selected", "GPL-2.0-only"),
                 ("cargo:age@0.13.0", "evidence", "archive-inventory.json#cargo:age@0.13.0"),
                 ("cargo:bech32@0.12.0", "preferred_source", "missing")]
        for key, field, changed in cases:
            row = rights["records"][key]
            original = row[field]
            row[field] = changed
            self.assertRaises(ValueError, validate_decisions, rights)
            row[field] = original
