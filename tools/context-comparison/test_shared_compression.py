"""Keep shared fixtures stable and reject fact retention without the outlier relationship."""
import hashlib
import unittest

from shared_compression import facts, fixture


class SharedCompressionTests(unittest.TestCase):
    def test_json_fixture_matches_the_reviewed_headroom_input(self):
        self.assertEqual(hashlib.sha256(fixture().encode()).hexdigest(),
                         "f5f8766e67a410bb3637739cd55e969671b2fdab5910eaa8e7b0d24189c3fb68")

    def test_literals_in_different_rows_do_not_prove_the_outlier_relationship(self):
        result = facts("public-fixture-098 status=200\n503 9041 upstream unavailable; retry budget exhausted")
        self.assertEqual(result["missing_literals"], [])
        self.assertFalse(result["outlier_fields_in_one_row"])

    def test_dropped_status_remains_a_miss(self):
        self.assertEqual(facts("public-fixture-098 9041 upstream unavailable; retry budget exhausted"),
                         {"missing_literals": ["503"], "outlier_fields_in_one_row": False})


if __name__ == "__main__":
    unittest.main()
