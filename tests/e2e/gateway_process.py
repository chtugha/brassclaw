"""Owned E2E product processes, complete logs and acknowledged cleanup.

Provider mocks keep their separate pipe/port protocol. Product servers use the
real `serve` CLI and file-backed output so startup cannot block on unread pipes.
"""

import atexit
import asyncio
from dataclasses import dataclass, field
import os
from pathlib import Path
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import weakref

from helpers import wait_for_ready


@dataclass(frozen=True)
class _Logs:
    home: Path
    stdout: Path
    stderr: Path
    token: str = field(repr=False)


_PROCESSES: weakref.WeakKeyDictionary = weakref.WeakKeyDictionary()
_ACTIVE: dict = {}
_DIRECTORIES: set = set()
_PG_PORTS: dict[Path, int] = {}
LOG_ROOT = Path(__file__).parent / "artifacts" / "gateway-processes"
# Existing read-only live-status descriptor, not the removed v1 /api/health.
READY_PATH = "/api/settings/monty-vm/status"


class GatewayTestDirectory:
    """Temporary fixture resources retained if their native owner is unsettled."""

    def __init__(self, *, prefix: str):
        # macOS /var and /private/var can name the same directory. Compare
        # canonical owned resources with the canonical paths captured at spawn.
        self.name = str(Path(tempfile.mkdtemp(prefix=prefix)).resolve())
        _DIRECTORIES.add(self)

    def cleanup(self) -> None:
        root = Path(self.name)
        for process in list(_ACTIVE):
            if process.returncode is not None:
                _ACTIVE.pop(process)
        active = any(process.returncode is None and any(path == root or root in path.parents for path in resources)
                     for process, resources in list(_ACTIVE.items()))
        if active or any(root.rglob("postmaster.pid")):
            # A stale PID file is not proof of process death. Preserve for
            # diagnosis; never delete a possibly live cluster during teardown.
            raise RuntimeError(f"Preserved unsettled gateway resources at {root}")
        if not root.exists():
            _forget_pg_ports(root)
            _DIRECTORIES.discard(self)
            return
        shutil.rmtree(root)
        _forget_pg_ports(root)
        _DIRECTORIES.discard(self)

    def retain_for_diagnosis(self) -> None:
        """Leave a failed fixture available for explicit recovery/inspection."""
        _DIRECTORIES.discard(self)


def _cleanup_directories() -> None:
    for directory in list(_DIRECTORIES):
        try:
            directory.cleanup()
        except (OSError, RuntimeError) as error:
            print(f"E2E cleanup requires recovery: {error}", file=sys.stderr)


atexit.register(_cleanup_directories)


def _forget_pg_ports(root: Path) -> None:
    for home in list(_PG_PORTS):
        if home == root or root in home.parents:
            del _PG_PORTS[home]


def _embedded_pg_port(home: Path, explicit: str | None) -> int:
    """Keep one startup port per fixture home, including same-home restarts.

    This is test-process bookkeeping, not a product setting or persisted config.
    PostgreSQL cannot inherit this reservation socket: after releasing it a bind
    race remains possible and must surface as the original startup failure.
    """
    previous = _PG_PORTS.get(home)
    if explicit is not None:
        if not explicit.isascii() or not explicit.isdecimal() or not 1 <= int(explicit) <= 65535:
            raise ValueError("BRASSCLAW_EMBEDDED_PG_PORT must be an integer in 1..65535")
        selected = int(explicit)
        if previous is not None and previous != selected:
            raise ValueError("Cannot change the embedded PostgreSQL port of an existing fixture home")
        if any(other != home and port == selected for other, port in _PG_PORTS.items()):
            raise ValueError("Embedded PostgreSQL port already belongs to another fixture home")
    elif previous is not None:
        return previous
    else:
        # Keep rejected reservations open until selection ends so the OS cannot
        # repeatedly offer a port assigned to a currently stopped fixture.
        reservations = []
        try:
            while True:
                reservation = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
                reservations.append(reservation)
                reservation.bind(("127.0.0.1", 0))
                selected = reservation.getsockname()[1]
                if selected not in _PG_PORTS.values():
                    break
        finally:
            for reservation in reservations:
                reservation.close()
    _PG_PORTS[home] = selected
    return selected


def is_gateway_process(process: asyncio.subprocess.Process) -> bool:
    return process in _PROCESSES


