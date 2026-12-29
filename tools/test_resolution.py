"""Check handoff deadlines independently of QEMU and physical hardware."""
import unittest

from resolution import analyze, analyze_cores, deadline


class StreamingTests(unittest.TestCase):
    def test_producer_waits_for_the_previous_read(self):
        mode = (40, 4, 1, 3, 24000, 100, 4)
        draw = [10, 15, 15, 15, 15] * 60
        publish = [20] * 60
        r = analyze_cores(draw, publish, mode, 1)
        self.assertAlmostEqual(r["core0"]["spare_pct"], 82.5)
        self.assertAlmostEqual(r["core1_spare_pct"], 95)
        self.assertEqual(r["handoff_cycles"], 370)
        self.assertAlmostEqual(r["max_cpi"], 4, places=5)
        # The last apply and the first publish must fit together.
        publish[0] = 360
        draw[-5] = 50
        r = analyze_cores(draw, publish, mode, 1)
        self.assertGreater(r["core0"]["deadline_cycles"], 0)
        self.assertGreater(r["core1_min_spare_pct"], 0)
        self.assertEqual(r["handoff_cycles"], -10)
        self.assertAlmostEqual(r["max_cpi"], 400 / 410)
        with self.assertRaises(ValueError):
            analyze_cores(draw, publish[:-1], mode, 1)

    def test_per_band_deadline_can_fail_with_positive_headroom(self):
        # Four bands at 100 clocks each. With three buffers only one band is
        # available for drawing while the other two are reserved for scanout.
        costs = [10, 100, 40, 40, 40] * 60
        result = analyze(costs, (40, 4, 1, 3, 24000, 100, 4), "332", 1)
        self.assertEqual(result["scan_hz"], 60)
        self.assertEqual(result["buffer_bytes"], 120)
        self.assertAlmostEqual(result["spare_pct"], 42.5)
        self.assertEqual(result["deadline_cycles"], -10)
        self.assertAlmostEqual(result["max_cpi"], 100 / 110, places=5)
        result = analyze(costs, (40, 4, 1, 4, 24000, 100, 4), "332", 1)
        self.assertEqual(result["deadline_cycles"], 90)

    def test_blanking_and_frame_wrap(self):
        # Vertical blanking between the final band and the first of the next
        # frame only helps work scheduled across that transition.
        self.assertEqual(deadline([[0, 30, 30, 120, 30]], 1, 1, 3, 100, 4), -20)
        self.assertEqual(deadline([[0, 30, 30, 120, 30]], 1, 1, 3, 100, 5), 70)
        self.assertEqual(deadline([[0, 120, 30, 30, 30]], 1, 1, 3, 100, 5), -20)

    def test_invalid_modes_and_missing_samples(self):
        for mode in [(40, 4, 1, 2, 24000, 100, 4), (40, 4, 1, 5, 24000, 100, 4),
                     (43, 4, 1, 3, 24000, 100, 4), (40, 4, 0, 3, 24000, 100, 4)]:
            with self.assertRaises(ValueError):
                analyze([1] * 300, mode, "111", 1)
        with self.assertRaises(ValueError):
            analyze([100] * 299, (40, 4, 1, 3, 24000, 100, 4), "111", 1)


if __name__ == "__main__":
    unittest.main()
