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
