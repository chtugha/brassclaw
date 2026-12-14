"""Local settings/lock/controller regression tests; no Cargo or Modal compute."""

import argparse
import ast
import asyncio
from contextlib import nullcontext, redirect_stdout, redirect_stderr
import io
import json
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).parent))
import build_settings
import local_build
import modal_build
import modal_container_probe as probe
import modal_source_sync as sync
from modal_build_worker import encoded
from test_modal_source_sync import SourceFixture


# Modal 1.6.3: FunctionTimeoutError -> modal TimeoutError -> Error.
# The SDK TimeoutError is distinct from Python's built-in poll TimeoutError.
class SDKError(Exception):
    pass


class SDKTimeoutError(SDKError):
    pass


class SDKFunctionTimeoutError(SDKTimeoutError):
    pass


class SDKOutputExpiredError(SDKTimeoutError):
    pass


class SDKRemoteError(SDKError):
    pass


class SDKConnectionError(SDKError):
    pass


SDK_EXCEPTIONS = SimpleNamespace(FunctionTimeoutError=SDKFunctionTimeoutError,
                                 OutputExpiredError=SDKOutputExpiredError, RemoteError=SDKRemoteError,
                                 ConnectionError=SDKConnectionError)


def arguments(**overrides):
    values = dict(config=None, platform="apple", environment="brassclaw", volume="brassclaw-build",
                  qualification=True, confirmed_modal=True, estimated_local_secs=600,
                  cargo=["cargo", "build", "--locked", "-p", "brassclaw_reborn_cli",
                         "--bin", "brassclaw-reborn", "--target", "aarch64-apple-darwin"])
    values.update(overrides)
    return argparse.Namespace(**values)


class SettingsTests(unittest.TestCase):
    def test_qualified_defaults_and_explicit_burst_limit(self):
        defaults = build_settings.modal_resources(arguments())
        burst = build_settings.modal_resources(arguments(cpu_limit=16, jobs=16))
        self.assertEqual((defaults["cpu"], defaults["cpu_limit"], defaults["jobs"]), (8, 8, 8))
        self.assertEqual(defaults["timeout_secs"], 5400)
        self.assertEqual((burst["cpu"], burst["cpu_limit"], burst["jobs"]), (8, 16, 16))

    def test_explicit_old_shorthand_overrides_both_request_and_limit(self):
        value = build_settings.modal_resources(arguments(cpu=16, memory_mib=65536,
                                                        nonpreemptible=False))
        self.assertEqual((value["cpu"], value["cpu_limit"]), (16, 16))
        self.assertEqual((value["memory_mib"], value["memory_limit_mib"]), (65536, 65536))
        self.assertFalse(value["nonpreemptible"])

    def test_host_and_platform_profiles_are_independent(self):
        with tempfile.TemporaryDirectory() as tmp:
            config = Path(tmp) / "build.toml"
            config.write_text(build_settings.DEFAULT_CONFIG.read_text().replace('jobs = "inherit"', 'jobs = 3')
                              .replace('[modal.apple]', '[modal.apple]\ncpu_limit = 16.0\njobs = 16'))
            self.assertEqual(build_settings.load_settings("local", config=config), {"jobs": 3})
            apple = build_settings.modal_resources(arguments(config=config))
            linux = build_settings.modal_resources(arguments(config=config, platform="linux"))
            self.assertEqual((apple["jobs"], apple["cpu_limit"]), (16, 16))
            self.assertEqual((linux["jobs"], linux["cpu_limit"]), (8, 8))

    def test_invalid_resources_fail_before_any_cloud_access(self):
        for value in (dict(cpu=float("nan")), dict(cpu=float("inf")), dict(cpu=-1),
                      dict(cpu=16, cpu_limit=8), dict(memory_mib=65536, memory_limit_mib=32768),
                      dict(jobs=0), dict(jobs=True), dict(timeout_secs=0), dict(timeout_secs=True),
                      dict(timeout_secs=86401), dict(shutdown_grace_secs=0)):
            with self.subTest(value=value), self.assertRaises(ValueError):
                build_settings.modal_resources(arguments(**value))

    def test_provider_limit_and_interruption_grace_are_independent(self):
        for timeout in (1, 1800, 5400, 86400):
            value = build_settings.modal_resources(arguments(timeout_secs=timeout, shutdown_grace_secs=120))
            self.assertEqual((value["timeout_secs"], value["shutdown_grace_secs"]), (timeout, 120))

    def test_both_platforms_reject_prior_timer_images_before_sync_or_submission(self):
        with tempfile.TemporaryDirectory() as tmp:
            records = Path(tmp)
            for platform, mode in (("apple", modal_build.APPLE_BUILD_MODE), ("linux", "linux-compile/1")):
                prepared = {"rust_version": modal_build.compiler_version(platform), "environment": "brassclaw",
                            "worker_identity": modal_build.PRE_OBSERVATION_WORKER_IDENTITY,
                            "supported_modes": [mode]}
                (records / f"image-{platform}.json").write_bytes(encoded(prepared))
                command = arguments().cargo if platform == "apple" else ["cargo", "clippy", "--locked"]
                with self.subTest(platform=platform), \
                        patch.object(modal_build, "records_root", return_value=records), \
                        patch.object(modal_build, "assert_remote_settled"), \
                        patch.object(modal_build, "sync_source") as sync_source, \
                        patch.object(modal_build, "modal_lock") as lock:
                    with self.assertRaisesRegex(ValueError, "exact worker/image"):
                        modal_build.run(arguments(platform=platform, cargo=command))
                    sync_source.assert_not_called()
                    lock.assert_not_called()

    def test_unknown_and_invalid_local_settings_are_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            config = Path(tmp) / "build.toml"
            for text in ('version = 1\n[local]\njobs = 0',
                         'version = 1\n[local]\ncpu = 8',
                         'version = 1\n[unknown]', 'version = true'):
                config.write_text(text)
                with self.subTest(text=text), self.assertRaises(ValueError):
                    build_settings.load_settings("local", config=config)

    def test_nonfinite_or_negative_estimates_reject_before_sdk_import(self):
        for estimate in (float("nan"), float("inf"), -1):
            with self.subTest(estimate=estimate), patch.dict(sys.modules, {"modal": None}):
                with self.assertRaisesRegex(ValueError, "explicit Modal choice"):
                    modal_build.run(arguments(estimated_local_secs=estimate))

    def test_short_or_unknown_estimates_are_not_a_policy_block(self):
        # The next boundary is image readiness, not a fabricated 60-second estimate.
        for estimate in (None, 0, 12, 59):
            with self.subTest(estimate=estimate), patch.object(modal_build, "records_root", return_value=Path("/nonexistent-build-records")), \
                    patch.object(modal_build, "assert_remote_settled"), patch.dict(sys.modules, {"modal": None}):
                with self.assertRaises(FileNotFoundError):
                    modal_build.run(arguments(estimated_local_secs=estimate))

    def test_linux_compiler_selection_is_independent_of_msrv(self):
        with patch.object(modal_build, "rust_version", side_effect=AssertionError("MSRV is not compiler selection")):
            self.assertEqual(modal_build.compiler_version("linux"), "1.98.1")



class LockTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        root = Path(self.tmp.name)
        self.env = {"BRASSCLAW_CARGO_LOCK": str(root / "local.lock"),
                    "BRASSCLAW_MODAL_LOCK": str(root / "modal.lock"),
                    "CARGO_TARGET_DIR": str(root / "target")}
        self.guard = patch.dict(os.environ, self.env)
        self.guard.start()
        self.addCleanup(self.guard.stop)

    def child_lock(self, name):
        return subprocess.run([sys.executable, "-c",
                               f"from modal_source_sync import {name};\nwith {name}(): pass"],
                              cwd=Path(__file__).parent, capture_output=True, text=True)

    def test_local_and_remote_locks_allow_overlap_in_separate_processes(self):
        with sync.cargo_lock():
            remote = self.child_lock("modal_lock")
            local = self.child_lock("cargo_lock")
        self.assertEqual(remote.returncode, 0, remote.stderr)
        self.assertNotEqual(local.returncode, 0)

    def test_remote_lock_serializes_sync_and_builds(self):
        with sync.modal_lock():
            remote = self.child_lock("modal_lock")
            local = self.child_lock("cargo_lock")
        self.assertNotEqual(remote.returncode, 0)
        self.assertEqual(local.returncode, 0, local.stderr)

    def test_lock_paths_cannot_alias(self):
        with patch.dict(os.environ, {"BRASSCLAW_MODAL_LOCK": self.env["BRASSCLAW_CARGO_LOCK"]}):
            with self.assertRaisesRegex(ValueError, "different paths"):
                sync.modal_lock()

    def test_disconnected_remote_blocks_source_sync_but_not_local_lock(self):
        state = Path(self.env["CARGO_TARGET_DIR"]) / "modal-build/jobs/original/state.json"
        state.parent.mkdir(parents=True)
        state.write_text(json.dumps({"state": "unresolved"}))
        with sync.cargo_lock():
            with self.assertRaisesRegex(RuntimeError, "Unsettled remote"):
                sync.assert_remote_settled()
        state.write_text(json.dumps({"state": "completed"}))
        sync.assert_remote_settled()

    def test_unsettled_remote_rejects_new_controller_before_sync(self):
        state = Path(self.env["CARGO_TARGET_DIR"]) / "modal-build/jobs/original/state.json"
        state.parent.mkdir(parents=True)
        state.write_text(json.dumps({"state": "running"}))
        with patch.dict(sys.modules, {"modal": SimpleNamespace()}), patch.object(modal_build, "sync_source") as upload:
            with self.assertRaisesRegex(RuntimeError, "Unsettled remote"):
                modal_build.run(arguments())
            upload.assert_not_called()

    def test_standalone_sync_rejects_unsettled_job_before_any_cloud_access(self):
        state = Path(self.env["CARGO_TARGET_DIR"]) / "modal-build/jobs/original/state.json"
        state.parent.mkdir(parents=True)
        state.write_text(json.dumps({"state": "unresolved"}))
        with patch.object(sys, "argv", ["modal_source_sync.py"]), patch.object(sync, "sync_source") as upload:
            with self.assertRaisesRegex(RuntimeError, "Unsettled remote"):
                sync.main()
            upload.assert_not_called()


