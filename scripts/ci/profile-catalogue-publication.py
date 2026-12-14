from pathlib import Path
import gzip,hashlib,json,os,pwd,re,shutil,subprocess,time
ROOT=Path(__file__).resolve().parents[2];OUT=ROOT/'target/queue-revision-profile';OUT.mkdir(parents=True)
BASE='734faef67f691d9f50076fd4c1e8ac977e8551cb'
subprocess.run(['git','merge-base','--is-ancestor',BASE,'HEAD'],cwd=ROOT,check=True)
assert not subprocess.check_output(['git','diff','HEAD','--name-only'],cwd=ROOT)
assert set(subprocess.check_output(['git','diff','--name-only',BASE,'HEAD'],cwd=ROOT,text=True).splitlines())=={'.github/workflows/reborn-tests.yml','scripts/ci/profile-catalogue-publication.py'}
package=Path(os.environ['RUNNER_TEMP'])/'doc-sync-r1040';original=json.loads((package/'result.json').read_bytes())
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
assert original['head']=='734faef67f691d9f50076fd4c1e8ac977e8551cb'
assert original['program_sha256']=='2507e2944a1c87f2ae56611b71f1e8c86147dc782f727e864cf82e1684cbe68e'
for p,h in original['source'].items():assert sha(ROOT/p)==h,p
program=OUT/'composition-libtest';worker=OUT/'monty_worker'
for name,dest in [('composition-libtest.gz',program),('monty-worker.gz',worker)]:
 with gzip.open(package/name,'rb') as src,dest.open('xb') as dst:shutil.copyfileobj(src,dst)
 dest.chmod(0o755)
