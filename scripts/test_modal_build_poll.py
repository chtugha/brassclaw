"""Original-result read faults; no cloud job, compiler or paid work is started."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import Mock, call, patch

import modal

sys.path.insert(0, str(Path(__file__).parent))
import modal_build


class OriginalBuildPollTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.directory = Path(self.temporary.name)
        self.state = {"function_call_id": "fc-original"}
        self.request = {"job_id": "original-job"}

    def test_transport_fault_retains_original_call_then_collects_its_result(self):
        original = Mock(spec=["get"])
        result = {"returncode": 0, "job_id": "original-job"}
        original.get.side_effect = [modal.exception.ConnectionError("Deadline exceeded"),
                                    TimeoutError(), result]
        with patch.object(modal_build, "record_remote_observation") as observe, \
                patch.object(modal_build.time, "sleep") as sleep:
            returned = modal_build.wait_original_build(
                original, self.directory, self.state, self.request)
        self.assertIs(returned, result)
        self.assertEqual(original.get.call_args_list, [call(timeout=5)] * 3)
        sleep.assert_called_once_with(5)
        self.assertGreaterEqual(observe.call_count, 1)
        records = list((self.directory / "result-transport-errors").glob("*.json"))
        self.assertEqual(len(records), 1)
        retained = json.loads(records[0].read_text())
        self.assertEqual(retained["job_id"], self.request["job_id"])
        self.assertEqual(retained["function_call_id"], self.state["function_call_id"])
        self.assertEqual(retained["error"], "ConnectionError")
        self.assertEqual(retained["operation"], "read_original_function_result")

    def test_provider_terminal_failures_are_never_empty_polls(self):
        for error_type in [modal.exception.FunctionTimeoutError, modal.exception.RemoteError]:
            with self.subTest(error=error_type.__name__):
                original = Mock(spec=["get"])
                original.get.side_effect = error_type("terminal original result")
                with patch.object(modal_build, "record_remote_observation") as observe, \
                        patch.object(modal_build.time, "sleep") as sleep:
                    with self.assertRaises(error_type):
                        modal_build.wait_original_build(
                            original, self.directory, self.state, self.request)
                original.get.assert_called_once_with(timeout=5)
                observe.assert_not_called()
                sleep.assert_not_called()

    def test_empty_poll_keeps_actual_failed_compiler_receipt(self):
        original = Mock(spec=["get"])
        result = {"returncode": 101, "job_id": "original-job"}
        original.get.side_effect = [TimeoutError(), result]
        with patch.object(modal_build, "record_remote_observation"), \
                patch.object(modal_build.time, "sleep") as sleep:
            returned = modal_build.wait_original_build(
                original, self.directory, self.state, self.request)
        self.assertIs(returned, result)
        self.assertEqual(returned["returncode"], 101)
        sleep.assert_not_called()


if __name__ == "__main__":
    unittest.main()
