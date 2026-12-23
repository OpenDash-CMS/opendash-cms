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
