import importlib.util
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("balance", Path(__file__).with_name("balance.py"))
balance = importlib.util.module_from_spec(spec)
spec.loader.exec_module(balance)


class Balance(unittest.TestCase):
    def test_numbers_and_ranges(self):
        self.assertEqual(balance.numbers("1,4-6"), [1, 4, 5, 6])

    def test_all_twelve_commanders_are_found(self):
        self.assertEqual(len(set(balance.heroes())), 12)

    def test_a_card_is_compared_with_runs_of_the_same_gate(self):
        runs = [
            {"chapter": 0, "victory": True, "bonds": ["a"]},
            {"chapter": 0, "victory": True, "bonds": []},
            {"chapter": 5, "victory": True, "bonds": ["a"]},
            {"chapter": 5, "victory": False, "bonds": []},
        ]
        self.assertEqual(balance.worth(runs, lambda run: run["bonds"]), [("a", 2, 0.5)])


if __name__ == "__main__":
    unittest.main()
