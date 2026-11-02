"""Check that smaller, broken context cannot win the comparison."""
import importlib.util
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("comparison", Path(__file__).with_name("run.py"))
comparison = importlib.util.module_from_spec(spec)
spec.loader.exec_module(comparison)


class PreservationTests(unittest.TestCase):
    def test_scalar_types_and_duplicates_remain_distinct(self):
        self.assertNotEqual(comparison.strict_json('[{"a":true}]'), comparison.strict_json('[{"a":"true"}]'))
        self.assertNotEqual(comparison.strict_json('{"a":1,"a":2}'), comparison.strict_json('{"a":2}'))

    def test_missing_declaration_is_reported(self):
        result = comparison.check_facts("fn kept() {}", ["fn kept()", "fn missing()"])
        self.assertEqual(result["omitted"], ["fn missing()"])

    def test_json_bundle_rejects_malformed_output(self):
        with self.assertRaises(ValueError):
            comparison.decode_bundle("{oops", "json")

    def test_unknown_format_does_not_guess(self):
        with self.assertRaises(ValueError):
            comparison.decode_bundle("anything", "unknown")

    def test_xml_preserves_escaped_data(self):
        self.assertEqual(comparison.decode_bundle('<context><file path="a">&lt;x&gt;</file></context>', "xml"), {"a": "<x>"})


if __name__ == "__main__":
    unittest.main()