class LocalRunnerTests(unittest.TestCase):
    def _ample_disk(self):
        """Return a disk_usage-like namespace with plenty of free space."""
        total = 500 * 1024**3
        used = 100 * 1024**3
        return SimpleNamespace(total=total, used=used, free=total - used)

    def test_direct_cargo_keeps_target_and_uses_only_local_jobs(self):
        with patch.dict(os.environ, {"CARGO_TARGET_DIR": "/tmp/canonical", "CARGO_BUILD_JOBS": "2"}), \
                patch.object(local_build, "cargo_lock", return_value=nullcontext()), \
                patch.object(local_build.shutil, "disk_usage", return_value=self._ample_disk()), \
                patch.object(local_build.subprocess, "run", return_value=SimpleNamespace(returncode=0)) as run:
            self.assertEqual(local_build.run_local(["cargo", "metadata", "--no-deps"], 4), 0)
            self.assertEqual(run.call_args.args[0], ["cargo", "metadata", "--no-deps"])
            self.assertEqual(run.call_args.kwargs["env"]["CARGO_TARGET_DIR"], "/tmp/canonical")
            self.assertEqual(run.call_args.kwargs["env"]["CARGO_BUILD_JOBS"], "4")
            self.assertEqual(os.environ["CARGO_BUILD_JOBS"], "2")

    def test_disk_gate_checks_both_volumes(self):
        tight = SimpleNamespace(total=100 * 1024**3, used=96 * 1024**3, free=4 * 1024**3)
        ample = self._ample_disk()
        # Cargo-volume tight → rejected.
        with patch.object(local_build, "cargo_lock", return_value=nullcontext()), \
                patch.object(local_build.shutil, "disk_usage", side_effect=[tight, ample]):
            with self.assertRaisesRegex(RuntimeError, "local build space"):
                local_build.run_local(["cargo", "build", "--locked"], "inherit")
        # Artifact-volume tight → rejected.
        with patch.object(local_build, "cargo_lock", return_value=nullcontext()), \
                patch.object(local_build.shutil, "disk_usage", side_effect=[ample, tight]):
            with self.assertRaisesRegex(RuntimeError, "artifact volume"):
                local_build.run_local(["cargo", "build", "--locked"], "inherit")

    def test_toolchain_option_does_not_skip_disk_gate(self):
        # cargo +1.100.0 check must still trigger the disk gate (the defect in
        # the original implementation was that command[1] == "+1.100.0", which is
        # not in the set of subcommand names, so the gate was silently skipped).
        tight = SimpleNamespace(total=100 * 1024**3, used=96 * 1024**3, free=4 * 1024**3)
        ample = self._ample_disk()
        with patch.object(local_build, "cargo_lock", return_value=nullcontext()), \
                patch.object(local_build.shutil, "disk_usage", side_effect=[tight, ample]):
            with self.assertRaisesRegex(RuntimeError, "local build space"):
                local_build.run_local(["cargo", "+1.100.0", "check", "--locked"], "inherit")

    def test_global_options_keep_compile_disk_guards_before_subprocess(self):
        tight = SimpleNamespace(total=100 * 1024**3, used=96 * 1024**3, free=4 * 1024**3)
        prefixes = [[], ["+1.100.0"], ["--offline"], ["-v"],
                    ["+1.100.0", "-v", "--locked"], ["--color", "never", "--frozen"],
                    ["--color=auto", "-vv"]]
        for prefix in prefixes:
            with self.subTest(prefix=prefix), \
                    patch.object(local_build, "cargo_lock", return_value=nullcontext()), \
                    patch.object(local_build.shutil, "disk_usage", return_value=tight), \
                    patch.object(local_build.subprocess, "run") as execute:
                with self.assertRaisesRegex(RuntimeError, "local build space"):
                    local_build.run_local(["cargo", *prefix, "check", "--locked"], "inherit")
                execute.assert_not_called()

    def test_whole_clean_and_uninterpretable_forms_never_execute(self):
        commands = [
            ["cargo", "-v", "clean"], ["cargo", "+1.100.0", "-v", "clean"],
            ["cargo", "--offline", "clean"], ["cargo", "clean", "-p"],
            ["cargo", "clean", "--doc", "-p", "foo"],
            ["cargo", "clean", "--package=foo", "--doc"],
            ["cargo", "clean", "--package="], ["cargo", "clean", "--", "-p", "foo"],
            ["cargo", "clean", "-p", "--release"], ["cargo", "clean", "-p", "foo", "--package"],
            ["cargo", "--color", "clean"], ["cargo", "--", "clean", "-p", "foo"],
            ["cargo", "--unknown", "check"], ["cargo", "b"], ["cargo", "custom-alias"],
            ["cargo", "--config", "build.target-dir='/tmp/other'", "check"],
            ["cargo", "check", "--config=build.target-dir='/tmp/other'"],
            ["cargo", "-C", "/tmp", "check"], ["cargo", "-Zunstable-options", "check"],
            ["cargo", "check", "--target-dir", "/tmp/other"],
            ["cargo", "check", "--target-dir=/tmp/other"],
            ["cargo", "check", "--build-dir=/tmp/other"],
            ["CARGO_TARGET_DIR=/tmp/other", "cargo", "check"],
        ]
        for command in commands:
            with self.subTest(command=command), patch.object(local_build.subprocess, "run") as execute:
                with self.assertRaises(ValueError):
                    local_build.run_local(command, "inherit")
                execute.assert_not_called()

    def test_package_clean_value_forms_are_direct_and_locked(self):
        for option in (["-p", "foo"], ["-pfoo"], ["-p=foo"], ["--package", "foo"],
                       ["--package=foo"], ["-p", "foo", "-pbar", "--profile=test"]):
            command = ["cargo", "+1.100.0", "--offline", "-v", "clean", *option]
            with self.subTest(option=option), \
                    patch.object(local_build, "cargo_lock", return_value=nullcontext()) as lock, \
                    patch.object(local_build.subprocess, "run", return_value=SimpleNamespace(returncode=0)) as execute:
                self.assertEqual(local_build.run_local(command, "inherit"), 0)
                lock.assert_called_once_with()
                self.assertEqual(execute.call_args.args[0], command)
                self.assertNotIn("shell", execute.call_args.kwargs)

    def test_existing_standalone_manifest_gates_keep_local_subcommand_options(self):
        for subcommand, manifest in (("clippy", "tests/monty_control/Cargo.toml"),
                                    ("test", "tests/monty_v1_upgrade/Cargo.toml"),
                                    ("test", "tests/monty_legacy_baseline/Cargo.toml")):
            command = ["cargo", "+1.100.0", "--offline", subcommand,
                       "--manifest-path", manifest, "--locked", "--",
                       *(["-D", "warnings"] if subcommand == "clippy" else ["--list"])]
            with self.subTest(manifest=manifest), \
                    patch.object(local_build, "cargo_lock", return_value=nullcontext()), \
                    patch.object(local_build.shutil, "disk_usage", return_value=self._ample_disk()) as disk, \
                    patch.object(local_build.subprocess, "run", return_value=SimpleNamespace(returncode=0)) as execute:
                self.assertEqual(local_build.run_local(command, "inherit"), 0)
                self.assertEqual(execute.call_args.args[0], command)
                self.assertEqual(disk.call_count, 2)

    def test_top_level_inspection_and_show_settings_do_not_require_disk_or_cargo(self):
        for command in (["cargo", "--help"], ["cargo", "--version"],
                        ["cargo", "+1.100.0", "-v", "--version"], ["cargo", "--list"]):
            with self.subTest(command=command), \
                    patch.object(local_build, "cargo_lock", return_value=nullcontext()), \
                    patch.object(local_build.shutil, "disk_usage") as disk, \
                    patch.object(local_build.subprocess, "run", return_value=SimpleNamespace(returncode=0)) as execute:
                self.assertEqual(local_build.run_local(command, "inherit"), 0)
                execute.assert_called_once()
                disk.assert_not_called()
        with patch.object(local_build.subprocess, "run") as execute:
            self.assertEqual(local_build.run_local([], "inherit", show_settings=True), 0)
            execute.assert_not_called()

    def test_target_override_whole_cleanup_and_shell_are_rejected(self):
        for command in (["cargo", "build", "--target-dir=/tmp/other"], ["cargo", "clean"],
                        ["sh", "-c", "cargo build"]):
            with self.subTest(command=command), self.assertRaises(ValueError):
                local_build.run_local(command, "inherit")


