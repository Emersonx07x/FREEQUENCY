#!/usr/bin/env python3
"""Portable regression checks for the fail-fast selector preflight."""
import runpy
import unittest
from pathlib import Path

catalog = runpy.run_path(str(Path(__file__).with_name("validate-regression-catalog.py")))
validate = catalog["validate"]
registrations = catalog["registrations"]
root = catalog["ROOT"]
runner = catalog["RUNNER"].read_text(encoding="utf-8")


class RegressionCatalogTests(unittest.TestCase):
    def test_current_catalog(self):
        count, groups = validate(root, runner)
        self.assertEqual(count, len(registrations(runner)))
        self.assertGreater(groups, 1)

    def test_rating_integration_cannot_be_selected_as_lib(self):
        with self.assertRaisesRegex(ValueError, r"No source test found: library/lib"):
            validate(root, "run_filter library freequency_smart_rating_membership_")

    def test_undeclared_cargo_target(self):
        with self.assertRaisesRegex(ValueError, r"Undeclared integration target"):
            validate(root, "run_filter library freequency_smart_rating_membership_ products")

    def test_stale_filter_is_rejected(self):
        with self.assertRaisesRegex(ValueError, r"No source test found: ui/lib"):
            validate(root, "run_filter ui freequency_nonexistent_regression_")

    def test_candidate_tests_cannot_be_selected_in_default_feature_mode(self):
        with self.assertRaisesRegex(ValueError, r"No source test found: windows-updater/lib-default"):
            validate(root, "run_filter windows-updater freequency_update_release_ lib-default")

    def test_malformed_and_duplicate_registrations(self):
        with self.assertRaisesRegex(ValueError, "Malformed"):
            registrations("run_filter library rating integration unexpected")
        with self.assertRaisesRegex(ValueError, "duplicate"):
            registrations("run_filter library rating\nrun_filter library rating lib")


if __name__ == "__main__":
    unittest.main()
