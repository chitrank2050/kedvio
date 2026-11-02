"""Independent eligibility controls for the large-table follow-up."""
import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location("followup", Path(__file__).with_name("followup.py"))
probe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(probe)


class EligibilityTests(unittest.TestCase):
    def test_unsafe_shapes_and_numeric_forms_are_not_selected(self):
        for text in ['{"items":[1]}', '[{"a":1,"a":2},{"a":2}]', '[{"a":1e30},{"a":2}]',
                     '[{"a":null},{"a":{}}]', '[{"a":-0},{"a":0}]']:
            self.assertFalse(probe.eligible(text))

    def test_generated_eligible_tables_keep_types(self):
        cases = probe.cases()
        self.assertGreaterEqual(len(cases), 100)
        self.assertTrue(any(probe.eligible(record["source"]) for record in cases))
        self.assertTrue(any(not probe.eligible(record["source"]) for record in cases))


if __name__ == "__main__":
    unittest.main()