class DrainedProbeTests(unittest.IsolatedAsyncioTestCase):
    async def test_exit_acknowledgement_cannot_finish_before_both_output_pipes(self):
        exited, stdout_ready, stderr_ready = asyncio.Event(), asyncio.Event(), asyncio.Event()
        async def wait():
            exited.set()
            return 0
        async def read_stdout():
            await stdout_ready.wait()
            return '{"observed":true}\n'
        async def read_stderr():
            await stderr_ready.wait()
            return 'retained diagnostic\n'
        process = SimpleNamespace(wait=wait, stdout=SimpleNamespace(read=read_stdout),
                                  stderr=SimpleNamespace(read=read_stderr))
        drained = asyncio.create_task(probe.drain_process(process))
        await exited.wait()
        self.assertFalse(drained.done(), "process exit must not discard delayed stdout")
        stdout_ready.set()
        await asyncio.sleep(0)
        self.assertFalse(drained.done(), "stdout alone must not discard delayed stderr")
        stderr_ready.set()
        self.assertEqual(await drained, ('{"observed":true}\n', 'retained diagnostic\n', 0))

    async def test_remote_failure_preserves_stderr_and_nonzero_exit(self):
        async def value(result):
            return result
        process = SimpleNamespace(wait=lambda: value(17), stdout=SimpleNamespace(read=lambda: value('')),
                                  stderr=SimpleNamespace(read=lambda: value('inspection failed')))
        self.assertEqual(await probe.drain_process(process), ('', 'inspection failed', 17))


class ProbeBoundaryTests(unittest.TestCase):
    def test_unknown_sdk_or_noncanonical_target_is_rejected_before_access(self):
        request = {'job_id': '736e8ba8-ad53-4d53-9011-c1c9b67083fe', 'environment': 'brassclaw'}
        with patch.object(probe, 'version', return_value='1.6.4'):
            with self.assertRaisesRegex(RuntimeError, 'validated SDK'):
                probe.inspect_container('ta-original', request)
        for target, original in [('ta-original;exec', request),
                                 ('ta-original', {**request, 'environment': 'main'}),
                                 ('ta-original', {**request, 'job_id': request['job_id'].upper()})]:
            with self.subTest(target=target, original=original), self.assertRaises(ValueError):
                probe.inspect_container(target, original)

    def test_helper_propagates_actual_exit_and_both_drained_streams(self):
        output, errors = io.StringIO(), io.StringIO()
        with patch.object(sys, 'argv', ['modal_container_probe.py', 'ta-original', '{}']), \
                patch.object(probe, 'inspect_container', return_value=('data', 'diagnostic', 17)), \
                redirect_stdout(output), redirect_stderr(errors):
            self.assertEqual(probe.main(), 17)
        self.assertEqual((output.getvalue(), errors.getvalue()), ('data', 'diagnostic'))


class RemoteObservationTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name)
        self.original = {"job_id": "736e8ba8-ad53-4d53-9011-c1c9b67083fe", "image_id": "im-original",
                         "manifest_sha256": "a" * 64, "environment": "brassclaw"}
        self.state = {"job_id": self.original["job_id"], "app_id": "ap-original", "state": "running"}
        self.sample = {key: self.original[key] for key in ("job_id", "image_id", "manifest_sha256")}

    def responses(self, containers=None, sample=None):
        containers = [{"container_id": "ta-original", "app_id": "ap-original"}] if containers is None else containers
        return [SimpleNamespace(stdout=json.dumps(containers)),
                SimpleNamespace(stdout=json.dumps(self.sample if sample is None else sample))]

    def test_real_cli_grammar_is_read_only_scoped_and_has_communication_timeouts(self):
        with patch.object(modal_build.subprocess, "run", side_effect=self.responses()) as execute:
            observed = modal_build.observe_remote(self.state, self.original)
        listed, inspected = execute.call_args_list
        self.assertEqual(listed.args[0], [sys.executable, "-m", "modal", "container", "list",
                                       "--app-id", "ap-original", "--env", "brassclaw", "--json"])
        self.assertEqual(inspected.args[0][:3], [sys.executable, str(Path(modal_build.__file__).with_name("modal_container_probe.py")), "ta-original"])
        self.assertEqual(json.loads(inspected.args[0][-1]), self.original)
        for call in execute.call_args_list:
            self.assertEqual(call.kwargs["timeout"], 30)
            self.assertTrue(call.kwargs["check"])
            self.assertNotIn("shell", call.kwargs)
        self.assertEqual(observed["containers"][0]["container_id"], "ta-original")

    def test_empty_container_list_never_claims_completion(self):
        with patch.object(modal_build.subprocess, "run", side_effect=self.responses(containers=[])) as execute:
            observed = modal_build.observe_remote(self.state, self.original)
        self.assertEqual(execute.call_count, 1)
        self.assertEqual(observed["containers"], [])
        self.assertNotIn("returncode", observed)

    def test_foreign_ambiguous_or_malformed_container_is_rejected_before_exec(self):
        bad = [[{"container_id": "ta-foreign", "app_id": "ap-foreign"}],
               [{"container_id": "ta-a", "app_id": "ap-original"}] * 2,
               [{"container_id": "ta-bad;touch", "app_id": "ap-original"}], {}]
        for containers in bad:
            with self.subTest(containers=containers), \
                    patch.object(modal_build.subprocess, "run", side_effect=self.responses(containers=containers)) as execute:
                with self.assertRaises(ValueError):
                    modal_build.observe_remote(self.state, self.original)
                self.assertEqual(execute.call_count, 1)

    def test_foreign_observation_is_not_accepted(self):
        with patch.object(modal_build.subprocess, "run", side_effect=self.responses(sample={**self.sample, "job_id": "wrong"})):
            with self.assertRaisesRegex(ValueError, "differs from original job"):
                modal_build.observe_remote(self.state, self.original)

    def test_inspection_error_is_recorded_without_changing_the_job_or_starting_work(self):
        before = dict(self.state)
        errors = [subprocess.TimeoutExpired("read-only CLI", 30),
                  subprocess.CalledProcessError(1, "read-only CLI", stderr="container no longer exists"),
                  ValueError("wrong worker protocol")]
        for error in errors:
            with self.subTest(error=error), patch.object(modal_build, "observe_remote", side_effect=error):
                self.assertFalse(modal_build.record_remote_observation(self.directory, self.state, self.original))
        self.assertEqual(self.state, before)
        self.assertEqual(len(list((self.directory / "remote-observations").glob("*.json"))), 3)
        self.assertFalse((self.directory / "completed.json").exists())
        self.assertIn("error", json.loads((self.directory / "remote-observation.json").read_bytes()))

    def test_manual_inspection_uses_original_app_without_acquiring_the_running_build_lock(self):
        directory = self.directory / "jobs" / self.original["job_id"]
        directory.mkdir(parents=True)
        (directory / "state.json").write_bytes(encoded(self.state))
        (directory / "request.json").write_bytes(encoded(self.original))
        with patch.object(modal_build, "records_root", return_value=self.directory), \
                patch.object(modal_build, "modal_lock") as lock, \
                patch.object(modal_build, "record_remote_observation", return_value=True) as observe:
            self.assertEqual(modal_build.inspect_running(SimpleNamespace(job_id=self.original["job_id"])), 0)
        lock.assert_not_called()
        observe.assert_called_once_with(directory, self.state, self.original)


