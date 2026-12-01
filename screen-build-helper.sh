#!/bin/bash
# Shell entry point with a Python supervisor for argv-safe execution, timed
# local monitoring, one daemon completion message and process-group signals.
set -euo pipefail
exec python3 - "$0" "$@" <<'PY'
import argparse
import datetime
import json
import math
import os
from pathlib import Path
import re
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import uuid

helper = str(Path(sys.argv.pop(1)).resolve())
sys.path.insert(0, str(Path(helper).parent))
sys.dont_write_bytecode = True
from screen_chat_notify import check_channel, default_socket, Dispatcher


def stamp():
    return datetime.datetime.now(datetime.timezone.utc).isoformat()


def write_json(path, value):
    temporary = path.with_suffix('.tmp')
    temporary.write_text(json.dumps(value, indent=2) + '\n')
    temporary.replace(path)


def launch(arguments):
    parser = argparse.ArgumentParser(prog='screen-startscript.sh',
        description='Run a command in detached Screen and report to this Codex chat.',
        epilog=f'Example: {shlex.quote(str(Path(helper).with_name("screen-startscript.sh")))} --build-path /path/to/repo -- cargo build\n'
        'Multiple commands: -- sh -c \'command1 && command2\'\n'
        'Requires bash, Python 3, GNU Screen and Desktop connected to the shared daemon.\n'
        'The starter prints launch JSON and exits; the helper runs inside Screen.\n'
        'Monitoring is local: status.json updates each second; alive is recorded\n'
        'locally at the heartbeat interval. Only one final message is sent through\n'
        'the daemon Unix WebSocket, without Node or a chat queue.\n'
        'A 300ms quiet interval reduces the non-atomic check/send race.\n'
        'Final delivery waits at most 600s from build end; uncertain sends are not replayed.\n'
        'Active chats are steered; inactive chats get a new\n'
        'turn using their existing settings. No turn ID is needed.\n'
        'No daemon is started and no saved thread is resumed by this helper.\n'
        'Launch exit status covers startup; inspect status.json for the build result\n'
        'and notification acceptance. Actual receipt is confirmed by the agent.\n'
        'Keep the chat turn open until all its Screen sessions have closed. Read\n'
        'local status and logs about every 60s; investigate stale local updates.\n'
        'SIGKILL/host shutdown cannot send a final message. Native Cargo still\n'
        'requires the repository serial lock and configured canonical target.',
        formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--build-path', '--cwd', default=os.getcwd(), help='Command working directory')
    parser.add_argument('--thread', default=os.environ.get('CODEX_THREAD_ID'), help='Codex chat UUID (default: CODEX_THREAD_ID)')
    parser.add_argument('--name', help='Unique Screen name (default: chat prefix plus random ID)')
    parser.add_argument('--state-root', default=tempfile.gettempdir(), help='Parent of private per-run logs/state directory (default: system temporary directory)')
    parser.add_argument('--heartbeat-seconds', type=float, default=180, help='Local alive interval; no heartbeat chat messages')
    parser.add_argument('--notify-timeout', type=float, default=20, help='Maximum seconds per daemon observation/send')
    parser.add_argument('--notify-quiet-seconds', type=float, default=.3, help='Tool-free quiet interval before sending')
    parser.add_argument('--notify-final-wait-seconds', type=float, default=600, help='Final notification deadline from build end')
    parser.add_argument('--daemon-socket', '--ipc-socket', dest='ipc_socket', default=default_socket(), help='Shared daemon Unix socket (legacy option name remains an alias)')
    parser.add_argument('--env', action='append', default=[], metavar='NAME=VALUE', help='Additional build environment variable; repeatable')
    parser.add_argument('command', nargs=argparse.REMAINDER, help='Executable and arguments after --')
    args = parser.parse_args(arguments)
    command = args.command[1:] if args.command[:1] == ['--'] else args.command
    if not args.thread or not command:
        parser.error('--thread (or CODEX_THREAD_ID) and a command after -- are required')
    for field in ('heartbeat_seconds', 'notify_timeout', 'notify_quiet_seconds', 'notify_final_wait_seconds'):
        value = getattr(args, field)
        if not math.isfinite(value) or value <= 0:
            parser.error(field.replace('_', '-') + ' must be finite and positive')
    cwd = Path(args.build_path).resolve()
    if not cwd.is_dir():
        parser.error('build path is not a directory')
    environment = {}
    for entry in args.env:
        key, separator, value = entry.partition('=')
        if not separator or not re.fullmatch(r'[A-Za-z_][A-Za-z0-9_]*', key):
            parser.error('--env requires NAME=VALUE')
        environment[key] = value
    screen = shutil.which('screen')
    if not screen:
        parser.error('screen must be available')
    # macOS TMPDIR is long enough to truncate Screen's Unix socket names and
    # prevent helper startup. Keep sockets under the short POSIX temporary root;
    # build/state data still use their selected directories. Validate the actual
    # private socket directory below before Screen receives it.
    socket_root = Path('/tmp') if Path('/tmp').is_dir() else Path(tempfile.gettempdir())
    socket_dir = Path(os.environ.get('SCREENDIR', str(socket_root / ('screen-sockets-'+str(os.getuid()))))).resolve()
    socket_dir.mkdir(mode=0o700, exist_ok=True)
    info = socket_dir.stat()
    if info.st_uid != os.getuid() or info.st_mode & 0o077:
        parser.error('SCREENDIR must be a private directory owned by this user')
    os.environ['SCREENDIR'] = str(socket_dir)
    # Read-only readiness check before launching any build or Screen session.
    if not check_channel(args.ipc_socket, args.thread, args.notify_timeout).get('ready'):
        raise RuntimeError('Direct chat channel unavailable')
    name = args.name or ('build-' + re.sub('[^A-Za-z0-9_-]', '', args.thread)[:12] + '-' + uuid.uuid4().hex[:10])
    if not re.fullmatch(r'[A-Za-z0-9_-]{1,80}', name):
        parser.error('--name must contain 1-80 letters, digits, underscores or hyphens')
    existing = subprocess.run([screen, '-ls'], capture_output=True, text=True)
    if re.search(r'\d+\.' + re.escape(name) + r'\s', existing.stdout):
        parser.error('Screen session name already exists')
    state = Path(tempfile.mkdtemp(prefix='screen-build-' + name + '-', dir=args.state_root))
    config = dict(thread=args.thread, name=name, cwd=str(cwd), command=command,
                  environment=environment, heartbeat=args.heartbeat_seconds,
                  timeout=args.notify_timeout, socket=args.ipc_socket,
                  quiet=args.notify_quiet_seconds, final_wait=args.notify_final_wait_seconds,
                  screen_dir=str(socket_dir), started_at=stamp())
    write_json(state / 'launch.json', config)
    write_json(state / 'status.json', dict(state='launching', name=name, thread=args.thread, started_at=config['started_at']))
    # Lowercase -dm forks and returns immediately, unlike uppercase -Dm.
    result = subprocess.run([screen, '-L', '-Logfile', str(state / 'screen.log'),
                             '-dmS', name, helper, '--run', str(state)],
                            stdin=subprocess.DEVNULL, capture_output=True, text=True)
    if result.returncode:
        write_json(state / 'status.json', dict(state='launch_failed', error=result.stderr))
        raise RuntimeError('Screen start failed: ' + result.stderr)
    # Verify helper startup, not build completion. Screen can otherwise report
    # success even when its command immediately fails (for example in a sandbox).
    deadline = time.monotonic() + 2
    while json.loads((state / 'status.json').read_text())['state'] == 'launching':
        if time.monotonic() >= deadline:
            raise RuntimeError('Helper did not acknowledge startup; inspect ' + str(state))
        time.sleep(0.02)
    print(json.dumps(dict(session=name, thread=args.thread, state_dir=str(state),
                          screen_dir=str(socket_dir),
                          log=str(state / 'build.log'), status=str(state / 'status.json'))))


def run(state):
    config = json.loads((state / 'launch.json').read_text())
    child = None
    interrupted = None

    def handle_signal(number, frame):
        nonlocal interrupted
        interrupted = number
        if child is not None and child.poll() is None:
            try:
                os.killpg(child.pid, number)
            except ProcessLookupError:
                pass

    for number in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
        signal.signal(number, handle_signal)

    dispatcher = Dispatcher(config, state)

    def notification_fields():
        view = dispatcher.snapshot()
        return dict(notification=view,
                    notification_accepted=view.get('accepted') if view.get('kind') == 'final' else None)

    started = time.monotonic()
    code = 1
    error = None
    try:
        with (state / 'build.log').open('ab', buffering=0) as log:
            if interrupted is not None:
                raise RuntimeError('Interrupted before build start')
            child = subprocess.Popen(config['command'], cwd=config['cwd'],
                                     env=dict(os.environ, **config['environment']),
                                     stdin=subprocess.DEVNULL, stdout=log, stderr=subprocess.STDOUT,
                                     start_new_session=True)
            status = dict(state='running', name=config['name'], thread=config['thread'],
                          pid=child.pid, helper_pid=os.getpid(), started_at=config['started_at'],
                          updated_at=stamp(), alive_at=config['started_at'], heartbeat_count=0,
                          screen_dir=config.get('screen_dir'),
                          **notification_fields())
            write_json(state / 'status.json', status)
            next_heartbeat = started + config['heartbeat']
            next_status = started + 1
            stop_deadline = None
            while child.poll() is None:
                now = time.monotonic()
                if interrupted is not None:
                    if stop_deadline is None:
                        stop_deadline = now + 5
                    elif now >= stop_deadline:
                        try:
                            os.killpg(child.pid, signal.SIGKILL)
                        except ProcessLookupError:
                            pass
                elif now >= next_heartbeat:
                    next_heartbeat = now + config['heartbeat']
                    status.update(alive_at=stamp(), heartbeat_count=status['heartbeat_count']+1)
                    next_status = now
                if now >= next_status:
                    next_status = now + 1
                    status.update(updated_at=stamp(), elapsed_seconds=round(now-started,3))
                    write_json(state / 'status.json', status)
                time.sleep(0.1)
            code = child.wait()
    except Exception as exception:
        error = str(exception)
        if child is not None and child.poll() is None:
            os.killpg(child.pid, signal.SIGKILL)
            child.wait()
    finished = time.monotonic()
    success = code == 0 and interrupted is None and error is None
    message = 'Build erfolgreich' if success else 'Build fehlgeschlagen'
    # Persist the outcome before notifying; delivery failure never becomes success.
    status = dict(state='completed', name=config['name'], thread=config['thread'],
                  exit_code=code, signal=interrupted, error=error, message=message,
                  helper_pid=os.getpid(), finished_at=stamp(),
                  screen_dir=config.get('screen_dir'), updated_at=stamp(),
                  alive_at=status.get('alive_at') if 'status' in locals() else None,
                  heartbeat_count=status.get('heartbeat_count',0) if 'status' in locals() else 0,
                  elapsed_seconds=round(finished - started, 3),
                  notification=dict(state='waiting_state', accepted=None, kind='final'),
                  notification_accepted=None)
    write_json(state / 'status.json', status)
    try:
        dispatcher.submit('[Screen ' + config['name'] + '] ' + message +
                          ' (exit_code=' + str(code) + '). Status: ' + str(state / 'status.json') +
                          '; Log: ' + str(state / 'build.log'), final=True, finished=finished)
        while not dispatcher.done.wait(.05):
            fields = notification_fields()
            if status.get('notification') != fields['notification']:
                status.update(fields)
                write_json(state / 'status.json', status)
    finally:
        dispatcher.close()
    status.update(notification_fields())
    status['notification_finished_at'] = stamp()
    write_json(state / 'status.json', status)
    # This is Screen's sole foreground command: returning closes the session.
    return 0 if success and status['notification_accepted'] else 1


try:
    if sys.argv[1:2] == ['--run'] and len(sys.argv) == 3:
        sys.exit(run(Path(sys.argv[2])))
    launch(sys.argv[2:] if sys.argv[1:2] == ['--launch'] else sys.argv[1:])
except (OSError, ValueError, RuntimeError, subprocess.TimeoutExpired) as error:
    print('screen-build: ' + str(error), file=sys.stderr)
    sys.exit(1)
PY
