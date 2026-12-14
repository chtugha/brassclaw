#!/usr/bin/env python3
"""Test tenant cleanup custody and diagnose the two remaining original Linux deadlines.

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
import sys

ROOT = Path(__file__).resolve().parents[2]
BASE = "a81869f1f36903680d97ff34172a769f23bbfa8c"
OUT = ROOT / "target/original-io-diagnostic"
ALLOWED = {'scripts/ci/profile-tenant-cleanup.py', 'crates/brassclaw_reborn_composition/src/credential_cleanup_custody_tests.rs', '.github/workflows/reborn-tests.yml', 'crates/brassclaw_reborn_composition/src/pg_auth_cleanup.rs'}
EXPECTED_SOURCE = {'crates/brassclaw_auth/src/cleanup.rs': '44a3835e12e1c89ec15ff0e74873592461461e9c8f5c6160c95f537961a7fee0', 'crates/brassclaw_auth/src/lib.rs': 'a29a61e16f987518244bff2d9f3f0842bc3a0ad95fdac2a910251c5ca956f512', 'crates/brassclaw_reborn_composition/src/credential_cleanup_custody_tests.rs': '4e3393b47028f2aaed49f0b8f80efdebdbdab3536e471d3cd0a521c32b415e92', 'crates/brassclaw_reborn_composition/src/pg_auth_cleanup.rs': '756705e15252cd0406bc15b33c31ced2780f28920f06deb65c0be907e6f829fc', 'crates/brassclaw_reborn_composition/src/pg_review_submission.rs': 'd2b6b3f00eb82e9b3135a1ccfe33d09f2f9015f6d527bc01a4e208cf1dd7b02a', 'crates/brassclaw_reborn_composition/src/pg_review_submission_io.rs': '7e4c0f0fe81c1c78add3f966c7414a0e7c7bf68a45ce280a65a1522dd72c144e', 'crates/brassclaw_reborn_composition/src/validation_review.rs': '4fa1e8b6ca17ee07eecc3335294efa128cd4d726d82939d8742c0fd612d3009f', 'crates/brassclaw_reborn_composition/src/private_work_definition.rs': 'ddf4ad6afddc28a34d1d47380afbb921dad9d8436b6a6fdfd8bb2c766c6bcc9d'}
# BASE is the already-published parent of this diagnostic successor. Validate
# reachability before any expensive compilation, not merely local object presence.
subprocess.run(["git", "merge-base", "--is-ancestor", BASE, "HEAD"], cwd=ROOT, check=True)
changes = subprocess.check_output(["git", "diff", "--name-only", BASE, "HEAD"], cwd=ROOT, text=True).splitlines()
assert set(changes) <= ALLOWED, changes
assert not subprocess.check_output(["git", "diff", "HEAD", "--name-only"], cwd=ROOT), "dirty tracked source"
for path, digest in EXPECTED_SOURCE.items():
    assert hashlib.sha256((ROOT/path).read_bytes()).hexdigest() == digest, path
head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
if sys.argv[1:] == ["--preflight"]:
    print(json.dumps({"preflight":"passed","base":BASE,"head":head,"guarded_source_files":len(EXPECTED_SOURCE)}), flush=True)
    raise SystemExit(0)
assert not sys.argv[1:], "unsupported diagnostic arguments"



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
assert codec_artifacts and all(m["profile"]["opt_level"]=="1" and m["profile"]["debug_assertions"] is True and m["profile"]["overflow_checks"] is True for m in codec_artifacts), "default test dependency profile changed"
artifact = artifacts[0]
program = Path(artifact["executable"])
assert program.is_file() and not program.is_symlink() and program.is_relative_to(ROOT / "target")
assert program.resolve() == program, "noncanonical test artifact"
assert str(program) in artifact["filenames"] and os.access(program, os.X_OK)
worker = ROOT / "target/debug/monty_worker"
assert worker.is_file() and not worker.is_symlink() and os.access(worker, os.X_OK)
identities = {str(p): sha(p) for p in (program, worker, ROOT / "Cargo.lock", *(ROOT/path for path in EXPECTED_SOURCE))}
environment = {**os.environ, "BRASSCLAW_MONTY_WORKER_PATH": str(worker), "BRASSCLAW_TEST_SOURCE_ROOT": str(ROOT)}
for key in ("BRASSCLAW_PG_URL", "TEST_PG_URL", "DATABASE_URL"):
    environment.pop(key, None)
listing = subprocess.check_output([str(program), "--list", "--format", "terse"], cwd=ROOT, env=environment, text=True)
names = [line.removesuffix(": test") for line in listing.splitlines() if line.endswith(": test")]
assert len(names) == 1562, len(names)
selectors = ['native_lifecycle_commits_account_and_exact_secret_closures_together_with_ack_readback', 'native_lifecycle_rejected_secret_close_rolls_back_account_and_keeps_original_handles', 'native_tenant_uninstall_rejects_cross_tenant_metadata_before_page_effects', 'native_tenant_uninstall_pages_all_owners_and_preserves_other_material', 'native_lifecycle_unknown_ack_cannot_report_a_replacement_generation_revoked', 'original_queue_escaped_source_near_revision_limit_roundtrips_without_seal_quota', 'native_l01_acknowledged_revision_profiles_keep_bytes_nodes_pairs_after_reduction']
selected = []
for selector in selectors:
    matches = [name for name in names if name.endswith("::" + selector)]
    assert len(matches) == 1, (selector, matches)
    selected.extend(matches)
psql = shutil.which("psql")
assert psql
temporary = Path(tempfile.mkdtemp(prefix="brassclaw-pr3-linux-original-", dir=os.environ["RUNNER_TEMP"]))
report = {"scope": "five affected native cleanup-owner regressions plus two unresolved original-deadline diagnostics; default test profiles; unchanged database functions and deadlines; passive test-only stage times",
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
        child.wait()  # No repeated log reads or test-database configuration.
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
              "summaries": summaries, "log_sha256": sha(log_path), "statement_profiling": False,
              "remaining_group": group, "remaining_processes": remaining, "remaining_postmasters": postmasters,
              "settled": settled, "passed": child.returncode == 0 and summaries == [("1", "0", "0")]}
    report["cases"].append(result)
    print(json.dumps(result), flush=True)
    (OUT / "result.json").write_text(json.dumps(report, indent=2) + "\n")
    assert all(sha(Path(path)) == digest for path, digest in identities.items()), "original artifact/source changed"
    if not settled:
        break  # Preserve unsettled originals; never kill or remove their data.
    if not any(case_tmp.iterdir()):
        case_tmp.rmdir()
report["passed"] = len(report["cases"]) == len(selected) and all(c["passed"] and c["settled"] for c in report["cases"])
report["source_unchanged"] = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip() == head and not subprocess.check_output(["git", "diff", "HEAD", "--name-only"], cwd=ROOT)
report["passed"] = report["passed"] and report["source_unchanged"]
(OUT / "result.json").write_text(json.dumps(report, indent=2) + "\n")
print("COMPLETE", json.dumps({key: report[key] for key in ("passed", "source_unchanged")}), flush=True)
if not any(temporary.iterdir()):
    temporary.rmdir()
raise SystemExit(0 if report["passed"] else 1)