class ControllerTests(SourceFixture):
    def setUp(self):
        super().setUp()
        # SDK/volume fixtures must use their own locks, including status reads.
        # Never contend with or alter a real local/remote build in this checkout.
        locks = patch.dict(os.environ, {
            "BRASSCLAW_CARGO_LOCK": str(self.base / "local.lock"),
            "BRASSCLAW_MODAL_LOCK": str(self.base / "modal.lock"),
        })
        locks.start()
        self.addCleanup(locks.stop)
        disk = patch.object(modal_build.shutil, "disk_usage", return_value=SimpleNamespace(total=100 * 1024**3, used=10 * 1024**3, free=90 * 1024**3))
        disk.start()
        self.addCleanup(disk.stop)

    def test_status_uses_original_volume_despite_changed_current_options(self):
        directory = self.base / "records/jobs/736e8ba8-ad53-4d53-9011-c1c9b67083fe"
        directory.mkdir(parents=True)
        job = directory.name
        original = {"job_id": job, "command": ["cargo", "build", "--locked"],
                    "image_id": "im-original", "manifest_sha256": "a" * 64,
                    "volume": "original-volume", "environment": "brassclaw"}
        result = {**{key: original[key] for key in ("job_id", "command", "image_id", "manifest_sha256")},
                  "returncode": 0}
        (directory / "state.json").write_bytes(encoded({"state": "running", "job_id": job,
                                                       "function_call_id": "fc-original", "environment": "brassclaw"}))
        (directory / "request.json").write_bytes(encoded(original))
        volume = SimpleNamespace(read_file=lambda path: [encoded(result)])
        selected = []

        def from_name(name, **kwargs):
            selected.append((name, kwargs))
            return volume

        sdk = SimpleNamespace(FunctionCall=SimpleNamespace(from_id=lambda value:
                              SimpleNamespace(get=lambda **kwargs: result)),
                              Volume=SimpleNamespace(from_name=from_name))
        with patch.dict(sys.modules, {"modal": sdk}), \
                patch.object(modal_build, "records_root", return_value=directory.parent.parent):
            modal_build.status(SimpleNamespace(job_id=job, volume="changed-volume"))
        self.assertEqual(selected, [("original-volume", {"environment_name": "brassclaw"})])
        self.assertEqual(json.loads((directory / "state.json").read_text())["state"], "completed")

    def test_resources_and_snapshot_are_submitted_under_remote_not_local_lock(self):
        self._run_transport()

    def test_run_download_failure_is_pending_and_status_retries_original_collection_only(self):
        self._run_transport(fail_download=True)

    def test_test_preparation_pins_normalized_command_worker_and_subject_in_transport(self):
        self._run_transport(test_mode=True)

    def test_run_terminal_sdk_timeout_exits_polling(self):
        self._run_transport(terminal_error=SDKFunctionTimeoutError("function terminated"))

    def test_run_builtin_poll_timeout_continues_to_result(self):
        self._run_transport(poll_once=True)

    def test_observation_failure_does_not_interrupt_or_repeat_the_original_build(self):
        self._run_transport(poll_once=True, observation_ok=False)

    def test_remote_observations_follow_the_sixty_second_cadence_without_replay(self):
        self._run_transport(poll_times=3, clock_values=[0, 1, 1, 30, 62, 62])

    def _run_transport(self, fail_download=False, test_mode=False, terminal_error=None, poll_once=False,
                       observation_ok=True, poll_times=0, clock_values=None):
        # Mock SDK transport only. This does not execute/qualify a remote worker.
        (self.root / "scripts").mkdir()
        (self.root / "scripts/modal_build_worker.py").write_text("# fixture identity\n")
        if test_mode:
            for name in ("modal_build_worker.py", "modal_source_sync.py"):
                (self.root / "scripts" / name).write_bytes(Path(__file__).with_name(name).read_bytes())
            package = self.root / "crates/brassclaw_reborn_composition"
            (package / "src").mkdir(parents=True)
            (package / "Cargo.toml").write_text('[package]\nname="brassclaw_reborn_composition"\nversion="0.1.0"\n')
            (package / "src/lib.rs").write_text("// transport fixture; no compilation\n")
        manifest = sync.capture(self.root, self.base / "source.tar.gz")
        manifest["source_archive"] = sync.BASE_SOURCE_PATH
        manifest_bytes = encoded(manifest)
        records = self.base / "records"
        records.mkdir()
        (records / "image-apple.json").write_text(json.dumps({"rust_version": modal_build.compiler_version("apple"),
                                                               "environment": "brassclaw", "image_id": "im-test",
                                                               "worker_identity": modal_build.worker_identity(),
                                                               "supported_modes": [modal_build.APPLE_BUILD_MODE, modal_build.APPLE_TEST_MODE]}))
        resources, submitted = {}, {}
        spawns, gets = [], []
        remote_files = {sync.MANIFEST_PATH: manifest_bytes, sync.BASE_MANIFEST_PATH: manifest_bytes}

        class App:
            app_id = "ap-test"

            def function(self, **kwargs):
                resources.update(kwargs)
                def decorate(function):
                    def spawn(original):
                        spawns.append(original["job_id"])
                        submitted.update(original)
                        result = {**{key: original[key] for key in
                                      ("job_id", "command", "manifest_sha256", "image_id")},
                                  "returncode": 0, "artifacts": {}}
                        prefix = f'/cache/jobs/{original["job_id"]}'
                        result.update({key: original[key] for key in ("mode", "original_command", "worker_identity")})
                        body = b"transport fixture only; no native executable"
                        artifact = {"sha256": hashlib.sha256(body).hexdigest(), "size": len(body)}
                        if test_mode:
                            result["test_subject"] = original["test_subject"]
                            artifact.update(mode=original["mode"], image_id=original["image_id"],
                                            manifest_sha256=original["manifest_sha256"], target_triple=original["target_triple"],
                                            features=original["test_subject"]["features"], profile={"test": True}, role="test",
                                            target={"name": "brassclaw_reborn_composition", "kind": ["lib"]})
                            name = "deps/composition-fixture"
                        else:
                            artifact["role"] = "product"
                            name = "brassclaw-reborn"
                        result["artifacts"] = {name: artifact,
                            "monty_worker": {**artifact, "role": "monty_worker"},
                            "pgvector.tar.gz": {**artifact, "role": "embedded-pgvector"}}
                        result["runtime_package"] = {"version": 1}
                        from modal_build_worker import worker_command
                        result["companion_command"] = worker_command(original["target_triple"])
                        for filename in result["artifacts"]:
                            remote_files[prefix + "/artifacts/" + filename] = body
                        remote_files[prefix + "/completed.json"] = encoded(result)
                        remote_files[prefix + "/image-provenance.json"] = b"{}"
                        remote_files[prefix + "/cargo.log"] = b"SDK fixture; no Cargo executed\n"
                        def get(**kwargs):
                            gets.append(kwargs)
                            if len(gets) > max(poll_times, int(poll_once)) + 1:
                                raise AssertionError("Terminal result was polled repeatedly")
                            if terminal_error is not None:
                                raise terminal_error
                            if len(gets) <= max(poll_times, int(poll_once)):
                                raise TimeoutError("ordinary empty poll")
                            return result
                        return SimpleNamespace(object_id="fc-test", get=get)
                    return SimpleNamespace(spawn=spawn)
                return decorate

            def run(self, **kwargs):
                return nullcontext()

        failing = {"enabled": fail_download}
        def read_file(path):
            if failing["enabled"] and path.endswith("/cargo.log"):
                raise OSError("collection transport interrupted")
            return [remote_files[path]]
        volume = SimpleNamespace(read_file=read_file)
        sdk = SimpleNamespace(exception=SDK_EXCEPTIONS,
                              App=lambda *a, **kw: App(), enable_output=nullcontext,
                              Volume=SimpleNamespace(from_name=lambda *a, **kw: volume),
                              Image=SimpleNamespace(from_id=lambda value: SimpleNamespace(object_id=value)))
        env = {"BRASSCLAW_CARGO_LOCK": str(self.base / "local.lock"),
               "BRASSCLAW_MODAL_LOCK": str(self.base / "modal.lock"),
               "CARGO_TARGET_DIR": str(self.base / "target")}

        def check_sync_lock(*args):
            result = subprocess.run([sys.executable, "-c",
                                     "from modal_source_sync import modal_lock;\nwith modal_lock(): pass"],
                                    cwd=Path(__file__).parent, capture_output=True, text=True)
            self.assertNotEqual(result.returncode, 0, "sync must hold the same remote lock as submission")

        with patch.dict(os.environ, env), patch.dict(sys.modules, {"modal": sdk}), \
                patch.object(modal_build, "ROOT", self.root), \
                patch.object(modal_build, "records_root", return_value=records), \
                patch.object(modal_build, "rust_version", return_value="1.96.0"), \
                patch.object(modal_build, "sync_source", side_effect=check_sync_lock) as upload, \
                patch.object(modal_build, "record_remote_observation", return_value=observation_ok) as observations, \
                (patch.object(modal_build.time, "monotonic", side_effect=clock_values) if clock_values else nullcontext()), \
                sync.cargo_lock():
            if terminal_error is not None:
                with self.assertRaises(type(terminal_error)):
                    modal_build.run(arguments(cpu_limit=16, jobs=16))
                self.assertEqual(len(gets), 1, "terminal Function result must immediately leave run")
                state_path = records / "jobs" / submitted["job_id"] / "state.json"
                state = json.loads(state_path.read_bytes())
                self.assertEqual(state["state"], "unresolved")
                self.assertNotIn("collection", state)
                self.assertFalse(state_path.with_name("completed.json").exists())
            elif not fail_download:
                options = dict(cpu_limit=16, jobs=16)
                if test_mode:
                    from test_modal_build_worker import test_command
                    options["cargo"] = [*test_command(), "--message-format=json-render-diagnostics"]
                self.assertEqual(modal_build.run(arguments(**options)), 0)
            else:
                with self.assertRaisesRegex(OSError, "collection transport"):
                    modal_build.run(arguments(cpu_limit=16, jobs=16))
                state_path = records / "jobs" / submitted["job_id"] / "state.json"
                state = json.loads(state_path.read_bytes())
                self.assertEqual(state["state"], "collection_pending")
                self.assertEqual(state["remote_state"], "completed")
                self.assertNotIn("collection", state)
                self.assertTrue(state_path.with_name("completed.json").exists())
                failing["enabled"] = False
                modal_build.status(SimpleNamespace(job_id=submitted["job_id"], volume="changed"))
                state = json.loads(state_path.read_bytes())
                self.assertEqual((state["state"], state["collection"]), ("completed", "verified"))
                self.assertEqual(spawns, [submitted["job_id"]])
        if poll_once:
            self.assertEqual(len(gets), 2)
            self.assertEqual(observations.call_count, 1)
        if clock_values:
            self.assertEqual(observations.call_count, 2)
            self.assertEqual(len(spawns), 1)
        if test_mode:
            self.assertEqual(submitted["command"][-1], "--message-format=json")
            self.assertEqual(submitted["original_command"][-1], "--message-format=json-render-diagnostics")
            self.assertEqual(submitted["worker_identity"], modal_build.worker_identity())
            self.assertEqual(submitted["test_subject"]["target_name"], "brassclaw_reborn_composition")
        upload.assert_called_once_with("brassclaw", "brassclaw-build")
        self.assertEqual(resources["cpu"], (8, 16))
        self.assertEqual(resources["memory"], (32768, 32768))
        self.assertEqual((resources["max_containers"], resources["min_containers"]), (1, 0))
        self.assertEqual(resources["timeout"], 5400)
        self.assertEqual(submitted["jobs"], 16)
        self.assertEqual(submitted["lock_scope"], "modal")
        self.assertEqual(submitted["manifest_sha256"], __import__("hashlib").sha256(manifest_bytes).hexdigest())