assert sha(program)==original['program_sha256'] and sha(worker)==original['worker_sha256']
space=shutil.disk_usage(OUT);assert space.free>max(15*1024**3,space.total//10)+1_000_000_000
scope_source=ROOT/'scripts/ci/profile-catalogue-publication.py';scope_hash=sha(scope_source)
env={**os.environ,'BRASSCLAW_EMBEDDED_PG_LISTEN_ADDRESSES':'127.0.0.1','PYTHONDONTWRITEBYTECODE':'1'}
for key in ['BRASSCLAW_PG_URL','TEST_PG_URL','DATABASE_URL','PGHOST','PGPORT','PGUSER','PGDATABASE','PGPASSWORD','BRASSCLAW_MONTY_WORKER_PATH']:env.pop(key,None)
listing=subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,env=env,text=True);names=[x.removesuffix(': test') for x in listing.splitlines() if x.endswith(': test')];assert len(names)==1564
user=pwd.getpwuid(os.getuid());cases=[]
for index,suffix in enumerate(['::native_authored_catalogue_activates_validated_usage_without_revalidation']):
 matches=[x for x in names if x.endswith(suffix)];assert len(matches)==1,matches;name=matches[0]
 tmp=Path(os.environ['RUNNER_TEMP'])/f'pr3-catalogue-publication-r1049-{index}';assert not tmp.exists();tmp.mkdir(mode=0o700)
 log=OUT/f'case-{index}.log';attempts=[];seen=set();applied=False;observations=set();monitor_errors=set();start=time.monotonic()
 with log.open('x') as stream:
  child=subprocess.Popen([str(program),name,'--exact','--test-threads=1','--nocapture'],cwd=ROOT,env={**env,'TMPDIR':str(tmp)},stdout=stream,stderr=subprocess.STDOUT,start_new_session=True)
  try:
   while child.poll() is None:
    for pidfile in tmp.glob('*/data/postmaster.pid'):
     try:
      lines=pidfile.read_text().splitlines();pid=int(lines[0]);port=int(lines[3])
      identity=subprocess.check_output(['ps','-p',str(pid),'-o','uid=,args='],text=True,stderr=subprocess.DEVNULL).strip();assert identity.split()[0]==str(user.pw_uid) and str(pidfile.parent) in identity and 'postgres' in identity
      clients=list(pidfile.parent.parent.glob('bin/**/psql'));assert len(clients)==1;psql=clients[0];assert psql.is_file() and not psql.is_symlink() and psql.resolve().is_relative_to(tmp)
      prefix=[str(psql),'-X','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(port),'-U','brassclaw','-d','brassclaw_test','-At']
      ready=subprocess.run([*prefix,'-c',"SELECT to_regclass('brassclaw_monty_private_deliveries') IS NOT NULL"],capture_output=True,text=True,env={**env,'PGCONNECT_TIMEOUT':'1'})
      if ready.returncode or ready.stdout.strip()!='t':continue
      if str(pidfile) not in seen:
       seen.add(str(pidfile));attempts.append({'pid':pid,'port':port,'private_data':str(pidfile.parent),'psql_sha256':sha(psql)});applied=True
      # Read only fixed metadata from this case's own instance. No caller SQL,
      # work mutation, payload, secret, policy, cancellation or deadline change.
      query="""SELECT jsonb_build_object('work',w.work_id,'status',w.status,'attempts',w.private_claim_attempts,
       'prepared',w.private_definition_checksum IS NOT NULL,'admitted',w.private_admission_run IS NOT NULL,
       'terminals',(SELECT count(*) FROM brassclaw_monty_private_terminals t WHERE t.work_id=w.work_id),
       'deliveries',(SELECT count(*) FROM brassclaw_monty_private_deliveries d WHERE d.work_id=w.work_id),
       'phases',(SELECT jsonb_agg(a.phase) FROM brassclaw_monty_task_admissions a WHERE a.run_id=w.execution_run_id),
       'invocations',(SELECT count(*) FROM brassclaw_monty_tool_invocations i WHERE i.run_id=w.execution_run_id))
       FROM brassclaw_turns w WHERE w.prefix_job_id IS NOT NULL"""
      result=subprocess.run([*prefix,'-c',query],capture_output=True,text=True,env={**env,'PGCONNECT_TIMEOUT':'1'})
      if result.returncode==0:
       observations.update('work-state:'+x for x in result.stdout.splitlines())
       (OUT/f'work-state-{index}.json').write_text(json.dumps(sorted(observations),indent=2)+'\n')
     except (FileNotFoundError,IndexError,ValueError,subprocess.CalledProcessError):pass
     except (OSError,AssertionError) as error:monitor_errors.add(type(error).__name__)
    for pglog in tmp.glob('*/data/log/postgresql-*.log'):
     try:
      with pglog.open('rb') as source:source.seek(max(0,pglog.stat().st_size-65536));tail=source.read().decode(errors='replace')
      observations.update(x[:500] for x in tail.splitlines() if ' ERROR: ' in x)
      (OUT/f'native-observations-{index}.json').write_text(json.dumps(sorted(observations),indent=2)+'\n')
     except FileNotFoundError:pass
    time.sleep(0.5)
  finally:
   # A diagnostic error never abandons the actual case or manufactures a stop.
   code=child.wait()
 ps=subprocess.run(['ps','-eo','pgid=,pid=,args='],capture_output=True,text=True,check=True);groups=[x.strip() for x in ps.stdout.splitlines() if x.split() and x.split()[0]==str(child.pid)]
 probe=subprocess.run(['pgrep','-fa',str(tmp)],capture_output=True,text=True);remaining=[x for x in probe.stdout.splitlines() if int(x.split()[0])!=os.getpid()];pids=list(map(str,tmp.rglob('postmaster.pid')))
 settled=not groups and not remaining and not pids and probe.returncode in (0,1) and not probe.stderr
 summaries=re.findall(r'test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',log.read_text(errors='replace'))
 parity=any(x.startswith('work-state:') for x in observations)
 case={'case':name,'exit_code':code,'seconds':time.monotonic()-start,'summaries':summaries,'log_sha256':sha(log),'private_instance_identity':attempts,'observer_attached':applied,'native_observations':sorted(observations),'metadata_observed':parity,'monitor_errors':sorted(monitor_errors),'remaining_groups':groups,'remaining_processes':remaining,'remaining_postmasters':pids,'settled':settled,'passed':applied and settled and code==0 and summaries==[('1','0','0')] and (index!=0 or parity)};cases.append(case)
 (OUT/'cases.json').write_text(json.dumps(cases,indent=2)+'\n');print(json.dumps(case),flush=True)
 if not case['passed']:print(log.read_text(errors='replace')[-8192:],flush=True)
 if not settled:break
for p,h in original['source'].items():assert sha(ROOT/p)==h,p
assert sha(scope_source)==scope_hash and sha(program)==original['program_sha256'] and sha(worker)==original['worker_sha256']
report={'scope':'Exact archived R1040 default-profile original/actual worker with independent model oracle. Unchanged authored Catalogue scenario, original watchdog and assertions; read-only fixed metadata observations on its own temporary PostgreSQL, no SQL interception or policy change.','compiled_head':original['head'],'program_sha256':sha(program),'worker_sha256':sha(worker),'observer_sha256':scope_hash,'inventory':len(names),'cases':cases,'passed':len(cases)==1 and all(x['passed'] for x in cases)}
if all(x['settled'] for x in cases):program.unlink();worker.unlink()
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
raise SystemExit(0 if report['passed'] else 1)
