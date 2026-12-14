from pathlib import Path
import gzip,hashlib,json,os,pwd,re,shutil,subprocess,time
ROOT=Path(__file__).resolve().parents[2];OUT=ROOT/'target/prefix-completion-sequence';BASE='784dad7d6dc6c6455e50da1b10b39358660effa0';COMPILED='f2f311ace4fd0c19cadb7a7070f768a19621fc0a'
EXPECTED={'crates/brassclaw_reborn_composition/Cargo.toml': '58fa9e1eaff4a043438df6e12742ddf7bc7cf204fadb12886f162ea1546a3902', 'crates/brassclaw_reborn_composition/src/private_task_catalogue.rs': '16a2f6af25d2f9403142689e4842401139d8547bb90fc87fec1b8e1147fb6f9b', 'crates/brassclaw_reborn_composition/src/private_work_definition.rs': '219efa40bf2c939ed1581189bf82d30fed9e76ed9cedf6982ca556cf9e33b13e', 'crates/brassclaw_reborn_composition/src/qualified_source_work.rs': '96e47c055461ec2795564547c518f997f5123870ebf5f25636bc00a72c07bbb0', 'crates/brassclaw_reborn_composition/src/runtime/tests/qualified_source_review_tests.rs': 'c34cc060efb8d92836c31a5beae3a24d22ba79502e61cb09750413012e8151b0', 'crates/brassclaw_reborn_composition/src/validator_input_capture.rs': 'ecb3d79959a9b668957687d76b579e160164f740c2aff43b282ec05a93b0b104', 'crates/brassclaw_reborn_composition/src/pg_review_admission_source.rs': 'b4ad43e844406d533d59a68a12a9622ca23a9a8ae08703eb1dd731d6e6e97498', 'crates/brassclaw_pg/migrations/V235__unescaped_structural_capture_original.sql': '9d0178e2594d0c2784c3537a2f9c4468f1776c22418b5741c24dab4894d2484a', 'crates/brassclaw_reborn_composition/src/pg_review_submission.rs': '5114ab54bc671a78bec46725c7927bf96535f516079780e8d50e8d3634300356', 'crates/brassclaw_reborn_composition/src/qualified_pure_source_review.rs': '555ec6073646616e35c8f72dcdcdd28326aea7fb59ab473a199315306ba3596f', 'crates/brassclaw_reborn_composition/src/validation_review.rs': '37e869c92bdd197df62ce14e7a709fdd789b569f76f4072873cb6cd631815581'}
subprocess.run(['git','merge-base','--is-ancestor',BASE,'HEAD'],cwd=ROOT,check=True)
assert not subprocess.check_output(['git','diff','HEAD','--name-only'],cwd=ROOT)
assert set(subprocess.check_output(['git','diff','--name-only',BASE,'HEAD'],cwd=ROOT,text=True).splitlines())==set(EXPECTED)|{'.github/workflows/reborn-e2e.yml','scripts/ci/observe-prefix-sequence.py'}
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
for p,h in EXPECTED.items():assert sha(ROOT/p)==h,p
package=Path(os.environ['RUNNER_TEMP'])/'source-json-r1090';original=json.loads((package/'result.json').read_text());assert original['head']==COMPILED and original['source']==EXPECTED and original['source_unchanged']
profile=original['artifact']['profile'];assert profile['opt_level']=='1' and profile['debug_assertions'] and profile['overflow_checks']
assert not OUT.exists();OUT.mkdir(parents=True)
program=OUT/'composition-libtest';worker=OUT/'monty_worker'
for name,dest,digest in [('composition-libtest.gz',program,original['program_sha256']),('monty-worker.gz',worker,original['worker_sha256'])]:
 with gzip.open(package/name,'rb') as src,dest.open('xb') as dst:shutil.copyfileobj(src,dst)
 dest.chmod(0o755);assert sha(dest)==digest