class CollectionBoundaryTests(unittest.TestCase):
    """Real temp-file custody with synthetic transport; no compiler/target execution."""

    def setUp(self):
        disk = patch.object(modal_build.shutil, "disk_usage", return_value=SimpleNamespace(total=100 * 1024**3, used=10 * 1024**3, free=90 * 1024**3))
        disk.start()
        self.addCleanup(disk.stop)
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name).resolve()
        self.original = {"job_id": "736e8ba8-ad53-4d53-9011-c1c9b67083fe",
                         "command": ["cargo", "build", "--locked"], "manifest_sha256": "a" * 64,
                         "image_id": "im-fixture"}
        self.body = b"fixture bytes are not a genuine native artifact"
        self.result = {**self.original, "returncode": 0, "artifacts": {"brassclaw-reborn": {
            "sha256": hashlib.sha256(self.body).hexdigest(), "size": len(self.body)}}}
        self.files = {"completed.json": encoded(self.result), "image-provenance.json": b"{}",
                      "cargo.log": b"fixture stdout log", "brassclaw-reborn": self.body}
        self.volume = SimpleNamespace(read_file=lambda path: [self.files[path.rsplit("/", 1)[-1]]])

    def test_companion_network_policy_and_exact_legacy_collection_boundary(self):
        # Transport/file boundary only; no Cargo, target execution or new receipt approval.
        current = modal_build.worker_identity()
        legacy = modal_build.LEGACY_COMPANION_WORKER_IDENTITY
        unknown = {**legacy, "modal_build_worker.py": "0" * 64}
        command = ["cargo", "build", "--locked", "--frozen", "-p", "brassclaw_reborn_cli",
                   "--bin", "brassclaw-reborn", "--target", "aarch64-apple-darwin"]
        from modal_build_worker import worker_command
        baseline = worker_command("aarch64-apple-darwin")
        propagated = [*baseline[:3], "--frozen", *baseline[3:]]
        cases = ((current, current, propagated, True),
                 (current, current, baseline, False),
                 (modal_build.PRE_OBSERVATION_WORKER_IDENTITY, modal_build.PRE_OBSERVATION_WORKER_IDENTITY, propagated, True),
                 (modal_build.PRE_OBSERVATION_WORKER_IDENTITY, modal_build.PRE_OBSERVATION_WORKER_IDENTITY, baseline, False),
                 (legacy, legacy, baseline, True),
                 (legacy, legacy, propagated, False),
                 (unknown, unknown, baseline, False),
                 (unknown, unknown, propagated, False),
                 (legacy, current, baseline, False))
        for index, (original_identity, reported_identity, companion, allowed) in enumerate(cases):
            with self.subTest(index=index):
                destination = self.directory / str(index)
                destination.mkdir()
                original = {**self.original, "command": command, "original_command": command,
                            "runtime_package": 1, "mode": modal_build.APPLE_BUILD_MODE,
                            "target_triple": "aarch64-apple-darwin", "worker_identity": original_identity}
                artifact = {"sha256": hashlib.sha256(self.body).hexdigest(), "size": len(self.body)}
                artifacts = {name: {**artifact, "role": role} for name, role in (
                    ("brassclaw-reborn", "product"), ("monty_worker", "monty_worker"),
                    ("pgvector.tar.gz", "embedded-pgvector"))}
                result = {**original, "returncode": 0, "artifacts": artifacts,
                          "runtime_package": {"version": 1}, "companion_command": companion,
                          "worker_identity": reported_identity}
                retained = encoded(result)
                def read_file(path):
                    name = path.rsplit("/", 1)[-1]
                    return [retained if name == "completed.json" else b"{}" if name == "image-provenance.json"
                            else b"recorded log" if name == "cargo.log" else self.body]
                volume = SimpleNamespace(read_file=read_file)
                if allowed:
                    modal_build.collect_result(volume, destination, original, result)
                    self.assertEqual((destination / "completed.json").read_bytes(), retained)
                    for name in artifacts:
                        self.assertEqual((destination / name).read_bytes(), self.body)
                    self.assertFalse((destination / "native-tests-accepted.json").exists())
                else:
                    with self.assertRaises(ValueError):
                        modal_build.collect_result(volume, destination, original, result)
                    self.assertEqual(list(destination.iterdir()), [])

    def test_known_legacy_collection_identity_cannot_activate_new_worker(self):
        # Historical collection compatibility does not authorize fresh execution.
        legacy = modal_build.LEGACY_COMPANION_WORKER_IDENTITY
        image = {"image_id": "im-legacy", "worker_identity": legacy,
                 "supported_modes": [modal_build.APPLE_BUILD_MODE]}
        record = {"active": True, "image_id": "im-legacy", "mode": modal_build.APPLE_BUILD_MODE}
        (self.directory / "image-apple.json").write_bytes(encoded(image))
        (self.directory / "activation-apple.json").write_bytes(encoded(record))
        with patch.object(modal_build, "records_root", return_value=self.directory):
            with self.assertRaisesRegex(ValueError, "worker protocol"):
                modal_build.require_activation("apple", modal_build.APPLE_BUILD_MODE)

    def status_fixture(self, state_name="unresolved", call_error=None):
        directory = self.directory / "jobs" / self.original["job_id"]
        directory.mkdir(parents=True)
        original = {**self.original, "volume": "original-volume", "environment": "brassclaw"}
        state = {"state": state_name, "job_id": original["job_id"]}  # Spawn answer/handle lost.
        if call_error is not None:
            state["function_call_id"] = "fc-original"
        (directory / "state.json").write_bytes(encoded(state))
        (directory / "request.json").write_bytes(encoded(original))
        reads, selected = [], []
        def read_file(path):
            self.assertTrue(path.startswith(f'/cache/jobs/{original["job_id"]}/'))
            reads.append(path)
            name = path.rsplit("/", 1)[-1]
            if name not in self.files:
                raise FileNotFoundError(path)
            if isinstance(self.files[name], Exception):
                raise self.files[name]
            return [self.files[name]]
        def from_name(name, **kwargs):
            selected.append((name, kwargs))
            return SimpleNamespace(read_file=read_file)
        # Without call_error there is no FunctionCall/App/spawn surface:
        # handleless recovery uses only the original durable Volume snapshots.
        sdk = SimpleNamespace(Volume=SimpleNamespace(from_name=from_name), exception=SDK_EXCEPTIONS)
        if call_error is not None:
            def get(**kwargs):
                raise call_error
            sdk.FunctionCall = SimpleNamespace(from_id=lambda value: SimpleNamespace(get=get))
        def invoke():
            with patch.dict(sys.modules, {"modal": sdk}), \
                    patch.object(modal_build, "records_root", return_value=self.directory), \
                    patch.object(modal_build, "modal_lock", return_value=nullcontext()):
                modal_build.status(SimpleNamespace(job_id=original["job_id"], volume="wrong-current-volume"))
        return directory, state, reads, selected, invoke

    def assert_terminal_receipt_recovery(self, error):
        directory, state, reads, selected, invoke = self.status_fixture("running", call_error=error)
        invoke()
        recovered = json.loads((directory / "state.json").read_bytes())
        self.assertEqual((recovered["state"], recovered["collection"]), ("completed", "verified"))
        self.assertEqual((directory / "brassclaw-reborn").read_bytes(), self.body)
        observed = json.loads((directory / "terminal.json").read_bytes())
        self.assertEqual(observed["remote_result_exception"], type(error).__name__)

    def test_expired_result_after_lost_ack_recovers_original_worker_receipt(self):
        directory, state, reads, selected, invoke = self.status_fixture("running", call_error=SDKOutputExpiredError("ACK lost, SDK output expired"))
        self.assertNotIn("remote_state", state)
        self.assertFalse((directory / "completed.json").exists())
        invoke()
        recovered = json.loads((directory / "state.json").read_bytes())
        self.assertEqual((recovered["state"], recovered["collection"]), ("completed", "verified"))
        self.assertNotIn("reason", recovered)
        self.assertEqual((directory / "brassclaw-reborn").read_bytes(), self.body)
        self.assertFalse((directory / "terminal.json").exists())

    def test_expired_result_missing_receipt_stays_unresolved_without_failed_compile_claim(self):
        directory, state, reads, selected, invoke = self.status_fixture("running", call_error=SDKOutputExpiredError("expired"))
        del self.files["completed.json"]
        invoke()
        recovered = json.loads((directory / "state.json").read_bytes())
        self.assertEqual(recovered["state"], "unresolved")
        self.assertNotIn("collection", recovered)
        self.assertNotIn("returncode", recovered)
        self.assertFalse((directory / "terminal.json").exists())
        self.assertFalse((directory / "completed.json").exists())
        self.assertFalse((directory / "brassclaw-reborn").exists())

    def test_expired_result_volume_failure_stays_unresolved_and_retries_original_receipt(self):
        directory, state, reads, selected, invoke = self.status_fixture("running", call_error=SDKOutputExpiredError("expired"))
        self.files["completed.json"] = SDKRemoteError("Volume unavailable after expiry")
        with self.assertRaisesRegex(SDKRemoteError, "Volume unavailable"):
            invoke()
        recovered = json.loads((directory / "state.json").read_bytes())
        self.assertEqual(recovered["state"], "unresolved")
        self.assertNotIn("collection", recovered)
        self.assertNotIn("returncode", recovered)
        self.assertFalse((directory / "terminal.json").exists())
        self.files["completed.json"] = encoded(self.result)
        invoke()
        recovered = json.loads((directory / "state.json").read_bytes())
        self.assertEqual((recovered["state"], recovered["collection"]), ("completed", "verified"))
        self.assertEqual((directory / "brassclaw-reborn").read_bytes(), self.body)

    def test_terminal_sdk_timeout_recovers_successful_worker_receipt(self):
        self.assertTrue(issubclass(SDKFunctionTimeoutError, SDKTimeoutError))
        self.assertFalse(issubclass(SDKFunctionTimeoutError, TimeoutError))
        self.assert_terminal_receipt_recovery(SDKFunctionTimeoutError("terminal SDK timeout"))

    def test_terminal_remote_error_recovers_successful_worker_receipt(self):
        self.assert_terminal_receipt_recovery(SDKRemoteError("return failed after durable completion"))

    def test_builtin_poll_timeout_leaves_status_running_without_claiming_terminal(self):
        directory, state, reads, selected, invoke = self.status_fixture("running", call_error=TimeoutError("poll"))
        invoke()
        self.assertEqual(json.loads((directory / "state.json").read_bytes()), state)
        self.assertEqual(reads, [])
        self.assertFalse((directory / "terminal.json").exists())

    def test_terminal_sdk_error_without_worker_receipt_stays_unresolved_and_blocks_replay(self):
        directory, state, reads, selected, invoke = self.status_fixture("running", call_error=SDKFunctionTimeoutError("terminal"))
        del self.files["completed.json"]
        invoke()
        recovered = json.loads((directory / "state.json").read_bytes())
        self.assertEqual(recovered["state"], "unresolved")
        # Discover the actual persisted fixture state through the same owner as
        # admission, rather than simulating a lock or a terminal classification.
        target = self.directory / "target"
        target.mkdir(exist_ok=True)
        (target / "modal-build").symlink_to(self.directory, target_is_directory=True)
        with patch.dict(os.environ, {"CARGO_TARGET_DIR": str(target)}):
            with self.assertRaisesRegex(RuntimeError, "Unsettled remote build"):
                sync.assert_remote_settled()
        self.assertNotIn("collection", recovered)
        self.assertFalse((directory / "completed.json").exists())
        self.assertFalse((directory / "brassclaw-reborn").exists())

    def test_terminal_result_with_volume_transport_error_stays_unconfirmed_then_recovers(self):
        directory, state, reads, selected, invoke = self.status_fixture("running", call_error=SDKRemoteError("terminal Function result"))
        self.files["completed.json"] = SDKRemoteError("Volume transport unavailable")
        with self.assertRaisesRegex(SDKRemoteError, "Volume transport"):
            invoke()
        self.assertEqual(json.loads((directory / "state.json").read_bytes()), state)
        self.assertFalse((directory / "brassclaw-reborn").exists())
        # Keep the terminal Function result but restore its original durable data.
        self.files["completed.json"] = encoded(self.result)
        invoke()
        recovered = json.loads((directory / "state.json").read_bytes())
        self.assertEqual((recovered["state"], recovered["collection"]), ("completed", "verified"))

    def test_lost_spawn_handle_recovers_from_original_durable_job_receipt(self):
        directory, state, reads, selected, invoke = self.status_fixture("submitting")
        invoke()
        recovered = json.loads((directory / "state.json").read_bytes())
        self.assertEqual((recovered["state"], recovered["collection"]), ("completed", "verified"))
        self.assertEqual((directory / "brassclaw-reborn").read_bytes(), self.body)
        self.assertEqual(selected, [("original-volume", {"environment_name": "brassclaw"})])
        self.assertFalse((directory / "terminal.json").exists())

    def test_missing_or_transport_failed_receipt_without_handle_stays_unconfirmed(self):
        directory, state, reads, selected, invoke = self.status_fixture()
        for error in (FileNotFoundError("receipt absent"), OSError("Volume transport unavailable")):
            self.files["completed.json"] = error
            with self.subTest(error=error), self.assertRaises(type(error)):
                invoke()
            self.assertEqual(json.loads((directory / "state.json").read_bytes()), state)
            self.assertFalse((directory / "completed.json").exists())
            self.assertFalse((directory / "terminal.json").exists())
            self.assertFalse((directory / "brassclaw-reborn").exists())

    def test_repeated_status_reuses_verified_bytes_preserves_conflict_and_recovers_missing_copy(self):
        directory, state, reads, selected, invoke = self.status_fixture()
        invoke()
        binary = directory / "brassclaw-reborn"
        original_stat = binary.stat()
        artifact_path = f'/cache/jobs/{self.original["job_id"]}/artifacts/brassclaw-reborn'
        self.assertEqual(reads.count(artifact_path), 1)
        invoke()
        self.assertEqual(reads.count(artifact_path), 1, "verified bytes must not be downloaded again")
        self.assertEqual((binary.stat().st_ino, binary.stat().st_mtime_ns),
                         (original_stat.st_ino, original_stat.st_mtime_ns))
        # Same-size corruption must trigger a hash check, not just size reuse.
        binary.chmod(0o600)
        binary.write_bytes(b"x" * len(self.body))
        with self.assertRaisesRegex(FileExistsError, "Artifact conflict"):
            invoke()
        self.assertEqual(reads.count(artifact_path), 1)
        self.assertEqual(binary.read_bytes(), b"x" * len(self.body))
        binary.unlink()  # Explicit operator/test repair, never automatic overwrite.
        invoke()
        self.assertEqual(reads.count(artifact_path), 2)
        self.assertEqual(binary.read_bytes(), self.body)

    def test_symlink_conflict_is_preserved_without_following_its_target(self):
        directory, state, reads, selected, invoke = self.status_fixture()
        outside = self.directory / "outside-original-bytes"
        outside.write_bytes(self.body)
        binary = directory / "brassclaw-reborn"
        binary.symlink_to(outside)
        with self.assertRaisesRegex(FileExistsError, "Artifact conflict"):
            invoke()
        self.assertTrue(binary.is_symlink())
        self.assertEqual(outside.read_bytes(), self.body)
        self.assertEqual(sum(path.endswith("/artifacts/brassclaw-reborn") for path in reads), 0)

    def test_verified_atomic_copy_preserves_old_bytes_on_transfer_or_hash_failure(self):
        destination = self.directory / "brassclaw-reborn"
        destination.write_bytes(b"old verified copy")
        self.files["brassclaw-reborn"] = b"corrupt transfer"
        with self.assertRaisesRegex(FileExistsError, "Artifact conflict"):
            modal_build.collect_result(self.volume, self.directory, self.original, self.result)
        self.assertEqual(destination.read_bytes(), b"old verified copy")
        destination.unlink()
        with self.assertRaisesRegex(ValueError, "checksum/size"):
            modal_build.collect_result(self.volume, self.directory, self.original, self.result)
        self.assertFalse(destination.exists())
        self.assertEqual(list(self.directory.glob(".download-*")), [])
        self.files["brassclaw-reborn"] = self.body
        modal_build.collect_result(self.volume, self.directory, self.original, self.result)
        self.assertEqual(destination.read_bytes(), self.body)
        self.assertEqual(destination.stat().st_mode & 0o777, 0o500)
        self.assertEqual((self.directory / "cargo.log").read_bytes(), b"fixture stdout log")

    def test_retained_job_or_original_identity_mismatch_rejects_before_publish(self):
        wrong = {**self.result, "image_id": "im-other"}
        with self.assertRaisesRegex(ValueError, "retained original"):
            modal_build.collect_result(self.volume, self.directory, self.original, wrong)
        self.assertFalse((self.directory / "brassclaw-reborn").exists())

    def test_original_product_activation_never_qualifies_new_test_mode(self):
        image = {"image_id": "im-product", "worker_identity": modal_build.worker_identity(),
                 "supported_modes": [modal_build.APPLE_BUILD_MODE, modal_build.APPLE_TEST_MODE]}
        (self.directory / "image-apple.json").write_bytes(encoded(image))
        (self.directory / "activation-apple.json").write_bytes(encoded({
            "active": True, "image_id": image["image_id"], "mode": modal_build.APPLE_BUILD_MODE}))
        # Inspect only this fixture. A real user's active test mode is unrelated.
        with patch.object(modal_build, "records_root", return_value=self.directory):
            with self.assertRaisesRegex(ValueError, "DEACTIVATED"):
                modal_build.require_activation("apple", modal_build.APPLE_TEST_MODE)

    def test_volume_remote_error_does_not_reclassify_completed_job_as_terminal_failure(self):
        class TransportRemoteError(Exception):
            pass
        directory = self.directory / "jobs" / self.original["job_id"]
        directory.mkdir(parents=True)
        original = {**self.original, "volume": "original-volume", "environment": "brassclaw"}
        state = {"state": "collection_pending", "remote_state": "completed", "job_id": original["job_id"],
                 "function_call_id": "fc-original"}
        (directory / "state.json").write_bytes(encoded(state))
        (directory / "request.json").write_bytes(encoded(original))
        def read_file(path):
            raise TransportRemoteError("Volume unavailable; not a FunctionCall result")
        sdk = SimpleNamespace(Volume=SimpleNamespace(from_name=lambda *a, **kw: SimpleNamespace(read_file=read_file)),
                              exception=SimpleNamespace(RemoteError=TransportRemoteError, FunctionTimeoutError=TimeoutError))
        with patch.dict(sys.modules, {"modal": sdk}), \
                patch.object(modal_build, "records_root", return_value=self.directory), \
                patch.object(modal_build, "modal_lock", return_value=nullcontext()):
            with self.assertRaises(TransportRemoteError):
                modal_build.status(SimpleNamespace(job_id=original["job_id"]))
        self.assertEqual(json.loads((directory / "state.json").read_bytes()), state)
        self.assertFalse((directory / "terminal.json").exists())

    def test_legacy_product_activation_keeps_only_original_product_scope(self):
        image = {"image_id": "im-original-product"}
        record = {"active": True, "image_id": image["image_id"], "job_id": self.original["job_id"]}
        (self.directory / "image-apple.json").write_bytes(encoded(image))
        (self.directory / "activation-apple.json").write_bytes(encoded(record))
        with patch.object(modal_build, "records_root", return_value=self.directory):
            with self.assertRaisesRegex(ValueError, "DEACTIVATED"):
                modal_build.require_activation("apple", modal_build.APPLE_BUILD_MODE)
            self.assertEqual(json.loads((self.directory / "activation-apple.json").read_bytes()), record)
            with self.assertRaisesRegex(ValueError, "DEACTIVATED"):
                modal_build.require_activation("apple", modal_build.APPLE_TEST_MODE)

    def test_old_image_and_unsupported_modes_reject_before_sdk_import_or_sync(self):
        from test_modal_build_worker import test_command
        image = self.directory / "image-apple.json"
        image.write_text(json.dumps({"rust_version": modal_build.compiler_version("apple"),
                                      "environment": "brassclaw", "image_id": "im-old-product"}))
        with patch.object(modal_build, "records_root", return_value=self.directory), \
                patch.dict(os.environ, {"CARGO_TARGET_DIR": str(self.directory / "isolated-target")}), \
                patch.dict(sys.modules, {"modal": None}), patch.object(modal_build, "sync_source") as upload:
            with self.assertRaisesRegex(ValueError, "exact worker/image"):
                modal_build.run(arguments(cargo=[*test_command(), "--features=test-support"]))
            for flags in (["--doc"], ["--profile=release"], ["--", "filter"], ["--test=other"]):
                with self.subTest(flags=flags), self.assertRaises(ValueError):
                    modal_build.run(arguments(cargo=[*test_command(), *flags]))
            upload.assert_not_called()



