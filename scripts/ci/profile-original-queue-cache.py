#!/usr/bin/env python3
"""Probe queue-value caching only in an owned temporary PostgreSQL cluster.

Reuses the exact R949 ELF programs. This is diagnostic evidence, not acceptance
of an application migration or a newly compiled artifact.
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
SQL_PATH = ROOT / "scripts/ci/profile-original-queue-cache.sql"
SQL = SQL_PATH.read_bytes()
assert hashlib.sha256(SQL).hexdigest() == "88b5dd6590fdb62a8669232bf01b5216e328d8cba82a7ae3ebda9ae0aa25ff3d"
ALLOWED = {"scripts/ci/profile-original-io-guards.sql", "scripts/ci/profile-original-queue-cache.py", ".github/workflows/reborn-tests.yml", "scripts/ci/profile-original-io.py", "scripts/ci/profile-original-queue-cache.sql", "crates/brassclaw_reborn_composition/src/validation_review.rs", "docs/validation/2026-12-13-pr3-queue-original-carrier.md"}
changes = subprocess.check_output(["git", "diff", "--name-only", BASE, "HEAD"], cwd=ROOT, text=True).splitlines()
assert set(changes) <= ALLOWED, changes
assert not subprocess.check_output(["git", "diff", "HEAD", "--name-only"], cwd=ROOT), "dirty tracked source"
assert hashlib.sha256((ROOT / "crates/brassclaw_reborn_composition/src/validation_review.rs").read_bytes()).hexdigest() == "92890e609a70d91873acaf5e8fadd58a96a16098aea1882b8316c93b39a02329"
head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


original = Path(os.environ["RUNNER_TEMP"]) / "queue-r949"
prior = json.loads((original / "result.json").read_text())
assert prior["head"] == "9db08759cd071abc149bc98e169e3c31f2774588" and prior["source_unchanged"] is True
artifact = prior["artifact"]
assert artifact["profile"]["test"] is True and artifact["profile"]["opt_level"] == "1"
assert prior["inventory_count"] == 1559
program_root = Path(tempfile.mkdtemp(prefix="brassclaw-pr3-original-programs-", dir=os.environ["RUNNER_TEMP"]))
expected = {
 "composition-libtest": ("e0453c708a67e50df7c5a26c0e90b2394f75b8253679774853eefc5b91e0f7a1", "e2e449a8aef7bb10853a8570cd2469856ca22db99c9fe890e73f0fb222e6bf11", 591077000),
 "monty-worker": ("be7f06cdb4c698f487dd084602dba8d6221db258a4e756c877697961aa0d33b1", "fe2b7880724d8294804d639b2d76fa6263155cc34604d1672f472e9c954e5aae", 83446848),
}
for name,(compressed,raw,size) in expected.items():
 archive = original / (name+".gz")
 assert archive.is_file() and not archive.is_symlink() and sha(archive)==compressed
 target = program_root/name
 assert shutil.disk_usage(program_root).free > size+3_000_000_000
 with gzip.open(archive,"rb") as source, target.open("xb") as destination:
  shutil.copyfileobj(source,destination)
 assert target.stat().st_size==size and sha(target)==raw
 with target.open("rb") as source: assert source.read(4)==b"\x7fELF"
 target.chmod(0o755)
program = program_root/"composition-libtest"
worker = program_root/"monty-worker"
identities = {str(p):sha(p) for p in (program,worker,SQL_PATH,ROOT/"Cargo.lock")}
environment = {**os.environ, "BRASSCLAW_MONTY_WORKER_PATH": str(worker), "BRASSCLAW_TEST_SOURCE_ROOT": str(ROOT)}
for key in ("BRASSCLAW_PG_URL", "TEST_PG_URL", "DATABASE_URL"):
    environment.pop(key, None)
listing = subprocess.check_output([str(program), "--list", "--format", "terse"], cwd=ROOT, env=environment, text=True)
names = [line.removesuffix(": test") for line in listing.splitlines() if line.endswith(": test")]
assert len(names) == 1559, len(names)
selectors = [
    "original_queue_escaped_source_near_revision_limit_roundtrips_without_seal_quota",
]
selected = []
for selector in selectors:
    matches = [name for name in names if name.endswith("::" + selector)]
    assert len(matches) == 1, (selector, matches)
    selected.extend(matches)
psql = shutil.which("psql")
assert psql
temporary = Path(tempfile.mkdtemp(prefix="brassclaw-pr3-linux-original-", dir=os.environ["RUNNER_TEMP"]))
report = {"scope": "original queue regression; unchanged assertions and production limits; guarded private test-PG queue caching candidate; original assertions and deadlines",
          "base": BASE, "head": head, "artifact": artifact, "identities": identities,
          "inventory_count": len(names), "temporary": str(temporary), "cases": []}
report["original_artifact"] = {"run":49232614200,"id":16726774695,"head":prior["head"],"raw_identities":expected}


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
                    for statement in ("ALTER SYSTEM SET log_parameter_max_length=0", "ALTER SYSTEM SET log_min_duration_statement=0", "SELECT pg_reload_conf()", SQL.decode()):
                        result = subprocess.run([*args[:-1], "-d", "brassclaw_test", "-c", statement], env=connection_env, capture_output=True, text=True)
                        steps.append({"code": result.returncode, "out": result.stdout, "err": result.stderr})
                        if result.returncode:
                            break
                    setup.append({"data_dir": str(pidfile.parent), "pid": pid, "port": port, "steps": steps})
                    if len(steps) == 4 and all(s["code"] == 0 for s in steps):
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