u=shutil.disk_usage(OUT);assert u.free>=max(15*1024**3,(u.total+9)//10)+1_000_000_000
env={**os.environ,'BRASSCLAW_EMBEDDED_PG_LISTEN_ADDRESSES':'127.0.0.1','PYTHONDONTWRITEBYTECODE':'1','RUST_LOG':'debug','BRASSCLAW_TEST_SOURCE_ROOT':str(ROOT)}
for key in ['BRASSCLAW_PG_URL','TEST_PG_URL','DATABASE_URL','PGHOST','PGPORT','PGUSER','PGDATABASE','PGPASSWORD','PGOPTIONS','BRASSCLAW_MONTY_WORKER_PATH']:env.pop(key,None)
listing=subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,env=env,text=True);names=[x.removesuffix(': test') for x in listing.splitlines() if x.endswith(': test')];assert len(names)==original['inventory']
user=pwd.getpwuid(os.getuid());cases=[]
suffixes=['::native_generation_qualification_preserves_configured_slots_and_original_executor',
 '::native_authored_catalogue_activates_validated_usage_without_revalidation',
 '::prepare_private_validator_pg_commit_ack_loss_reads_back_without_replay',
 '::reconciler_defers_when_qualified_selection_absent',
 '::actual_delivery_commit_ack_loss_reads_original_in_read_only_snapshot_without_replay']
selected=[]
for suffix in suffixes:
 matches=[name for name in names if name.endswith(suffix)];assert len(matches)==1;(selected.append(matches[0]))