class StoppedReconciliationTests(unittest.TestCase):
    """Controller custody only; synthetic provider replies never qualify Cargo."""

    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve() / "modal-build"
        self.job = "736e8ba8-ad53-4d53-9011-c1c9b67083fe"
        self.directory = self.root / "jobs" / self.job
        self.directory.mkdir(parents=True)
        self.original = {"job_id": self.job, "image_id": "im-original", "volume": "original-volume",
                         "environment": "brassclaw", "command": ["cargo", "build", "--locked"],
                         "manifest_sha256": hashlib.sha256(b"{}").hexdigest()}
        self.state = {"job_id": self.job, "environment": "brassclaw", "app_id": "ap-original",
                      "function_call_id": "fc-original", "state": "unresolved"}
        self.app = {"app_id": "ap-original", "state": "stopped", "tasks": "0", "stopped_at": "2026-12-03 16:27:55+01:00"}
        self.files = {"request.json": encoded(self.original)}
        for name, value in (("state.json", self.state), ("request.json", self.original), ("source.json", {})):
            (self.directory / name).write_bytes(encoded(value))

    def invoke(self, apps=None, containers=None, provider_error=None):
        def execute(command, **kwargs):
            self.assertTrue(kwargs["check"])
            self.assertEqual(kwargs["timeout"], modal_build.REMOTE_INSPECTION_TIMEOUT_SECS)
            if provider_error is not None:
                raise provider_error
            if command[3:5] == ["app", "list"]:
                self.assertEqual(command[5:], ["--env", "brassclaw", "--json", "--limit", "0"])
                return SimpleNamespace(stdout=json.dumps([self.app] if apps is None else apps))
            self.assertEqual(command[3:], ["container", "list", "--app-id", "ap-original", "--env", "brassclaw", "--json"])
            return SimpleNamespace(stdout=json.dumps([] if containers is None else containers))
        def read_file(path):
            self.assertTrue(path.startswith(f"/cache/jobs/{self.job}/"))
            name = path.rsplit("/", 1)[-1]
            if name not in self.files:
                raise FileNotFoundError(path)
            if isinstance(self.files[name], Exception):
                raise self.files[name]
            return [self.files[name]]
        def from_name(name, **kwargs):
            self.assertEqual((name, kwargs), ("original-volume", {"environment_name": "brassclaw"}))
            return SimpleNamespace(read_file=read_file)
        sdk = SimpleNamespace(Volume=SimpleNamespace(from_name=from_name))
        with patch.dict(sys.modules, {"modal": sdk}), patch.object(modal_build, "records_root", return_value=self.root), \
                patch.object(modal_build, "modal_lock", return_value=nullcontext()) as lock, \
                patch.object(modal_build.subprocess, "run", side_effect=execute), redirect_stdout(io.StringIO()):
            modal_build.main(["reconcile-stopped", self.job])
        lock.assert_called_once_with()

    def assert_unresolved(self):
        self.assertEqual(json.loads((self.directory / "state.json").read_bytes()), self.state)
        self.assertFalse((self.directory / "provider-stopped.json").exists())

    def test_confirmed_stop_settles_controller_without_inventing_compiler_result(self):
        with patch.dict(os.environ, {"CARGO_TARGET_DIR": str(self.root.parent)}):
            with self.assertRaisesRegex(RuntimeError, "Unsettled"):
                sync.assert_remote_settled()
        self.invoke()
        result = json.loads((self.directory / "state.json").read_bytes())
        self.assertEqual((result["state"], result["compilation_outcome"], result["terminal_disposition"]),
                         ("failed", "unknown", "provider_stopped"))
        self.assertNotIn("returncode", result)
        self.assertNotIn("collection", result)
        self.assertFalse((self.directory / "completed.json").exists())
        self.assertEqual(json.loads((self.directory / "request.json").read_bytes()), self.original)
        proof = json.loads((self.directory / "provider-stopped.json").read_bytes())
        self.assertEqual((proof["provider"], proof["observation"]["containers"], proof["worker_completion"]), (self.app, [], "missing"))
        with patch.dict(os.environ, {"CARGO_TARGET_DIR": str(self.root.parent)}):
            sync.assert_remote_settled()
        self.invoke()  # Read-only provider verification makes repetition safe.

    def test_missing_ambiguous_live_or_nonzero_task_app_cannot_settle(self):
        for apps in ([], [self.app, self.app], [{**self.app, "state": "deployed"}],
                     [{**self.app, "tasks": "1"}], [{**self.app, "tasks": False}],
                     [{**self.app, "stopped_at": None}], [{**self.app, "app_id": "ap-foreign"}]):
            with self.subTest(apps=apps), self.assertRaises(ValueError):
                self.invoke(apps=apps)
            self.assert_unresolved()

    def test_provider_and_volume_errors_never_settle(self):
        for error in (TimeoutError("provider"), subprocess.CalledProcessError(1, ["modal"])):
            with self.subTest(error=error), self.assertRaises(type(error)):
                self.invoke(provider_error=error)
            self.assert_unresolved()
        for error in (OSError("volume transport"), SDKRemoteError("volume")):
            self.files["completed.json"] = error
            with self.subTest(error=error), self.assertRaises(type(error)):
                self.invoke()
            self.assert_unresolved()

    def test_remaining_container_never_executes_or_settles(self):
        with self.assertRaises(ValueError):
            self.invoke(containers=[{"container_id": "ta-original", "app_id": "ap-original"}])
        self.assert_unresolved()

    def test_wrong_local_or_worker_identity_rejects_without_state_change(self):
        for name, value in (("source.json", b'{"changed":true}'), ("request.json", encoded({**self.original, "job_id": "wrong"}))):
            path = self.directory / name
            prior = path.read_bytes()
            path.write_bytes(value)
            with self.subTest(name=name), self.assertRaises(ValueError):
                self.invoke()
            self.assert_unresolved()
            path.write_bytes(prior)
        self.files["request.json"] = encoded({**self.original, "image_id": "im-foreign"})
        with self.assertRaises(ValueError):
            self.invoke()
        self.assert_unresolved()

    def test_missing_or_malformed_worker_receipt_cannot_be_mistaken_for_missing_completion(self):
        del self.files["request.json"]
        with self.assertRaises(FileNotFoundError):
            self.invoke()
        self.assert_unresolved()
        self.files["request.json"] = encoded(self.original)
        self.files["completed.json"] = b"not JSON"
        with self.assertRaises(ValueError):
            self.invoke()
        self.assert_unresolved()

    def test_existing_completion_is_collected_by_the_original_verifier(self):
        body = b"synthetic transport fixture, not a qualified executable"
        result = {**self.original, "returncode": 0, "artifacts": {
            "brassclaw-reborn": {"sha256": hashlib.sha256(body).hexdigest(), "size": len(body)}}}
        self.files.update({"completed.json": encoded(result), "brassclaw-reborn": body,
                           "image-provenance.json": b"{}", "cargo.log": b"fixture log"})
        with patch.object(modal_build.shutil, "disk_usage", return_value=SimpleNamespace(total=100 * 1024**3, used=10 * 1024**3, free=90 * 1024**3)):
            self.invoke()
        state = json.loads((self.directory / "state.json").read_bytes())
        self.assertEqual((state["state"], state["collection"], state["returncode"]), ("completed", "verified", 0))
        self.assertEqual((self.directory / "brassclaw-reborn").read_bytes(), body)
        self.assertFalse((self.directory / "provider-stopped.json").exists())

    def test_missing_completion_cannot_downgrade_existing_success(self):
        (self.directory / "completed.json").write_bytes(b"{}")
        with self.assertRaisesRegex(ValueError, "contradicts"):
            self.invoke()
        self.assert_unresolved()


