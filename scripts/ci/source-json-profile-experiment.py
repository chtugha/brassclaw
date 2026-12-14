from pathlib import Path
import gzip,hashlib,json,os,pwd,re,shutil,subprocess,sys,time
mode=os.environ['PR3_SOURCE_JSON_MODE'];assert mode in ('native','linux')
ROOT=Path(os.environ.get('PR3_SOURCE_JSON_ROOT',str(Path(__file__).resolve().parents[2])))
OUT=Path(os.environ.get('PR3_SOURCE_JSON_OUT',str(ROOT/'target/source-json-profile')))
TEMP=Path(os.environ.get('PR3_SOURCE_JSON_TEMP',str(Path(os.environ.get('RUNNER_TEMP','/private/tmp'))/'pr3-source-json-profile-r1082')))
assert not OUT.exists() and not TEMP.exists();OUT.mkdir(parents=True);TEMP.mkdir(mode=0o700)
(OUT/'runner.py').write_bytes(Path(__file__).read_bytes())
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
if mode=='native':
 assert os.environ.get('CODEX_THREAD_ID')=='01a10ef5-b61b-7513-8adb-854a1fc06319'
 original=json.loads((ROOT/'target/validation/pr3-source-json-native-r1077/result.json').read_bytes())
 program=Path(original['artifact']['executable']);worker=Path('/Users/ollama/brassclaw-target/debug/monty_worker')
 assert original['passed'] and original['program_sha256']=='74fdf990b777d3d4d2c9aff9e3b0cb500771ee71437623cf544123ac8b8d0855'
 assert subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip()=='784dad7d6dc6c6455e50da1b10b39358660effa0'
 expected={p: original['source'][p]['sha256'] for p in json.loads((ROOT/'target/validation/pr3-source-json-linux-r1078/verified-remote-result.json').read_text())['source'] if not p.endswith('.sql')}
 reserve_path=Path('/Users/ollama/brassclaw-target')
else:
 package=Path(os.environ['RUNNER_TEMP'])/'source-json-r1078';original=json.loads((package/'result.json').read_bytes())
 assert original['head']=='ce8a113f370ce9346d4f052a4046330a43953642' and original['program_sha256']=='86c674f163f5dd66374dd7739c00c56e5874196cb434506cf013af9034ca40b6'
 program=OUT/'composition-libtest';worker=OUT/'monty_worker'
 for name,dest in [('composition-libtest.gz',program),('monty-worker.gz',worker)]:
  with gzip.open(package/name,'rb') as src,dest.open('xb') as dst:shutil.copyfileobj(src,dst)
  dest.chmod(0o755)
 expected=original['source'];reserve_path=OUT
assert sha(program)==original['program_sha256'] and sha(worker)==original['worker_sha256']
def verify_source():
 for p,h in expected.items():assert sha(ROOT/p)==h,p
