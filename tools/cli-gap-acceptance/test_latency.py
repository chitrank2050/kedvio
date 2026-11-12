"""Guard the approved p95 boundaries and fixed sample count."""
import unittest

from latency import summarize


class LatencyContractTests(unittest.TestCase):
    def test_passthrough_uses_p95_not_maximum_and_accepts_10ms(self):
        row = summarize("passthrough", False, [10.0] * 48 + [100.0, 200.0])
        self.assertEqual(row["p95_ms"], 10.0)
        self.assertEqual(row["limit_ms"], 10)
        self.assertTrue(row["passed"])

    def test_slow_transform_tail_fails_even_when_median_is_within_limit(self):
        row = summarize("toon_distinct", True, [50.0] * 47 + [51.0] * 3)
        self.assertEqual(row["p50_ms"], 50.0)
        self.assertEqual(row["p95_ms"], 51.0)
        self.assertFalse(row["passed"])

    def test_transform_boundary_is_inclusive_with_metrics_off(self):
        self.assertTrue(summarize("fold_reused", False, [50.0] * 50)["passed"])

    def test_incomplete_sample_set_is_not_qualified(self):
        with self.assertRaises(ValueError):
            summarize("passthrough", False, [1.0] * 49)

    def test_unknown_scenario_cannot_fall_into_a_looser_limit(self):
        with self.assertRaises(ValueError):
            summarize("other_hook", False, [1.0] * 50)


if __name__ == "__main__":
    unittest.main()
