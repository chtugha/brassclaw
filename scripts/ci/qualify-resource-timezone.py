#!/usr/bin/env python3
"""Qualify maintained calendar bounds and actual in-memory, file and PostgreSQL ledgers."""
from pathlib import Path
import gzip,hashlib,json,os,re,shutil,subprocess,sys,time
ROOT=Path(__file__).resolve().parents[2]
BASE='e822eb4fa0ad35a71c9b3ae9749bceeff01e4592'
OUT=ROOT/'target/resource-timezone-qualification'
EXPECTED={'Cargo.lock': '51323228858f00e6508a609cf4fc17be7cd774336333baa759855420f382a3fb', 'Cargo.toml': '1823cd0f341b3040b92da60f0421a45dd4763d20b73322e6072f5c1e8059e718', 'crates/brassclaw_resources/Cargo.toml': '80cf1a4b04873065415b4e5557624bbb53de08297c0f06b0eb87a1ff35951930', 'crates/brassclaw_resources/src/period.rs': '94c9990c4fd0db989c8531bedaa5bd1c1c78c20022ad08ee6e7052269d8c62d8', 'crates/brassclaw_resources/src/lib.rs': 'a0b6d0520e4bb3900023fffc7bc48d5055db06f62e3a1f3aba0ea89e152d8855', 'crates/brassclaw_resources/tests/resource_governor_contract.rs': '698b72c9d704f47986aa625c80902c560cc6f501712a6ded5580bba8b6340486', 'crates/brassclaw_resources/tests/support/calendar_timezone_contract.rs': '4619771bf1d0d3d51f8a917871eaf369493ccdf0c9551802a24471feba1b7f49', 'crates/brassclaw_reborn_composition/src/runtime/tests/resource_store_settings_tests.rs': '03383da4359ae415c8d600f0b984cddb656e6f781c67442169f6f036304bf825'}
ALLOWED=set(EXPECTED)|{'.github/workflows/reborn-e2e.yml','scripts/ci/qualify-resource-timezone.py'}
subprocess.run(['git','merge-base','--is-ancestor',BASE,'HEAD'],cwd=ROOT,check=True)
assert not subprocess.check_output(['git','diff','HEAD','--name-only'],cwd=ROOT)
changes=subprocess.check_output(['git','diff','--name-only',BASE,'HEAD'],cwd=ROOT,text=True).splitlines();assert set(changes)==ALLOWED,changes
head=subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip()
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
for p,h in EXPECTED.items():assert sha(ROOT/p)==h,p
if sys.argv[1:] in [['--preflight'],['--verify-source']]:
 print(json.dumps({'preflight':'passed','base':BASE,'head':head,'source_files':len(EXPECTED)}),flush=True);raise SystemExit(0)
assert not sys.argv[1:]
resource_messages=[]
for line in (OUT/'resources-build.jsonl').read_text().splitlines():
 try:resource_messages.append(json.loads(line))
 except json.JSONDecodeError:pass
resource_art=[m for m in resource_messages if m.get('reason')=='compiler-artifact' and m.get('manifest_path')==str(ROOT/'crates/brassclaw_resources/Cargo.toml') and m.get('profile',{}).get('test') and m.get('executable')]
assert len(resource_art)==2
resource_results=[]
for artifact in resource_art:
 profile=artifact['profile'];assert profile['opt_level']=='1' and profile['debug_assertions'] and profile['overflow_checks']
 program=Path(artifact['executable']);assert program.is_file() and not program.is_symlink() and program.resolve().is_relative_to(ROOT/'target');digest=sha(program)
 label=artifact['target']['name']
 with program.open('rb') as a,gzip.open(OUT/(label+'.gz'),'wb',compresslevel=1) as b:shutil.copyfileobj(a,b)
 listing=subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,text=True);names=[x.removesuffix(': test') for x in listing.splitlines() if x.endswith(': test')]
 assert names and len(names)==len(set(names))
 with (OUT/(label+'.log')).open('x') as out:code=subprocess.run([str(program),'--test-threads=1','--no-capture'],cwd=ROOT,stdout=out,stderr=subprocess.STDOUT).returncode
 log=(OUT/(label+'.log')).read_text(errors='replace');summaries=re.findall(r'test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',log)
 result={'artifact':artifact,'program_sha256':digest,'inventory_names':names,'summaries':summaries,'exit_code':code,'log_sha256':sha(OUT/(label+'.log')),'passed':code==0 and summaries==[(str(len(names)),'0','0')]};resource_results.append(result)
 print(json.dumps({'resource_target':label,'summaries':summaries,'passed':result['passed']}),flush=True)
 if not result['passed']:print(log[-8000:],flush=True)
 assert result['passed'] and sha(program)==digest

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
worker=ROOT/'target/debug/monty_worker';assert worker.is_file() and not worker.is_symlink();worker_digest=sha(worker)
with worker.open('rb') as a,gzip.open(OUT/'monty-worker.gz','wb',compresslevel=1) as b:shutil.copyfileobj(a,b)
env={**os.environ,'BRASSCLAW_TEST_SOURCE_ROOT':str(ROOT),'RUST_LOG':'debug'}
for k in ['BRASSCLAW_PG_URL','TEST_PG_URL','DATABASE_URL','PGHOST','PGPORT','PGUSER','PGDATABASE','PGPASSWORD','BRASSCLAW_MONTY_WORKER_PATH']:env.pop(k,None)
listing=subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,env=env,text=True);inventory=[x.removesuffix(': test') for x in listing.splitlines() if x.endswith(': test')]
short=[]
for suffix in ['::native_resource_store_deadline_is_live_captured_and_survives_owner_shutdown', '::native_resource_status_avoids_writes_but_commits_real_period_rollover', '::native_resource_cap_edits_preserve_windows_and_advance_expired_ledgers', '::native_resource_aggregate_representation_is_atomic_and_retained', '::native_resource_calendar_bounds_errors_retain_postgres_ledger']:
 matches=[name for name in inventory if name.endswith(suffix)];assert len(matches)==1,(suffix,matches);short.append(matches[0])
cases=[]
for index,name in enumerate(short):
 assert inventory.count(name)==1,name
 tmp=Path(os.environ['RUNNER_TEMP'])/f'pr3-resource-timezone-{index}';assert not tmp.exists();tmp.mkdir(mode=0o700)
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
report={'head':head,'base':BASE,'artifact':artifact,'program_sha256':digest,'worker_sha256':worker_digest,'source':EXPECTED,'source_unchanged':True,'inventory':len(inventory),'resource_results':resource_results,'cases':cases,'passed':len(cases)==len(short) and all(c['passed'] and c['settled'] for c in cases)}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
raise SystemExit(0 if report['passed'] else 1)