assert selected==sorted(selected)
for index,name in enumerate(['shared-process original completion sequence']):
 tmp=Path(os.environ['RUNNER_TEMP'])/f'pr3-prefix-completion-sequence-r1098-{index}';assert not tmp.exists();tmp.mkdir(mode=0o700)
 log=OUT/f'case-{index}.log';identities={};observations=[];errors=set();start=time.monotonic();print('CASE',name,flush=True)
 with log.open('x') as out:
  child=subprocess.Popen([str(program),*selected,'--exact','--test-threads=1','--nocapture'],cwd=ROOT,env={**env,'TMPDIR':str(tmp)},stdout=out,stderr=subprocess.STDOUT,start_new_session=True)
  try:
   while child.poll() is None:
    for pidfile in tmp.glob('*/data/postmaster.pid'):
     try:
      lines=pidfile.read_text().splitlines();pid=int(lines[0]);port=int(lines[3])
      identity=subprocess.check_output(['ps','-p',str(pid),'-o','uid=,args='],text=True,stderr=subprocess.DEVNULL).strip();assert identity.split()[0]==str(user.pw_uid) and str(pidfile.parent) in identity and 'postgres' in identity
      clients=list(pidfile.parent.parent.glob('bin/**/psql'));assert len(clients)==1;psql=clients[0];assert psql.is_file() and not psql.is_symlink() and psql.resolve().is_relative_to(tmp)
      prefix=[str(psql),'-X','-v','ON_ERROR_STOP=1','-h','127.0.0.1','-p',str(port),'-U','brassclaw','-d','brassclaw_test','-At'];observer_env={**env,'PGCONNECT_TIMEOUT':'1','PGOPTIONS':'-c statement_timeout=500'}
      ready=subprocess.run([*prefix,'-c',"SELECT to_regclass('brassclaw_monty_private_deliveries') IS NOT NULL"],capture_output=True,text=True,env=observer_env)
      if ready.returncode or ready.stdout.strip()!='t':continue
      identities[str(pidfile)]={'pid':pid,'port':port,'private_data':str(pidfile.parent),'psql_sha256':sha(psql)}
      # Fixed read-only metadata, never payloads, caller SQL, test mutations,
      # dispatch, cancellation, global settings or deadline changes.
      query="""BEGIN READ ONLY; SELECT jsonb_build_object('work',w.work_id,'status',w.status,'attempts',w.private_claim_attempts,
       'prepared',w.private_definition_checksum IS NOT NULL,'admitted',w.private_admission_run IS NOT NULL,
       'terminals',(SELECT count(*) FROM brassclaw_monty_private_terminals t WHERE t.work_id=w.work_id),
       'deliveries',(SELECT count(*) FROM brassclaw_monty_private_deliveries d WHERE d.work_id=w.work_id),
       'admissions',(SELECT jsonb_agg(a.phase) FROM brassclaw_monty_task_admissions a WHERE a.run_id=w.execution_run_id),
       'invocations',(SELECT jsonb_agg(jsonb_build_object('id',i.invocation_id,'phase',i.phase)) FROM brassclaw_monty_tool_invocations i WHERE i.run_id=w.execution_run_id),
       'backend_waits',(SELECT jsonb_agg(jsonb_build_object('state',state,'wait_type',wait_event_type,'wait',wait_event)) FROM pg_stat_activity WHERE datname=current_database() AND pid<>pg_backend_pid()))
       FROM brassclaw_turns w WHERE w.prefix_job_id IS NOT NULL; COMMIT;"""
      result=subprocess.run([*prefix,'-c',query],capture_output=True,text=True,env=observer_env)
      if result.returncode==0:
       observations.extend({'elapsed_seconds':round(time.monotonic()-start,3),'state':json.loads(x)} for x in result.stdout.splitlines() if x.startswith('{'))
       (OUT/f'work-state-{index}.json').write_text(json.dumps(observations,indent=2)+'\n')
     except (FileNotFoundError,IndexError,ValueError,subprocess.CalledProcessError):pass
     except (OSError,AssertionError) as error:errors.add(type(error).__name__)
    time.sleep(1)
  finally:code=child.wait()
 ps=subprocess.run(['ps','-eo','pgid=,pid=,args='],capture_output=True,text=True,check=True);groups=[x.strip() for x in ps.stdout.splitlines() if x.split() and x.split()[0]==str(child.pid)]
 probe=subprocess.run(['pgrep','-fa',str(tmp)],capture_output=True,text=True);remaining=[x for x in probe.stdout.splitlines() if int(x.split()[0])!=os.getpid()];pids=list(map(str,tmp.rglob('postmaster.pid')));settled=not groups and not remaining and not pids and probe.returncode in (0,1) and not probe.stderr
 text=log.read_text(errors='replace');summaries=re.findall(r'test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',text)
 case={'case':name,'selected_cases':selected,'exit_code':code,'seconds':time.monotonic()-start,'summaries':summaries,'log_sha256':sha(log),'private_instance_identities':list(identities.values()),'samples':len(observations),'monitor_errors':sorted(errors),'remaining_groups':groups,'remaining_processes':remaining,'remaining_postmasters':pids,'settled':settled,'passed':code==0 and summaries==[('5','0','0')] and settled};cases.append(case)
 (OUT/'cases.json').write_text(json.dumps(cases,indent=2)+'\n');print(json.dumps(case),flush=True)
 if not case['passed']:print(text[-12000:],flush=True)
 if not settled:break
for p,h in EXPECTED.items():assert sha(ROOT/p)==h,p
assert sha(program)==original['program_sha256'] and sha(worker)==original['worker_sha256']
report={'scope':'Exact archived R1090 default-profile actual library/worker; Five unchanged genuine cases in one Rust process and their original CI order, including the observed Catalogue and private-delivery predecessors before the original10/30-second completion waits. Independent model oracle. This bounded sequence investigates shared-process state; it is not the complete CI partition. Fixed read-only scoped PostgreSQL metadata; no SQL interception, policy change, assertion change or program rebuild.','compiled_head':COMPILED,'observer_head':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),'program_sha256':sha(program),'worker_sha256':sha(worker),'source':EXPECTED,'source_unchanged':True,'inventory':len(names),'cases':cases,'passed':len(cases)==1 and all(c['passed'] and c['samples'] and not c['monitor_errors'] for c in cases)}
if all(c['settled'] for c in cases):program.unlink();worker.unlink()
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True);raise SystemExit(0 if report['passed'] else 1)