class DownloadDiskBoundaryTests(unittest.TestCase):
    def test_low_space_rejects_before_download_or_publication(self):
        with tempfile.TemporaryDirectory() as temporary:
            destination = Path(temporary).resolve() / "artifact"
            volume = SimpleNamespace(read_file=lambda _: self.fail("No transfer is allowed below the existing disk floor"))
            with patch.object(modal_build.shutil, "disk_usage", return_value=SimpleNamespace(total=100 * 1024**3, used=90 * 1024**3, free=10 * 1024**3)):
                with self.assertRaisesRegex(RuntimeError, "Insufficient artifact volume"):
                    modal_build.atomic_download(volume, "/artifact", destination, {"size": 1, "sha256": "a" * 64})
            self.assertEqual(list(destination.parent.iterdir()), [])


class TestSubjectPreflightTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.repository = Path(self.temporary.name).resolve()
        self.package = self.repository / "crates/brassclaw_reborn_composition"
        (self.package / "src").mkdir(parents=True)
        (self.package / "src/lib.rs").write_text("// Input to a manifest parser test.\n")
        self.manifest = self.package / "Cargo.toml"
        self.manifest.write_text('''[package]
name="brassclaw_reborn_composition"
version="0.1.0"
[features]
default=["postgres"]
postgres=[]
test-support=[]
[dev-dependencies]
self_alias={package="brassclaw_reborn_composition",path=".",features=["test-support"]}
''')
        self.command = ["cargo", "test", "--locked", "-p", "brassclaw_reborn_composition",
                        "--lib", "--no-run", "--target", "aarch64-apple-darwin"]

    def test_self_dev_feature_must_be_declared_including_renamed_dependency(self):
        with self.assertRaisesRegex(ValueError, "--features=test-support"):
            modal_build.require_explicit_test_subject(self.repository, self.command)
        subject = modal_build.require_explicit_test_subject(
            self.repository, [*self.command, "--features=test-support"])
        self.assertEqual(subject["features"], ["default", "postgres", "test-support"])

    def test_self_dev_default_features_still_apply_to_no_default_features_request(self):
        command = [*self.command, "--no-default-features", "--features=test-support"]
        with self.assertRaisesRegex(ValueError, "--features=default"):
            modal_build.require_explicit_test_subject(self.repository, command)
        subject = modal_build.require_explicit_test_subject(self.repository, [*command, "--features=default"])
        self.assertEqual(subject["features"], ["default", "postgres", "test-support"])
        self.manifest.write_text(self.manifest.read_text().replace(
            'path=".",features=', 'path=".",default-features=false,features='))
        subject = modal_build.require_explicit_test_subject(self.repository, command)
        self.assertEqual(subject["features"], ["test-support"])

    def test_all_features_and_absent_self_dependency_do_not_invent_requirements(self):
        subject = modal_build.require_explicit_test_subject(self.repository, [*self.command, "--all-features"])
        self.assertEqual(subject["features"], ["default", "postgres", "test-support"])
        self.manifest.write_text(self.manifest.read_text().split("[dev-dependencies]")[0])
        subject = modal_build.require_explicit_test_subject(self.repository, self.command)
        self.assertEqual(subject["features"], ["default", "postgres"])

    def test_actual_composition_manifest_refuses_original_failed_declaration(self):
        with self.assertRaisesRegex(ValueError, "--features=test-support"):
            modal_build.require_explicit_test_subject(sync.ROOT, [*self.command, "--features=postgres,skills-db"])
        subject = modal_build.require_explicit_test_subject(
            sync.ROOT, [*self.command, "--features=postgres,skills-db,test-support"])
        self.assertIn("test-support", subject["contract"]["features"])


