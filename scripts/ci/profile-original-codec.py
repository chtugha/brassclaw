#!/usr/bin/env python3
"""Measure actual retained-original cases with an optimized codec crate only.

Database functions, assertions, overflow checks and application deadlines stay
unchanged. Cargo JSON must prove the effective package profile before execution.
"""

import hashlib
import gzip
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
BASE = "a8887611307dde4e994867eafb73903a5e27c9c7"
OUT = ROOT / "target/original-io-diagnostic"
SQL_PATH = ROOT / "scripts/ci/profile-original-io-guards.sql"
SQL = SQL_PATH.read_bytes()
assert hashlib.sha256(SQL).hexdigest() == "3a83d4b5f5ee231727868969a0c96566750e6d464ec46604e812700a5cbc2d57"
ALLOWED = {"scripts/ci/profile-original-queue-cache.py", "scripts/ci/profile-original-queue-cache.sql", "scripts/ci/profile-original-codec.py", ".github/workflows/reborn-tests.yml", "scripts/ci/profile-original-io.py", "scripts/ci/profile-original-io-guards.sql", "crates/brassclaw_reborn_composition/src/validation_review.rs", "docs/validation/2026-12-13-pr3-queue-original-carrier.md"}
changes = subprocess.check_output(["git", "diff", "--name-only", BASE, "HEAD"], cwd=ROOT, text=True).splitlines()
assert set(changes) <= ALLOWED, changes
assert not subprocess.check_output(["git", "diff", "HEAD", "--name-only"], cwd=ROOT), "dirty tracked source"
assert hashlib.sha256((ROOT / "crates/brassclaw_reborn_composition/src/validation_review.rs").read_bytes()).hexdigest() == "92890e609a70d91873acaf5e8fadd58a96a16098aea1882b8316c93b39a02329"
head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


messages = []
for line in (OUT / "build.jsonl").read_text().splitlines():
    try:
        messages.append(json.loads(line))
    except json.JSONDecodeError:
        pass
assert [m for m in messages if m.get("reason") == "build-finished"] == [{"reason": "build-finished", "success": True}]
artifacts = [m for m in messages if m.get("reason") == "compiler-artifact"
             and m.get("manifest_path") == str(ROOT / "crates/brassclaw_reborn_composition/Cargo.toml")
             and m.get("target", {}).get("kind") == ["lib"] and m.get("profile", {}).get("test") is True]
assert len(artifacts) == 1, artifacts
codec_artifacts = [m for m in messages if m.get("reason")=="compiler-artifact" and m.get("target",{}).get("name")=="brassclaw_skills"]
assert codec_artifacts and all(m["profile"]["opt_level"]=="3" and m["profile"]["debug_assertions"] is True and m["profile"]["overflow_checks"] is True for m in codec_artifacts), "codec override not actually applied with checks retained"
artifact = artifacts[0]
program = Path(artifact["executable"])
assert program.is_file() and not program.is_symlink() and program.is_relative_to(ROOT / "target")
assert program.resolve() == program, "noncanonical test artifact"
assert str(program) in artifact["filenames"] and os.access(program, os.X_OK)
worker = ROOT / "target/debug/monty_worker"
assert worker.is_file() and not worker.is_symlink() and os.access(worker, os.X_OK)
identities = {str(p): sha(p) for p in (program, worker, SQL_PATH, ROOT / "Cargo.lock")}
environment = {**os.environ, "BRASSCLAW_MONTY_WORKER_PATH": str(worker), "BRASSCLAW_TEST_SOURCE_ROOT": str(ROOT)}
for key in ("BRASSCLAW_PG_URL", "TEST_PG_URL", "DATABASE_URL"):
    environment.pop(key, None)
listing = subprocess.check_output([str(program), "--list", "--format", "terse"], cwd=ROOT, env=environment, text=True)
names = [line.removesuffix(": test") for line in listing.splitlines() if line.endswith(": test")]
assert len(names) == 1559, len(names)
selectors = ['original_queue_escaped_source_near_revision_limit_roundtrips_without_seal_quota', 'native_l01_acknowledged_revision_profiles_keep_bytes_nodes_pairs_after_reduction', 'native_authored_catalogue_activates_validated_usage_without_revalidation', 'actual_delivery_commit_ack_loss_reads_original_in_read_only_snapshot_without_replay', 'private_delivery_cold_process_reads_only_original_ack']
selected = []
for selector in selectors:
    matches = [name for name in names if name.endswith("::" + selector)]
    assert len(matches) == 1, (selector, matches)
    selected.extend(matches)
psql = shutil.which("psql")
assert psql
temporary = Path(tempfile.mkdtemp(prefix="brassclaw-pr3-linux-original-", dir=os.environ["RUNNER_TEMP"]))
report = {"scope": "five retained-original cases; only brassclaw_skills compiled at optimization3 with assertions and overflow checks; unchanged database functions and deadlines",
          "base": BASE, "head": head, "artifact": artifact, "identities": identities,
          "codec_artifacts": codec_artifacts, "inventory_count": len(names), "temporary": str(temporary), "cases": []}
# Retain the actual admitted ELF programs for independent original-process
# diagnosis without another build. Compression is outside application deadlines.
report["archives"] = {}
for path, name in ((program, "composition-libtest"), (worker, "monty-worker")):
    with path.open("rb") as stream:
        assert stream.read(4) == b"\x7fELF", "expected the actual Linux ELF artifact"
    archive = OUT / (name + ".gz")
    assert shutil.disk_usage(OUT).free > path.stat().st_size + 3_000_000_000
    with path.open("rb") as source, gzip.open(archive, "wb", compresslevel=1) as destination:
        shutil.copyfileobj(source, destination)
    report["archives"][name] = {"file": archive.name, "sha256": sha(archive),
        "original_sha256": sha(path), "original_bytes": path.stat().st_size,
        "original_mode": path.stat().st_mode & 0o777}


