from pathlib import Path
import hashlib,json,os,re,shutil,subprocess,sys,time,zipfile
ROOT=Path(__file__).resolve().parents[2];BASE="4472b2d535c5945990213cdf8d50ba3a52801be2";OUT=ROOT/"target/provider-startup-observation";TMP=Path(os.environ["RUNNER_TEMP"])/"pr3-provider-startup-r1111"
PROBE="tests/e2e/scenarios/_pr3_provider_startup_probe.py"
EXPECTED_PROBE="04a764ffb0f46fea2e75fc0c8830423d271585b8b9b89d32a743594973b557ca"
def run(args):return subprocess.check_output(args,cwd=ROOT,text=True)
def sha(p):
 with p.open("rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def reserve(extra=0):
 u=shutil.disk_usage(ROOT);assert u.free>=max(15*1024**3,(u.total+9)//10)+extra
subprocess.run(["git","merge-base","--is-ancestor",BASE,"HEAD"],cwd=ROOT,check=True)
assert not run(["git","diff","HEAD","--name-only"])
assert set(run(["git","diff","--name-only",BASE,"HEAD"]).splitlines())=={PROBE,".github/workflows/reborn-e2e.yml","scripts/ci/observe-provider-startup.py"}
assert sha(ROOT/PROBE)==EXPECTED_PROBE
if "--preflight" in sys.argv:print("Exact published product base and three diagnostic-only paths verified");raise SystemExit(0)
assert not OUT.exists() and not TMP.exists();OUT.mkdir(parents=True);TMP.mkdir(mode=0o700)
source={str(p.relative_to(ROOT)):sha(p) for p in (ROOT/"tests/e2e").rglob("*.py")}
artifact=json.loads(run(["gh","api","repos/chtugha/brassclaw/actions/artifacts/16791182288"]))
assert artifact["id"]==16791182288 and not artifact["expired"] and artifact["workflow_run"]["head_sha"]==BASE and artifact["workflow_run"]["id"]==49351447553
assert artifact["digest"]=="sha256:c29272dc75edef9f27010d09f549a2de730257ae201b0ebc0c624f7c4b23b40b"
job=json.loads(run(["gh","api","repos/chtugha/brassclaw/actions/jobs/151873561832"]));assert job["conclusion"]=="success" and job["run_id"]==49351447553
reserve(1_000_000_000);archive=TMP/"product.zip"
with archive.open("xb") as out:subprocess.run(["gh","api","repos/chtugha/brassclaw/actions/artifacts/16791182288/zip"],cwd=ROOT,stdout=out,check=True)
assert archive.stat().st_size==artifact["size_in_bytes"] and sha(archive)==artifact["digest"].removeprefix("sha256:")
programs=TMP/"programs";programs.mkdir()
with zipfile.ZipFile(archive) as z:
 assert set(z.namelist())=={"brassclaw","monty_worker"}
 for name in z.namelist():
  info=z.getinfo(name);assert 0<info.file_size<1_000_000_000
  with z.open(info) as src,(programs/name).open("xb") as dst:shutil.copyfileobj(src,dst)
  (programs/name).chmod(0o755)
archive.unlink();reserve()
identities={p.name:sha(p) for p in programs.iterdir()};env={**os.environ,"TMPDIR":str(TMP),"PYTHONDONTWRITEBYTECODE":"1"}
for key in ["BRASSCLAW_PG_URL","TEST_PG_URL","DATABASE_URL","PGHOST","PGPORT","PGUSER","PGDATABASE","PGPASSWORD","BRASSCLAW_MONTY_WORKER_PATH"]:env.pop(key,None)
command=[sys.executable,"-m","pytest","-c","tests/e2e/pyproject.toml",PROBE+"::test_original_fixture_provider_ready","--brassclaw-binary",str(programs/"brassclaw"),"--brassclaw-binary-sha256",identities["brassclaw"],"--timeout=120","-v","-s","--tb=short"]
log=OUT/"test.log";start=time.monotonic()
with log.open("x") as out:
 child=subprocess.Popen(command,cwd=ROOT,env=env,stdout=out,stderr=subprocess.STDOUT,start_new_session=True);code=child.wait()
ps=run(["ps","-eo","pgid=,pid=,args="]);groups=[x.strip() for x in ps.splitlines() if x.split() and x.split()[0]==str(child.pid)]
probe=subprocess.run(["pgrep","-fa",str(TMP)],capture_output=True,text=True);remaining=[x for x in probe.stdout.splitlines() if int(x.split()[0])!=os.getpid()];pids=list(map(str,TMP.rglob("postmaster.pid")));settled=not groups and not remaining and not pids and probe.returncode in (0,1) and not probe.stderr
unchanged=all(sha(ROOT/p)==h for p,h in source.items()) and identities=={p.name:sha(p) for p in programs.iterdir()}
report={"scope":"Original Engine fixture readiness only, actual immutable published 4472 Linux product; no new startup owner, guided Auth or legacy scenario acceptance claim","compiled_head":BASE,"observer_head":run(["git","rev-parse","HEAD"]).strip(),"artifact":artifact,"programs":identities,"command":command,"exit_code":code,"seconds":time.monotonic()-start,"source_unchanged":unchanged,"remaining_groups":groups,"remaining_processes":remaining,"remaining_postmasters":pids,"settled":settled,"log_sha256":sha(log),"passed":code==0 and unchanged and settled}
(OUT/"result.json").write_text(json.dumps(report,indent=2)+"\n");print(json.dumps(report),flush=True);print(log.read_text(errors="replace")[-16000:],flush=True)
raise SystemExit(0 if report["passed"] else 1)
