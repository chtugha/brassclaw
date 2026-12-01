"""Real child-process/file custody tests; no PG or component qualification.

Run with `python -m unittest discover -s tests/e2e -p test_gateway_process.py`.
"""

import asyncio
import os
from pathlib import Path
import sys
import unittest

import gateway_process
from gateway_process import (
    GatewayTestDirectory, gateway_diagnostics, gateway_log_paths, start_gateway, stop_gateway, wait_gateway_ready,
)


class GatewayProcessTests(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        self.directory = GatewayTestDirectory(prefix="brassclaw-gateway-process-case-")
        self.root = Path(self.directory.name)
        self.env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": str(self.root),
                    "GATEWAY_HOST": "127.0.0.1", "BRASSCLAW_REBORN_WEBUI_TOKEN": "test-gateway-fixture-token"}
        self.process = None

    async def asyncTearDown(self):
        # The release file lets a deliberately signal-resistant test child exit
        # normally even if an assertion fails; no kill supplies acceptance.
        if self.root.exists():
            (self.root / "release").touch()
        if self.process is not None:
            await stop_gateway(self.process)
        self.directory.cleanup()

    async def launch(self, body):
        program = self.root / "child.py"
        program.write_text(f"#!{sys.executable}\n" + body)
        program.chmod(0o755)
        self.process = await start_gateway(str(program), self.env, 12345)
        return self.process

    async def wait_for_marker(self):
        async with asyncio.timeout(5):
            while not (self.root / "ready").exists():
                await asyncio.sleep(0.01)

    async def test_unread_product_output_cannot_block_and_complete_logs_survive(self):
        process = await self.launch(
            "import sys, os\nfrom pathlib import Path\n"
            "assert Path.cwd() == Path(os.environ['HOME'])\n"
            "assert (Path.cwd() / '.env').exists()\n"
            "assert sys.argv[1:] == ['serve', '--host', '127.0.0.1', '--port', '12345', '--mcp-port', '0']\n"
            "sys.stdout.write('x' * 262144)\n"
            "sys.stderr.write('original terminal failure witness\\n')\n"
        )
        await asyncio.wait_for(process.wait(), timeout=5)
        self.assertEqual(process.returncode, 0)
        diagnostic = gateway_diagnostics(process)
        self.assertIn("original terminal failure witness", diagnostic)
        paths = gateway_log_paths(process)
        self.assertEqual(paths[0].stat().st_size, 262144)
        self.assertEqual(paths[1].read_text(), "original terminal failure witness\n")
        await stop_gateway(process)
        self.directory.cleanup()
        self.assertTrue(all(path.exists() for path in paths), "complete logs outlive fixture homes")

    async def test_early_child_exit_reports_terminal_cause_without_readiness_delay(self):
        process = await self.launch("import sys\nsys.stderr.write('startup cause\\n')\nsys.exit(17)\n")
        async with asyncio.timeout(5):
            with self.assertRaisesRegex(RuntimeError, "Gateway exited before readiness") as error:
                await wait_gateway_ready(process, "http://127.0.0.1:0")
        self.assertIn("startup cause", str(error.exception))
        self.assertIn("code=17", str(error.exception))

    async def test_unacknowledged_stop_preserves_home_then_original_child_can_settle(self):
        process = await self.launch(
            "import os, signal, time\nfrom pathlib import Path\n"
            "signal.signal(signal.SIGINT, signal.SIG_IGN)\n"
            "root = Path(os.environ['HOME'])\n(root / 'ready').touch()\n"
            "while not (root / 'release').exists(): time.sleep(0.01)\n"
        )
        await self.wait_for_marker()
        with self.assertRaisesRegex(RuntimeError, "shutdown unconfirmed"):
            await stop_gateway(process, timeout=0.01)
        with self.assertRaisesRegex(RuntimeError, "Preserved unsettled"):
            self.directory.cleanup()
        self.assertTrue(self.root.exists())
        self.assertIsNone(process.returncode)
        (self.root / "release").touch()
        await asyncio.wait_for(process.wait(), timeout=5)
        await stop_gateway(process)
        self.directory.cleanup()
        self.assertFalse(self.root.exists())

    async def test_unknown_postmaster_marker_prevents_resource_deletion(self):
        marker = self.root / "postmaster.pid"
        marker.write_text("unknown original; not process-death evidence")
        try:
            with self.assertRaisesRegex(RuntimeError, "Preserved unsettled"):
                self.directory.cleanup()
            self.assertTrue(marker.exists())
        finally:
            marker.unlink()

    async def test_html_success_response_is_not_current_api_readiness(self):
        process = await self.launch(
            "import os, signal, sys, time\nfrom pathlib import Path\n"
            "signal.signal(signal.SIGINT, lambda *_: sys.exit(0))\n"
            "root = Path(os.environ['HOME'])\n(root / 'ready').touch()\n"
            "while not (root / 'release').exists(): time.sleep(0.01)\n"
        )
        await self.wait_for_marker()
        async def html_only(reader, writer):
            await reader.readuntil(b"\r\n\r\n")
            writer.write(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 4\r\nConnection: close\r\n\r\nhtml")
            await writer.drain()
            writer.close()
            await writer.wait_closed()
        server = await asyncio.start_server(html_only, "127.0.0.1", 0)
        async with server:
            port = server.sockets[0].getsockname()[1]
            async with asyncio.timeout(5):
                with self.assertRaisesRegex(RuntimeError, "returned non-JSON"):
                    await wait_gateway_ready(process, f"http://127.0.0.1:{port}")

    async def test_missing_status_token_fails_before_spawn_or_environment_files(self):
        self.env.pop("BRASSCLAW_REBORN_WEBUI_TOKEN")
        with self.assertRaisesRegex(ValueError, "explicit WebUI bearer token"):
            await start_gateway(str(self.root / "not-an-executable"), self.env, 12345)
        self.assertFalse((self.root / ".env").exists())

    async def test_distinct_homes_and_same_home_restart_keep_isolated_pg_ports(self):
        other = GatewayTestDirectory(prefix="brassclaw-gateway-other-case-")
        program = self.root / "ports.py"
        program.write_text(f"#!{sys.executable}\nimport os\nprint(os.environ['BRASSCLAW_EMBEDDED_PG_PORT'])\n")
        program.chmod(0o755)
        other_process = None
        try:
            self.process = await start_gateway(str(program), self.env, 12345)
            other_process = await start_gateway(str(program), {**self.env, "HOME": other.name}, 12346)
            await asyncio.gather(self.process.wait(), other_process.wait())
            self.assertEqual((self.process.returncode, other_process.returncode), (0, 0))
            first = int(gateway_log_paths(self.process)[0].read_text())
            second = int(gateway_log_paths(other_process)[0].read_text())
            self.assertNotEqual(first, second)
            self.assertNotIn("BRASSCLAW_EMBEDDED_PG_PORT", self.env, "caller environment stays unchanged")
            await stop_gateway(self.process)
            self.process = await start_gateway(str(program), self.env, 12345)
            await self.process.wait()
            self.assertEqual(self.process.returncode, 0)
            self.assertEqual(int(gateway_log_paths(self.process)[0].read_text()), first)
            other.cleanup()
            self.assertNotIn(Path(other.name), gateway_process._PG_PORTS)
            self.assertEqual(gateway_process._PG_PORTS[self.root], first)
        finally:
            if other_process is not None:
                await stop_gateway(other_process)
            other.cleanup()

    async def test_explicit_pg_port_is_preserved_and_cannot_change_on_restart(self):
        self.env["BRASSCLAW_EMBEDDED_PG_PORT"] = "15432"
        process = await self.launch("import os\nprint(os.environ['BRASSCLAW_EMBEDDED_PG_PORT'])\n")
        await process.wait()
        self.assertEqual(process.returncode, 0)
        self.assertEqual(gateway_log_paths(process)[0].read_text().strip(), "15432")
        self.env["BRASSCLAW_EMBEDDED_PG_PORT"] = "15433"
        with self.assertRaisesRegex(ValueError, "Cannot change"):
            await start_gateway(str(self.root / "child.py"), self.env, 12345)

    async def test_invalid_pg_ports_fail_before_spawn_or_environment_files(self):
        program = self.root / "child.py"
        program.write_text(f"#!{sys.executable}\nraise AssertionError('must not spawn')\n")
        program.chmod(0o755)
        for port in ["", "0", "65536", "-1", "5434junk", " 5434", "５４３４"]:
            with self.subTest(port=port):
                with self.assertRaisesRegex(ValueError, "must be an integer"):
                    await start_gateway(str(program), {**self.env, "BRASSCLAW_EMBEDDED_PG_PORT": port}, 12345)
                self.assertFalse((self.root / ".env").exists())
        self.assertNotIn(self.root, gateway_process._PG_PORTS)


if __name__ == "__main__":
    unittest.main()