for index, case in enumerate(selected):
    case_tmp = temporary / str(index)
    case_tmp.mkdir(mode=0o700)
    case_env = {**environment, "TMPDIR": str(case_tmp)}
    configured, attempted, logs, setup = set(), set(), {}, []
    started = time.monotonic()
    command = [str(program), case, "--exact", "--test-threads=1", "--nocapture"]
    print("START", case, flush=True)
    log_path = OUT / f"case-{index}.log"
    with log_path.open("w") as stream:
        child = subprocess.Popen(command, cwd=ROOT, env=case_env, stdout=stream, stderr=subprocess.STDOUT, start_new_session=True)
        while child.poll() is None:
            for pidfile in case_tmp.glob("*/data/postmaster.pid"):
                try:
                    fields = pidfile.read_text().splitlines()
                    pid, port = int(fields[0]), int(fields[3])
                    if pid <= 0 or str(pidfile) in attempted:
                        continue
                    identity = subprocess.check_output(["ps", "-p", str(pid), "-o", "command="], text=True)
                    assert str(pidfile.parent) in identity and "postgres" in identity, identity
                    args = [psql, "-X", "-v", "ON_ERROR_STOP=1", "-h", "127.0.0.1", "-p", str(port), "-U", "brassclaw", "-At", "-c"]
                    connection_env = {**case_env, "PGCONNECT_TIMEOUT": "1"}
                    ready = subprocess.run([*args[:-1], "-d", "brassclaw_test", "-c",
                        "SELECT max(version)=231 FROM refinery_schema_history"], env=connection_env, capture_output=True, text=True)
                    if ready.returncode or ready.stdout.strip() != "t":
                        continue
                    attempted.add(str(pidfile))
                    steps = []
                    for statement in ("ALTER SYSTEM SET log_parameter_max_length=0", "ALTER SYSTEM SET log_min_duration_statement=0", "SELECT pg_reload_conf()"):
                        result = subprocess.run([*args[:-1], "-d", "brassclaw_test", "-c", statement], env=connection_env, capture_output=True, text=True)
                        steps.append({"code": result.returncode, "out": result.stdout, "err": result.stderr})
                        if result.returncode:
                            break
                    setup.append({"data_dir": str(pidfile.parent), "pid": pid, "port": port, "steps": steps})
                    if len(steps) == 3 and all(s["code"] == 0 for s in steps):
                        configured.add(str(pidfile))
                except (FileNotFoundError, IndexError, ValueError, subprocess.CalledProcessError):
                    pass
            for path in case_tmp.glob("*/data/log/postgresql-*.log"):
                try:
                    logs[str(path.relative_to(case_tmp))] = path.read_text(errors="replace")
                except FileNotFoundError:
                    pass
            time.sleep(0.02)
    (OUT / f"case-{index}-postgres.json").write_text(json.dumps(logs) + "\n")
    (OUT / f"case-{index}-setup.json").write_text(json.dumps(setup) + "\n")
    summaries = re.findall(r"test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;", log_path.read_text(errors="replace"))
    processes = subprocess.run(["ps", "-axo", "pgid=,pid=,command="], capture_output=True, text=True, check=True)
    group = [line.strip() for line in processes.stdout.splitlines() if line.split() and line.split()[0] == str(child.pid)]
    scan = subprocess.run(["pgrep", "-fal", str(case_tmp)], capture_output=True, text=True)
    remaining = [line for line in scan.stdout.splitlines() if int(line.split()[0]) != os.getpid()]
    postmasters = list(map(str, case_tmp.rglob("postmaster.pid")))
    settled = not group and not remaining and not postmasters and scan.returncode in (0, 1) and not scan.stderr and not processes.stderr
    result = {"case": case, "command": command, "exit_code": child.returncode, "seconds": time.monotonic() - started,
              "summaries": summaries, "log_sha256": sha(log_path), "profiling_configured": bool(configured),
              "remaining_group": group, "remaining_processes": remaining, "remaining_postmasters": postmasters,
              "settled": settled, "passed": child.returncode == 0 and summaries == [("1", "0", "0")]}
    report["cases"].append(result)
    print(json.dumps(result), flush=True)
    (OUT / "result.json").write_text(json.dumps(report, indent=2) + "\n")
    assert all(sha(Path(path)) == digest for path, digest in identities.items()), "original artifact/source changed"
    assert SQL_PATH.read_bytes() == SQL
    if not settled:
        break  # Preserve unsettled originals; never kill or remove their data.
    if not any(case_tmp.iterdir()):
        case_tmp.rmdir()
report["passed"] = len(report["cases"]) == len(selected) and all(c["passed"] and c["settled"] and c["profiling_configured"] for c in report["cases"])
report["source_unchanged"] = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip() == head and not subprocess.check_output(["git", "diff", "HEAD", "--name-only"], cwd=ROOT)
report["passed"] = report["passed"] and report["source_unchanged"]
(OUT / "result.json").write_text(json.dumps(report, indent=2) + "\n")
print("COMPLETE", json.dumps({key: report[key] for key in ("passed", "source_unchanged")}), flush=True)
if not any(temporary.iterdir()):
    temporary.rmdir()
raise SystemExit(0 if report["passed"] else 1)
