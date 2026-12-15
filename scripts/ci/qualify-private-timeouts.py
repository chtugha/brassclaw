#!/usr/bin/env python3
"""Existing manual publication owner: retire uncertain transactions and retain original credential effects."""
from pathlib import Path
import gzip,hashlib,json,os,re,shutil,subprocess,sys,time
ROOT=Path(__file__).resolve().parents[2]
BASE='03270665ecc8872711c6feb19a0c6857908a42f8'
OUT=ROOT/'target/private-timeouts'
EXPECTED={'crates/brassclaw_reborn_composition/src/runtime/test_pg.rs': '59e0a3861762a019ca98c770ffed9031a985d8ef35b33d962d234fff1d4ba42b', 'crates/brassclaw_reborn_composition/src/runtime/tests/pure_behavior_aggregate_tests.rs': 'c2410f11475846cd631c6c6c35e6f0d26d3691f62d7d48b02997f94874cfedb8', 'crates/brassclaw_reborn_composition/src/runtime/tests/private_delivery_tests.rs': 'bcd3bd94126a9fb708651825fc8f1214cf40d2608fb40be2e95fbb008475cec7'}
ALLOWED=set(EXPECTED)|{'.github/workflows/reborn-e2e.yml','scripts/ci/qualify-private-timeouts.py'}
subprocess.run(['git','merge-base','--is-ancestor',BASE,'HEAD'],cwd=ROOT,check=True)
assert not subprocess.check_output(['git','diff','HEAD','--name-only'],cwd=ROOT)
changes=subprocess.check_output(['git','diff','--no-renames','--name-only',BASE,'HEAD'],cwd=ROOT,text=True).splitlines();assert set(changes)==ALLOWED,changes
head=subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip()
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
for p,h in EXPECTED.items():assert sha(ROOT/p)==h,p
if sys.argv[1:] in [['--preflight'],['--verify-source']]:
 print(json.dumps({'preflight':'passed','base':BASE,'head':head,'source_files':len(EXPECTED)}),flush=True);raise SystemExit(0)
assert not sys.argv[1:]
messages=[]
for line in (OUT/'build.jsonl').read_text().splitlines():
 try:messages.append(json.loads(line))
 except json.JSONDecodeError:pass
assert [m for m in messages if m.get('reason')=='build-finished']==[{'reason':'build-finished','success':True}]
found=[m for m in messages if m.get('reason')=='compiler-artifact' and m.get('manifest_path')==str(ROOT/'crates/brassclaw_reborn_composition/Cargo.toml') and m.get('target',{}).get('kind')==['lib'] and m.get('profile',{}).get('test')]
assert len(found)==1
artifact=found[0];profile=artifact['profile'];assert profile['opt_level']=='1' and profile['debug_assertions'] and profile['overflow_checks']
program=Path(artifact['executable']);assert program.is_file() and not program.is_symlink() and program.resolve().is_relative_to(ROOT/'target');digest=sha(program)
with program.open('rb') as a,gzip.open(OUT/'composition-libtest.gz','wb',compresslevel=1) as b:shutil.copyfileobj(a,b)
worker_messages=[]
for line in (OUT/'worker-build.jsonl').read_text().splitlines():
 try:worker_messages.append(json.loads(line))
 except json.JSONDecodeError:pass
assert [m for m in worker_messages if m.get('reason')=='build-finished']==[{'reason':'build-finished','success':True}]
worker_artifacts=[m for m in worker_messages if m.get('reason')=='compiler-artifact' and m.get('manifest_path')==str(ROOT/'crates/brassclaw_monty_host/Cargo.toml') and m.get('target',{}).get('name')=='monty_worker' and m.get('executable') and not m.get('profile',{}).get('test')]
assert len(worker_artifacts)==1
worker_artifact=worker_artifacts[0];worker=Path(worker_artifact['executable']);assert worker.is_file() and not worker.is_symlink() and worker.resolve().is_relative_to(ROOT/'target');worker_digest=sha(worker)
with worker.open('rb') as a,gzip.open(OUT/'monty-worker.gz','wb',compresslevel=1) as b:shutil.copyfileobj(a,b)
env={**os.environ,'BRASSCLAW_TEST_SOURCE_ROOT':str(ROOT),'RUST_LOG':'debug'}
for k in ['BRASSCLAW_PG_URL','TEST_PG_URL','DATABASE_URL','PGHOST','PGPORT','PGUSER','PGDATABASE','PGPASSWORD']:env.pop(k,None)
env['BRASSCLAW_MONTY_WORKER_PATH']=str(worker)
listing=subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,env=env,text=True);inventory=[x.removesuffix(': test') for x in listing.splitlines() if x.endswith(': test')]
short=[]
for suffix in ['::native_original_behavior_plan_bounds_complete_case_sets_before_copying', '::private_delivery_cold_process_reads_only_original_ack', '::native_original_behavior_plan_refuses_borrowed_cases_and_conflicting_plans', '::private_delivery_lost_commit_ack_does_not_reexecute_source_compiler']:
 matches=[name for name in inventory if name.endswith(suffix)];assert len(matches)==1,(suffix,matches);short.append(matches[0])
cases=[]
for index,name in enumerate(short):
 assert inventory.count(name)==1,name
 tmp=Path(os.environ['RUNNER_TEMP'])/f'pr3-private-timeouts-{index}';assert not tmp.exists();tmp.mkdir(mode=0o700)
 log=OUT/f'case-{index}.log';start=time.monotonic();print('CASE',name,flush=True)
 with log.open('x') as out:
  child=subprocess.Popen([str(program),name,'--exact','--test-threads=1','--nocapture'],cwd=ROOT,env={**env,'TMPDIR':str(tmp)},stdout=out,stderr=subprocess.STDOUT,start_new_session=True);code=child.wait()
 ps=subprocess.run(['ps','-eo','pgid=,pid=,args='],capture_output=True,text=True,check=True);groups=[x.strip() for x in ps.stdout.splitlines() if x.split() and x.split()[0]==str(child.pid)]
 probe=subprocess.run(['pgrep','-fa',str(tmp)],capture_output=True,text=True);remaining=[x for x in probe.stdout.splitlines() if int(x.split()[0])!=os.getpid()];pids=list(map(str,tmp.rglob('postmaster.pid')))
 summaries=re.findall(r'test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',log.read_text(errors='replace'));settled=not groups and not remaining and not pids and probe.returncode in (0,1) and not probe.stderr
 case={'case':name,'exit_code':code,'seconds':time.monotonic()-start,'summaries':summaries,'log_sha256':sha(log),'remaining_groups':groups,'remaining_processes':remaining,'remaining_postmasters':pids,'settled':settled,'passed':code==0 and summaries==[('1','0','0')]};cases.append(case)
 if not case['passed']:print(log.read_text(errors='replace')[-8192:],flush=True)
 (OUT/'cases.json').write_text(json.dumps(cases,indent=2)+'\n');print(json.dumps(case),flush=True)
 if not settled:break
 if not any(tmp.iterdir()):tmp.rmdir()
for p,h in EXPECTED.items():assert sha(ROOT/p)==h,p
assert sha(program)==digest and sha(worker)==worker_digest
report={'head':head,'base':BASE,'artifact':artifact,'program_sha256':digest,'worker_artifact':worker_artifact,'worker_program_sha256':worker_digest,'source':EXPECTED,'source_unchanged':True,'inventory':len(inventory),'cases':cases,'passed':len(cases)==len(short) and all(c['passed'] and c['settled'] for c in cases)}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
raise SystemExit(0 if report['passed'] else 1)