verify_source()
space=shutil.disk_usage(reserve_path);assert space.free>max(15*1024**3,(space.total+9)//10)+1_000_000_000
sql=Path(os.environ.get('PR3_SOURCE_JSON_SQL',str(ROOT/'scripts/ci/source-json-profile-candidate.sql')));sql_hash=sha(sql)
assert sql_hash=='f4a1705a60838bda5031718426af4796267c83820ac542c804ed70ff7eea8024'
env={**os.environ,'BRASSCLAW_EMBEDDED_PG_LISTEN_ADDRESSES':'127.0.0.1','PYTHONDONTWRITEBYTECODE':'1','BRASSCLAW_DISABLE_OS_KEYCHAIN':'1','BRASSCLAW_TEST_SOURCE_ROOT':str(ROOT)}
for key in ['BRASSCLAW_PG_URL','TEST_PG_URL','DATABASE_URL','PGHOST','PGPORT','PGUSER','PGDATABASE','PGPASSWORD','BRASSCLAW_MONTY_WORKER_PATH']:env.pop(key,None)
listing=subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,env=env,text=True);names=[x.removesuffix(': test') for x in listing.splitlines() if x.endswith(': test')];assert len(names)==1558
user=pwd.getpwuid(os.getuid());cases=[]
for index,suffix in enumerate(['::native_l01_acknowledged_revision_profiles_keep_bytes_nodes_pairs_after_reduction']):
 matches=[x for x in names if x.endswith(suffix)];assert len(matches)==1,matches;name=matches[0]
 tmp=TEMP/f'case-{index}';assert not tmp.exists();tmp.mkdir(mode=0o700)
 log=OUT/f'case-{index}.log';attempts=[];seen=set();applied=False;observations=set();monitor_errors=set();samples=[];start=time.monotonic()
 with log.open('x') as stream:
  child=subprocess.Popen([str(program),name,'--exact','--test-threads=1','--nocapture'],cwd=ROOT,env={**env,'TMPDIR':str(tmp)},stdout=stream,stderr=subprocess.STDOUT,start_new_session=True)
  try:
   while child.poll() is None:
    for pidfile in tmp.glob('*/data/postmaster.pid'):
     try:
      lines=pidfile.read_text().splitlines();pid=int(lines[0]);port=int(lines[3])
      if str(pidfile) in seen:continue
      identity=subprocess.check_output(['ps','-p',str(pid),'-o','uid=,command='],text=True,stderr=subprocess.DEVNULL).strip();assert identity.split()[0]==str(user.pw_uid) and str(pidfile.parent) in identity and 'postgres' in identity
      clients=list(pidfile.parent.parent.glob('bin/**/psql'));assert len(clients)==1;psql=clients[0];assert psql.is_file() and not psql.is_symlink() and psql.resolve().is_relative_to(tmp)
      prefix=[str(psql),'-X','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(port),'-U','brassclaw','-d','brassclaw_test','-At']
      ready=subprocess.run([*prefix,'-c',"SELECT to_regclass('brassclaw_monty_private_preparations') IS NOT NULL AND (SELECT max(version) FROM refinery_schema_history)=235"],capture_output=True,text=True,env={**env,'PGCONNECT_TIMEOUT':'1'})
      if ready.returncode or ready.stdout.strip()!='t':continue
      seen.add(str(pidfile))
      # Only the positively identified dedicated temporary cluster; log times, never SQL or parameters.
      with (pidfile.parent/'postgresql.conf').open('a') as config:
       config.write("\ntrack_functions='all'\nlog_duration=on\nlog_min_duration_statement=-1\nlog_statement='none'\nlog_min_error_statement='panic'\nlog_parameter_max_length=0\nlog_parameter_max_length_on_error=0\nlog_line_prefix='%m [%p] '\n")
      reload=subprocess.run([*prefix,'-c','SELECT pg_reload_conf()'],capture_output=True,text=True,env={**env,'PGCONNECT_TIMEOUT':'1'})
      assert reload.returncode==0 and reload.stdout.strip()=='t'
      change=subprocess.run(prefix,input="BEGIN; SET LOCAL lock_timeout='25ms'; SET LOCAL statement_timeout='1500ms';\n"+sql.read_text()+"\nCOMMIT;\n",capture_output=True,text=True,env={**env,'PGCONNECT_TIMEOUT':'1'})
      attempts.append({'pid':pid,'port':port,'private_data':str(pidfile.parent),'code':change.returncode,'stdout':change.stdout,'stderr':change.stderr,'psql_sha256':sha(psql)});applied=change.returncode==0
      (OUT/f'candidate-{index}.json').write_text(json.dumps(attempts,indent=2)+'\n')
     except (FileNotFoundError,IndexError,ValueError,subprocess.CalledProcessError):pass
     except (OSError,AssertionError) as error:monitor_errors.add(type(error).__name__)
    if applied:
     observed=subprocess.run([*prefix,'-c',"SELECT json_build_object('functions',(SELECT json_agg(json_build_array(funcname,calls,total_time,self_time)) FROM pg_stat_user_functions WHERE funcname IN ('verify_private_preparation_original','private_work_definition_envelope_valid','private_work_sha256_array','brassclaw_checked_preparation_policy_v1')),'active',(SELECT json_agg(json_build_array(pid,state,wait_event_type,wait_event,floor(1000*extract(epoch from clock_timestamp()-query_start)),CASE WHEN query LIKE 'INSERT INTO brassclaw_monty_private_preparations%' THEN 'private_definition_insert' WHEN query LIKE 'UPDATE brassclaw_turns%' THEN 'work_update' WHEN query LIKE '%brassclaw_monty_private_preparations%' THEN 'private_definition_read' ELSE 'other' END)) FROM pg_stat_activity WHERE datname=current_database() AND pid<>pg_backend_pid() AND state='active'))"],capture_output=True,text=True,env={**env,'PGCONNECT_TIMEOUT':'1'})
     if observed.returncode==0:
      samples.append({'seconds':time.monotonic()-start,'metadata':json.loads(observed.stdout)})
      (OUT/'function-and-statement-metadata.json').write_text(json.dumps(samples,indent=2)+'\n')
    for pglog in tmp.glob('*/data/log/postgresql-*.log'):
     try:
      with pglog.open('rb') as source:source.seek(max(0,pglog.stat().st_size-65536));tail=source.read().decode(errors='replace')
      observations.update(x[:500] for x in tail.splitlines() if 'pr3-guard-time:' in x or 'LOG:  duration:' in x or ' ERROR: ' in x or 'PL/pgSQL function verify_private_preparation_original' in x)
      (OUT/f'native-observations-{index}.json').write_text(json.dumps(sorted(observations),indent=2)+'\n')
     except FileNotFoundError:pass
    time.sleep(0.1)
  finally:
   # A diagnostic error never abandons the actual case or manufactures a stop.
   code=child.wait()
 ps=subprocess.run(['ps','-axo','pgid=,pid=,command='],capture_output=True,text=True,check=True);groups=[x.strip() for x in ps.stdout.splitlines() if x.split() and x.split()[0]==str(child.pid)]
 remaining=[x.strip() for x in ps.stdout.splitlines() if str(tmp) in x and len(x.split())>1 and x.split()[1]!=str(os.getpid())];pids=list(map(str,tmp.rglob('postmaster.pid')))
 settled=not groups and not remaining and not pids
 summaries=re.findall(r'test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',log.read_text(errors='replace'))
 parity=any('pr3-private-parity: 44 full native result/error pairs agree' in x for x in observations)
 case={'case':name,'exit_code':code,'seconds':time.monotonic()-start,'summaries':summaries,'log_sha256':sha(log),'candidate_attempts':attempts,'candidate_applied':applied,'native_observations':sorted(observations),'full_guard_parity_observed':parity,'monitor_errors':sorted(monitor_errors),'remaining_groups':groups,'remaining_processes':remaining,'remaining_postmasters':pids,'settled':settled,'passed':applied and settled and code==0 and summaries==[('1','0','0')]};cases.append(case)
 (OUT/'cases.json').write_text(json.dumps(cases,indent=2)+'\n');print(json.dumps(case),flush=True)
 if not case['passed']:print(log.read_text(errors='replace')[-8192:],flush=True)
 if not settled:break
verify_source()
assert sha(sql)==sql_hash and sha(program)==original['program_sha256'] and sha(worker)==original['worker_sha256']
report={'scope':'Diagnostic only: exact R1078 actual Linux library/worker and unchanged full L01 with cached native guard predicate values, cumulative guard timing LOG and duration-only/function-stat metadata on its own positively verified temporary PG. No payload/SQL parameter logging, test assertions, IO deadlines or policy predicates changed. No acceptance or final compiled migration claim.','compiled_head':original['head'],'program_sha256':sha(program),'worker_sha256':sha(worker),'sql_sha256':sql_hash,'inventory':len(names),'cases':cases,'passed':len(cases)==1 and all(x['passed'] for x in cases)}
if mode=='linux' and all(x['settled'] for x in cases):program.unlink();worker.unlink()
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
raise SystemExit(0 if report['passed'] else 1)