class NativeSelectionTests(unittest.TestCase):
    def test_missing_duplicate_and_invalid_timeout_cannot_qualify(self):
        for tests, timeout in (([], 10), (["case", "case"], 10), (["case"], None), (["case"], float("inf"))):
            with self.subTest(tests=tests), self.assertRaises(ValueError):
                modal_build.validate_native_selection(SimpleNamespace(tests=tests, test_timeout_secs=timeout))

    def test_zero_or_ignored_cases_leave_no_native_approval(self):
        # Synthetic subprocess boundary only; not a cross-build/native receipt.
        for summary in ("0 passed; 0 failed; 0 ignored;", "0 passed; 0 failed; 1 ignored;"):
            with self.subTest(summary=summary), tempfile.TemporaryDirectory() as temporary:
                directory = Path(temporary).resolve()
                (directory / "deps").mkdir()
                body = b"boundary fixture only"
                artifacts = {}
                for name, role in (("deps/harness", "test"), ("monty_worker", "monty_worker")):
                    (directory / name).write_bytes(body)
                    artifacts[name] = {"sha256": hashlib.sha256(body).hexdigest(), "size": len(body), "role": role}
                (directory / "source.json").write_text('{}')
                receipt = {"returncode": 0, "runtime_package": {"version": 1}, "artifacts": artifacts}
                def execute(command, **kwargs):
                    if "--list" in command:
                        return SimpleNamespace(stdout="case: test\n", returncode=0)
                    kwargs["stdout"].write("test result: ok. " + summary + "\n")
                    return SimpleNamespace(wait=lambda **kwargs: 0, poll=lambda: 0)
                with patch.object(modal_build, "verify_source"), patch.object(sync, "cargo_lock", return_value=nullcontext()), \
                        patch.object(modal_build.subprocess, "run", side_effect=execute), \
                        patch.object(modal_build.subprocess, "Popen", side_effect=execute):
                    with self.assertRaisesRegex(ValueError, "failed/was ignored"):
                        modal_build.accept_native_tests(SimpleNamespace(tests=["case"], test_timeout_secs=10), directory, receipt)
                self.assertFalse((directory / "native-tests-accepted.json").exists())

    def test_common_entry_delegates_exact_cargo_arguments_without_local_lock_or_cloud_probe(self):
        command = ["cargo", "test", "--locked", "-p", "brassclaw_reborn_composition", "--lib", "--no-run",
                   "--features", "skills-db,brassclaw_pg/test-support", "--target", "aarch64-apple-darwin"]
        with patch.object(sys, "argv", ["local_build.py", "--host", "modal", "--platform", "apple", "--confirmed-modal", "--", *command]), \
                patch.object(modal_build, "main") as remote, patch.object(local_build, "cargo_lock") as native:
            local_build.main()
        self.assertEqual(remote.call_args.args[0], ["--platform", "apple", "run", "--confirmed-modal", "--", *command])
        native.assert_not_called()



class ModalMountBoundaryTests(unittest.TestCase):
    def test_sdk_mount_is_canonical_before_evidence_and_worker(self):
        # Execute the actual serialized entry point without SDK/cloud/Cargo.
        tree = ast.parse(Path(modal_build.__file__).read_text())
        function = next(node for node in ast.walk(tree)
                        if isinstance(node, ast.FunctionDef) and node.name == "compile_source")
        function.decorator_list = []
        module = ast.fix_missing_locations(ast.Module(body=[function], type_ignores=[]))
        for symlink in (False, True):
            with self.subTest(symlink=symlink), tempfile.TemporaryDirectory() as tmp:
                storage = Path(tmp) / "canonical-volume"
                storage.mkdir()
                mount = Path(tmp) / "build"
                if symlink:
                    mount.symlink_to(storage, target_is_directory=True)
                else:
                    mount = storage
                calls = []
                commits = []
                volume = SimpleNamespace(commit=lambda: commits.append(True))
                def worker(root, original, commit, **kwargs):
                    calls.append(root)
                    self.assertIs(commit, volume.commit)
                    return {"observed_root": str(root)}
                def redirected_path(value):
                    return mount if value == "/build" else type(storage)(value)
                namespace = {"volume": volume}
                exec(compile(module, modal_build.__file__, "exec"), namespace)
                original = {"job_id": "d8a42e90-223e-4a96-94fa-268ead97433a"}
                with patch.dict(sys.modules, {"modal_build_worker": SimpleNamespace(run_build=worker)}), \
                        patch("pathlib.Path", side_effect=redirected_path), \
                        patch.object(sys, "path", list(sys.path)), \
                        patch.object(modal_build.shutil, "disk_usage", return_value=SimpleNamespace(
                            total=100 * 1024**3, used=10 * 1024**3, free=90 * 1024**3)) as disk:
                    result = namespace["compile_source"](original)
                self.assertEqual(calls, [storage.resolve(strict=True)])
                self.assertEqual(result, {"observed_root": str(storage.resolve(strict=True))})
                self.assertEqual(disk.call_args_list[0].args, (storage.resolve(strict=True),))
                self.assertTrue((storage / "cache/jobs" / original["job_id"] / "image-provenance.json").is_file())
                self.assertEqual(commits, [True])

if __name__ == "__main__":
    unittest.main()
