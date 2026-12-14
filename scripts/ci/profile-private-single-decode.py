from pathlib import Path
import gzip,hashlib,json,os,pwd,re,shutil,subprocess,time
ROOT=Path(__file__).resolve().parents[2];OUT=ROOT/'target/queue-revision-profile';OUT.mkdir(parents=True)
package=Path(os.environ['RUNNER_TEMP'])/'queue-r1032';original=json.loads((package/'result.json').read_bytes())
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
assert original['head']=='89db2f2157c09b52d1565a3c58cb5027f8a4efd8'
assert original['program_sha256']=='4188e337cd4067196f673fa5679d5b2d96c008f2a84f5083534de22c792bc056'
for p,h in original['source'].items():assert sha(ROOT/p)==h,p
program=OUT/'composition-libtest';worker=OUT/'monty_worker'
for name,dest in [('composition-libtest.gz',program),('monty-worker.gz',worker)]:
 with gzip.open(package/name,'rb') as src,dest.open('xb') as dst:shutil.copyfileobj(src,dst)
 dest.chmod(0o755)
assert sha(program)==original['program_sha256'] and sha(worker)==original['worker_sha256']
space=shutil.disk_usage(OUT);assert space.free>max(15*1024**3,space.total//10)+1_000_000_000
sql=ROOT/'scripts/ci/private-single-decode-candidate.sql';sql_hash=sha(sql)
env={**os.environ,'BRASSCLAW_EMBEDDED_PG_LISTEN_ADDRESSES':'127.0.0.1','PYTHONDONTWRITEBYTECODE':'1'}
for key in ['BRASSCLAW_PG_URL','TEST_PG_URL','DATABASE_URL','PGHOST','PGPORT','PGUSER','PGDATABASE','PGPASSWORD','BRASSCLAW_MONTY_WORKER_PATH']:env.pop(key,None)
listing=subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,env=env,text=True);names=[x.removesuffix(': test') for x in listing.splitlines() if x.endswith(': test')];assert len(names)==1563
user=pwd.getpwuid(os.getuid());cases=[]
for index,suffix in enumerate(['::private_admission_binds_immutable_original_outcome_policy','::native_l01_acknowledged_revision_profiles_keep_bytes_nodes_pairs_after_reduction']):
 matches=[x for x in names if x.endswith(suffix)];assert len(matches)==1,matches;name=matches[0]
 tmp=Path(os.environ['RUNNER_TEMP'])/f'pr3-single-decode-r1043-{index}';assert not tmp.exists();tmp.mkdir(mode=0o700)
 log=OUT/f'case-{index}.log';attempts=[];seen=set();applied=False;observations=set();monitor_errors=set();start=time.monotonic()
 with log.open('x') as stream:
  child=subprocess.Popen([str(program),name,'--exact','--test-threads=1','--nocapture'],cwd=ROOT,env={**env,'TMPDIR':str(tmp)},stdout=stream,stderr=subprocess.STDOUT,start_new_session=True)
  try:
   while child.poll() is None:
    for pidfile in tmp.glob('*/data/postmaster.pid'):
     try:
      lines=pidfile.read_text().splitlines();pid=int(lines[0]);port=int(lines[3])
      if str(pidfile) in seen:continue
      identity=subprocess.check_output(['ps','-p',str(pid),'-o','uid=,args='],text=True,stderr=subprocess.DEVNULL).strip();assert identity.split()[0]==str(user.pw_uid) and str(pidfile.parent) in identity and 'postgres' in identity
      clients=list(pidfile.parent.parent.glob('bin/**/psql'));assert len(clients)==1;psql=clients[0];assert psql.is_file() and not psql.is_symlink() and psql.resolve().is_relative_to(tmp)
      prefix=[str(psql),'-X','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(port),'-U','brassclaw','-d','brassclaw_test','-At']
      ready=subprocess.run([*prefix,'-c',"SELECT to_regclass('brassclaw_monty_private_preparations') IS NOT NULL AND (SELECT max(version) FROM refinery_schema_history)=234"],capture_output=True,text=True,env={**env,'PGCONNECT_TIMEOUT':'1'})
      if ready.returncode or ready.stdout.strip()!='t':continue
      seen.add(str(pidfile))
      change=subprocess.run(prefix,input="BEGIN; SET LOCAL lock_timeout='25ms'; SET LOCAL statement_timeout='1500ms';\n"+sql.read_text()+"\nCOMMIT;\n",capture_output=True,text=True,env={**env,'PGCONNECT_TIMEOUT':'1'})
      attempts.append({'pid':pid,'port':port,'private_data':str(pidfile.parent),'code':change.returncode,'stdout':change.stdout,'stderr':change.stderr,'psql_sha256':sha(psql)});applied=change.returncode==0
      (OUT/f'candidate-{index}.json').write_text(json.dumps(attempts,indent=2)+'\n')
     except (FileNotFoundError,IndexError,ValueError,subprocess.CalledProcessError):pass
     except (OSError,AssertionError) as error:monitor_errors.add(type(error).__name__)
    for pglog in tmp.glob('*/data/log/postgresql-*.log'):
     try:
      with pglog.open('rb') as source:source.seek(max(0,pglog.stat().st_size-65536));tail=source.read().decode(errors='replace')
      observations.update(x[:500] for x in tail.splitlines() if 'pr3-private-parity:' in x or ' ERROR: ' in x or 'PL/pgSQL function verify_private_preparation_original' in x)
      (OUT/f'native-observations-{index}.json').write_text(json.dumps(sorted(observations),indent=2)+'\n')
     except FileNotFoundError:pass
    time.sleep(0.02)
  finally:
   # A diagnostic error never abandons the actual case or manufactures a stop.
   code=child.wait()
 ps=subprocess.run(['ps','-eo','pgid=,pid=,args='],capture_output=True,text=True,check=True);groups=[x.strip() for x in ps.stdout.splitlines() if x.split() and x.split()[0]==str(child.pid)]
 probe=subprocess.run(['pgrep','-fa',str(tmp)],capture_output=True,text=True);remaining=[x for x in probe.stdout.splitlines() if int(x.split()[0])!=os.getpid()];pids=list(map(str,tmp.rglob('postmaster.pid')))
 settled=not groups and not remaining and not pids and probe.returncode in (0,1) and not probe.stderr
 summaries=re.findall(r'test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',log.read_text(errors='replace'))
 parity=any('pr3-private-parity: 44 full native result/error pairs agree' in x for x in observations)
 case={'case':name,'exit_code':code,'seconds':time.monotonic()-start,'summaries':summaries,'log_sha256':sha(log),'candidate_attempts':attempts,'candidate_applied':applied,'native_observations':sorted(observations),'full_guard_parity_observed':parity,'monitor_errors':sorted(monitor_errors),'remaining_groups':groups,'remaining_processes':remaining,'remaining_postmasters':pids,'settled':settled,'passed':applied and settled and code==0 and summaries==[('1','0','0')] and (index!=0 or parity)};cases.append(case)
 (OUT/'cases.json').write_text(json.dumps(cases,indent=2)+'\n');print(json.dumps(case),flush=True)
 if not case['passed']:print(log.read_text(errors='replace')[-8192:],flush=True)
 if not settled:break
for p,h in original['source'].items():assert sha(ROOT/p)==h,p
assert sha(sql)==sql_hash and sha(program)==original['program_sha256'] and sha(worker)==original['worker_sha256']
report={'scope':'Exact archived R1032 original/worker with single decoded native private definition: same V229 domain guard plus exact V225 field predicate in its original post-domain order; independent SHA/FK/immutability unchanged; 90 native field result/error pairs and other constraint/trigger identities proved locally; original deadlines retained; no Rust/profile changes','compiled_head':original['head'],'program_sha256':sha(program),'worker_sha256':sha(worker),'sql_sha256':sql_hash,'inventory':len(names),'cases':cases,'passed':len(cases)==2 and all(x['passed'] for x in cases)}
if all(x['settled'] for x in cases):program.unlink();worker.unlink()
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
raise SystemExit(0 if report['passed'] else 1)