async def start_gateway(binary: str, env: dict[str, str], port: int) -> asyncio.subprocess.Process:
    token = env.get("BRASSCLAW_REBORN_WEBUI_TOKEN", "")
    if not token.strip():
        raise ValueError("Gateway readiness requires an explicit WebUI bearer token before startup")
    # This fixture never exercises the operator's OS credential vault. Dedicated
    # native keychain tests have their own owner; gateway E2E uses isolated state.
    env = {**env, "BRASSCLAW_DISABLE_OS_KEYCHAIN": "1"}
    home = Path(env["HOME"]).resolve(strict=True)
    executable = Path(binary).resolve(strict=True)
    if "BRASSCLAW_PG_URL" not in env:
        env["BRASSCLAW_EMBEDDED_PG_PORT"] = str(
            _embedded_pg_port(home, env.get("BRASSCLAW_EMBEDDED_PG_PORT")))
    # dotenv must stop in the dedicated test home, rather than inheriting an
    # operator's repository/parent .env and accidentally selecting a real DB.
    (home / ".env").touch(exist_ok=True)
    LOG_ROOT.mkdir(parents=True, exist_ok=True)
    # Unique paths across restarts and concurrent pytest workers, retained by
    # the existing CI artifact uploader, independently of fixture-home cleanup.
    stdout_fd, stdout_name = tempfile.mkstemp(prefix="stdout-", suffix=".log", dir=LOG_ROOT)
    try:
        stderr_fd, stderr_name = tempfile.mkstemp(prefix="stderr-", suffix=".log", dir=LOG_ROOT)
    except BaseException:
        os.close(stdout_fd)
        raise
    with os.fdopen(stdout_fd, "wb") as stdout, os.fdopen(stderr_fd, "wb") as stderr:
        launch = asyncio.create_task(asyncio.create_subprocess_exec(
            str(executable), "serve", "--host", env["GATEWAY_HOST"], "--port", str(port),
            # The actual listener accepts port zero and publishes its bound
            # endpoint. Keep each product's MCP server running and isolated.
            "--mcp-port", "0",
            stdin=asyncio.subprocess.DEVNULL, stdout=stdout, stderr=stderr, env=env, cwd=home,
            **({"creationflags": subprocess.CREATE_NEW_PROCESS_GROUP} if os.name == "nt" else {}),
        ))
        cancellation = None
        try:
            process = await asyncio.shield(launch)
        except asyncio.CancelledError as error:
            # Resolve the original spawn once, then stop that actual child.
            # Cancellation must not lose ownership between fork and registration.
            process = await launch
            cancellation = error
    _PROCESSES[process] = _Logs(home, Path(stdout_name), Path(stderr_name), token)
    _ACTIVE[process] = tuple(Path(env[name]).resolve() for name in
        ["HOME", "BRASSCLAW_REBORN_HOME", "BRASSCLAW_BASE_DIR", "LIBSQL_PATH", "WASM_TOOLS_DIR", "WASM_CHANNELS_DIR"]
        if env.get(name))
    if cancellation is not None:
        await stop_gateway(process)
        raise cancellation
    return process


def gateway_log_paths(process: asyncio.subprocess.Process) -> tuple[Path, Path]:
    logs = _PROCESSES[process]
    return logs.stdout, logs.stderr


def gateway_diagnostics(process: asyncio.subprocess.Process) -> str:
    sections = []
    for path in gateway_log_paths(process):
        # A display excerpt only; the complete original bytes remain in path.
        with path.open("rb") as stream:
            stream.seek(0, os.SEEK_END)
            stream.seek(max(0, stream.tell() - 8192))
            text = stream.read().decode("utf-8", errors="replace")
        sections.append(f"Complete log: {path}\nTail:\n{text}")
    return "\n".join(sections)


async def wait_gateway_ready(process: asyncio.subprocess.Process, base_url: str, *, timeout: float = 60) -> None:
    headers = {"Authorization": f"Bearer {_PROCESSES[process].token}"}
    health = asyncio.create_task(wait_for_ready(base_url.rstrip('/') + READY_PATH,
        timeout=timeout, headers=headers, require_json=True))
    exited = asyncio.create_task(process.wait())
    try:
        await asyncio.wait({health, exited}, return_when=asyncio.FIRST_COMPLETED)
        if exited.done():
            _ACTIVE.pop(process, None)
            raise RuntimeError(f"Gateway exited before readiness (code={exited.result()}).\n{gateway_diagnostics(process)}")
        await health
    except TimeoutError as error:
        raise TimeoutError(f"{error}\n{gateway_diagnostics(process)}") from error
    finally:
        for task in [health, exited]:
            if not task.done():
                task.cancel()
        await asyncio.gather(health, exited, return_exceptions=True)


async def stop_gateway(process: asyncio.subprocess.Process, *, timeout: float = 30) -> None:
    """The owned product shuts its PG down; a deadline never authorizes kill."""
    if process.returncode is None:
        try:
            process.send_signal(signal.CTRL_BREAK_EVENT if os.name == "nt" else signal.SIGINT)
        except ProcessLookupError:
            # Still require the transport's actual child-exit acknowledgement.
            pass
        try:
            await asyncio.wait_for(process.wait(), timeout=timeout)
        except TimeoutError as error:
            raise RuntimeError(f"Gateway shutdown unconfirmed (pid={process.pid}); preserve its home.\n{gateway_diagnostics(process)}") from error
    _ACTIVE.pop(process, None)
