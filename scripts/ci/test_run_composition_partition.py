"""Exercise scheduling against a real Rust libtest, including a failing case."""

import importlib.util
import io
import json
from contextlib import redirect_stdout
from pathlib import Path
import subprocess
import tempfile
import unittest

spec = importlib.util.spec_from_file_location(
    "composition_partition", Path(__file__).with_name("run-composition-partition.py"),
)
runner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runner)


class PartitionTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.directory = tempfile.TemporaryDirectory(prefix="composition-scheduler-")
        cls.addClassCleanup(cls.directory.cleanup)
        directory = Path(cls.directory.name)
        source = directory / "cases.rs"
        source.write_text('''
            #[test] fn alpha() {}
            #[test] fn alphabet() {}
            #[test] #[ignore] fn beta() { panic!("ignored original"); }
            #[test] fn gamma() { panic!("required failure"); }
        ''')
        cls.binary = directory / "cases"
        subprocess.run(["rustc", "--test", str(source), "-o", str(cls.binary)], check=True)

    def run_partition(self, index, count):
        output = io.StringIO()
        with redirect_stdout(output):
            status = runner.run_partition([str(self.binary)], index, count)
        return status, json.loads(output.getvalue())

    def test_complete_disjoint_inventory_and_failure_propagation(self):
        results = [self.run_partition(index, 2) for index in range(2)]
        names = [result[1]["selected_names"] for result in results]
        self.assertEqual(sorted(names[0] + names[1]), ["alpha", "alphabet", "beta", "gamma"])
        self.assertFalse(set(names[0]) & set(names[1]))
        # beta remains ignored; gamma must fail its partition, without skipping
        # or reclassifying the intentional fixture failure as scheduling success.
        self.assertEqual([result[0] for result in results], [0, 101])

    def test_exact_filters_do_not_match_longer_names(self):
        status, selection = self.run_partition(0, 4)
        self.assertEqual(selection["selected_names"], ["alpha"])
        self.assertEqual(status, 0)
        listing = subprocess.check_output(
            [str(self.binary), "--exact", "alpha", "--list", "--format", "terse"], text=True,
        )
        self.assertEqual(listing.strip(), "alpha: test")

    def test_invalid_or_empty_discovery_fails_closed(self):
        with self.assertRaises(ValueError):
            self.run_partition(4, 4)
        with self.assertRaises(subprocess.CalledProcessError):
            runner.run_partition([str(self.binary), "--not-a-libtest-option"], 0, 4)
        with self.assertRaises(ValueError):
            runner.run_partition([str(self.binary), "--exact", "absent"], 0, 4)

    def test_empty_partition_does_not_run_unfiltered_suite(self):
        status, selection = self.run_partition(4, 5)
        self.assertEqual(selection["selected_names"], [])
        self.assertEqual(status, 0)


if __name__ == "__main__":
    unittest.main()
