from pathlib import Path
import gzip,hashlib,json,os,pwd,re,shutil,subprocess,time
ROOT=Path(__file__).resolve().parents[2]
OUT=ROOT/'target/queue-revision-profile';OUT.mkdir(parents=True)
TMP=Path(os.environ['RUNNER_TEMP'])/'pr3-queue-revision-r1031';assert not TMP.exists();TMP.mkdir(mode=0o700)
user=pwd.getpwuid(os.getuid())
def sha(path):
 with path.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
package=Path(os.environ['RUNNER_TEMP'])/'queue-r1001'
original=json.loads((package/'result.json').read_bytes())
assert original['head']=='fec621af327ace6ee645881ecc17f3b0cb1c1a8f'
assert original['artifact']['profile']['opt_level']=='1' and original['artifact']['profile']['debug_assertions'] and original['artifact']['profile']['overflow_checks']
for p,h in original['source'].items():assert sha(ROOT/p)==h,p
program=OUT/'composition-libtest'
with gzip.open(package/'composition-libtest.gz','rb') as a,program.open('xb') as b:shutil.copyfileobj(a,b)
program.chmod(0o755)
assert sha(program)=='bd587f3df1eef00f3b84ffa736ae841ce712ce0ce952a08cc153716a31f4492f'
space=shutil.disk_usage(OUT);assert space.free>max(15*1024**3,(space.total+9)//10)+1_000_000_000
sql=ROOT/'scripts/ci/queue-record-candidate.sql';sql_hash=sha(sql)
assert sql_hash=='ee33307e50483a0c346cbc275c2221cd2620c591242b4631b10bf8e27cb118e7'
env={**os.environ,'TMPDIR':str(TMP),'BRASSCLAW_EMBEDDED_PG_LISTEN_ADDRESSES':'127.0.0.1','PYTHONDONTWRITEBYTECODE':'1'}
for key in ['BRASSCLAW_PG_URL','TEST_PG_URL','DATABASE_URL','PGHOST','PGPORT','PGUSER','PGDATABASE','PGPASSWORD','BRASSCLAW_MONTY_WORKER_PATH']:env.pop(key,None)
base=[str(program)]
listing=subprocess.check_output([*base,'--list','--format','terse'],cwd=ROOT,env=env,text=True)
names=[line.removesuffix(': test') for line in listing.splitlines() if line.endswith(': test')];assert len(names)==1563
case='pg_review_submission::queue_tests::original_queue_escaped_source_near_revision_limit_roundtrips_without_seal_quota';assert names.count(case)==1
log=OUT/'case.log';attempts=[];pg_errors=set();interceptor_errors=set();applied=False;seen=set();durations=set();start=time.monotonic()
(OUT/'runner.json').write_text(json.dumps({'pid':os.getpid(),'started_at':time.time()})+'\n')
with log.open('x') as stream:
 child=subprocess.Popen([*base,case,'--exact','--test-threads=1','--nocapture'],cwd=ROOT,env=env,stdout=stream,stderr=subprocess.STDOUT,start_new_session=True)
 while child.poll() is None:
  for pidfile in TMP.glob('*/data/postmaster.pid'):
   try:
    lines=pidfile.read_text().splitlines();pid=int(lines[0]);port=int(lines[3])
    if pid<=0 or str(pidfile) in seen:continue
    identity=subprocess.check_output(['ps','-p',str(pid),'-o','uid=,args='],text=True,stderr=subprocess.DEVNULL).strip()
    assert identity.split()[0]==str(user.pw_uid) and str(pidfile.parent) in identity and 'postgres' in identity
    clients=list(pidfile.parent.parent.glob('bin/**/psql'));assert len(clients)==1,clients
    psql=clients[0];assert psql.is_file() and not psql.is_symlink() and psql.resolve().is_relative_to(TMP)
    prefix=[str(psql),'-X','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(port),'-U','brassclaw','-d','brassclaw_test','-At']
    ready=subprocess.run([*prefix,'-c',"SELECT to_regclass('reborn_component_review_queue_bindings') IS NOT NULL AND (SELECT max(version) FROM refinery_schema_history)=232 AND NOT EXISTS(SELECT 1 FROM reborn_component_revisions WHERE class_code=22)"],capture_output=True,text=True,env={**env,'PGCONNECT_TIMEOUT':'1'})
    if ready.returncode or ready.stdout.strip()!='t':continue
    seen.add(str(pidfile))
    # Configure only this verified private cluster. Duration-only logs contain
    # no statement, parameter, candidate or result payloads.
    with (pidfile.parent/'postgresql.conf').open('a') as config:
     config.write("\nlog_duration=on\nlog_min_duration_statement=-1\nlog_statement='none'\nlog_min_error_statement='panic'\nlog_parameter_max_length=0\nlog_parameter_max_length_on_error=0\nlog_line_prefix='%m [%p] '\n")
    reload=subprocess.run([*prefix,'-c','SELECT pg_reload_conf()'],capture_output=True,text=True,env={**env,'PGCONNECT_TIMEOUT':'1'})
    assert reload.returncode==0 and reload.stdout.strip()=='t'
    changed=subprocess.run(prefix,input="BEGIN; SET LOCAL lock_timeout='25ms'; SET LOCAL statement_timeout='1000ms';\n"+sql.read_text()+"\nCOMMIT;\n",capture_output=True,text=True,env={**env,'PGCONNECT_TIMEOUT':'1'})
    attempt={'private_data':str(pidfile.parent),'pid':pid,'port':port,'psql':str(psql),'psql_sha256':sha(psql),'code':changed.returncode,'stdout':changed.stdout,'stderr':changed.stderr}
    attempts.append(attempt);applied=changed.returncode==0
    (OUT/'candidate-application.json').write_text(json.dumps(attempts,indent=2)+'\n')
   except (FileNotFoundError,IndexError,ValueError,subprocess.CalledProcessError):pass
   except (AssertionError,OSError) as error:
    interceptor_errors.add((type(error).__name__,str(error)))
    (OUT/'interceptor-errors.json').write_text(json.dumps(sorted(interceptor_errors),indent=2)+'\n')
  for pglog in TMP.glob('*/data/log/postgresql-*.log'):
   try:
    with pglog.open('rb') as f:
     f.seek(max(0,pglog.stat().st_size-65536));tail=f.read().decode(errors='replace')
    pg_errors.update(line[:500] for line in tail.splitlines() if ' ERROR: ' in line or 'PL/pgSQL function verify_original_queue_binding()' in line)
    durations.update(line[:250] for line in tail.splitlines() if 'LOG:  duration:' in line and len(line)<250)
    durations=set(sorted(durations)[-2000:])
    (OUT/'duration-only.json').write_text(json.dumps(sorted(durations),indent=2)+'\n')
    (OUT/'postgres-errors.json').write_text(json.dumps(sorted(pg_errors),indent=2)+'\n')
   except FileNotFoundError:pass
  time.sleep(0.02)
 code=child.wait()
ps=subprocess.run(['ps','-eo','pgid=,pid=,args='],capture_output=True,text=True,check=True)
groups=[line.strip() for line in ps.stdout.splitlines() if line.split() and line.split()[0]==str(child.pid)]
probe=subprocess.run(['pgrep','-fa',str(TMP)],capture_output=True,text=True)
remaining=[line for line in probe.stdout.splitlines() if int(line.split()[0])!=os.getpid()]
pids=list(map(str,TMP.rglob('postmaster.pid')))
settled=not groups and not remaining and not pids and probe.returncode in (0,1) and not probe.stderr
summaries=re.findall(r'test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',log.read_text(errors='replace'))
assert sha(program)=='bd587f3df1eef00f3b84ffa736ae841ce712ce0ce952a08cc153716a31f4492f' and sha(sql)==sql_hash
report={'scope':'Instrumented actual R1001 large caller with V234; duration-only private PostgreSQL logs, no payloads; original budgets retained; diagnostic overhead means no timing acceptance claim','compiled_head':'fec621af327ace6ee645881ecc17f3b0cb1c1a8f','program_sha256':sha(program),'sql_sha256':sql_hash,'inventory':len(names),'case':case,'exit_code':code,'seconds':time.monotonic()-start,'summaries':summaries,'log_sha256':sha(log),'postgres_errors':sorted(pg_errors),'duration_only':sorted(durations),'interceptor_errors':sorted(interceptor_errors),'candidate_attempts':attempts,'candidate_applied':applied,'remaining_groups':groups,'remaining_processes':remaining,'remaining_postmasters':pids,'settled':settled,'passed':applied and settled and code==0 and summaries==[('1','0','0')]}
for p,h in original['source'].items():assert sha(ROOT/p)==h,p
if settled:program.unlink()
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
raise SystemExit(0 if report['passed'] else 1)
