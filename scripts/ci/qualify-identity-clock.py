#!/usr/bin/env python3
"""Qualify maintained identity clock wire bytes through actual file and PostgreSQL resolver callers."""
from pathlib import Path
import gzip,hashlib,json,os,re,shutil,subprocess,sys,time
ROOT=Path(__file__).resolve().parents[2]
BASE='996c6b98513727e8879f1770bd02a9e0e9ad1126'
OUT=ROOT/'target/identity-clock-qualification'
EXPECTED={'Cargo.lock': 'c93849fdad8c84fe314264253c654ac07b1064adacc60e9bdf813d6ee25700d5', 'crates/brassclaw_reborn_identity/Cargo.toml': 'be9825320d6e834f4c365acd82ec8ef71b91821d54e08e0205b423c341aba5ac', 'crates/brassclaw_reborn_identity/src/lib.rs': '02485042d9cf3852799fcaabaf877aac2bbc8a93b08a66cf123f2edb4d649085', 'crates/brassclaw_reborn_identity/src/filesystem_store.rs': 'fa1d754e63c27c46af3ef6729b8e10d92e8f824740e49f153fa14b2ceb1d3bf2', 'crates/brassclaw_reborn_identity/src/pg_store.rs': '7813b24c7dc18b55e8bee648910bc825760a5e0fbf5779e02d863f9e66b64f59', 'crates/brassclaw_reborn_identity/src/timestamp.rs': 'b73b151791a7c74c65a65355f91bf1372e97e74aa676dc7bf6c48a4c5a1ce05e', 'crates/brassclaw_reborn_composition/src/runtime.rs': 'b6d59919aceddd789b6607f14e7c913f8179c68382bf99a87f7473934887e7bb', 'crates/brassclaw_reborn_composition/src/runtime/tests/identity_clock_tests.rs': '49996f4a6318582486a1fc7dcb313a06b5ef2f3b0575c8237318fae88b510cca'}
ALLOWED=set(EXPECTED)|{'.github/workflows/reborn-e2e.yml','scripts/ci/qualify-identity-clock.py','scripts/ci/qualify-resource-timezone.py'}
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
identity_messages=[]
for line in (OUT/'identity-build.jsonl').read_text().splitlines():
 try:identity_messages.append(json.loads(line))
 except json.JSONDecodeError:pass
identity_art=[m for m in identity_messages if m.get('reason')=='compiler-artifact' and m.get('manifest_path')==str(ROOT/'crates/brassclaw_reborn_identity/Cargo.toml') and m.get('profile',{}).get('test') and m.get('executable')]
assert len(identity_art)==1
identity_results=[]
for artifact in identity_art:
 profile=artifact['profile'];assert profile['opt_level']=='1' and profile['debug_assertions'] and profile['overflow_checks']
 program=Path(artifact['executable']);assert program.is_file() and not program.is_symlink() and program.resolve().is_relative_to(ROOT/'target');digest=sha(program)
 label=artifact['target']['name']
 with program.open('rb') as a,gzip.open(OUT/(label+'.gz'),'wb',compresslevel=1) as b:shutil.copyfileobj(a,b)
 listing=subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,text=True);names=[x.removesuffix(': test') for x in listing.splitlines() if x.endswith(': test')]
 assert names and len(names)==len(set(names))
 with (OUT/(label+'.log')).open('x') as out:code=subprocess.run([str(program),'--test-threads=1','--no-capture'],cwd=ROOT,stdout=out,stderr=subprocess.STDOUT).returncode
 log=(OUT/(label+'.log')).read_text(errors='replace');summaries=re.findall(r'test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',log)
 result={'artifact':artifact,'program_sha256':digest,'inventory_names':names,'summaries':summaries,'exit_code':code,'log_sha256':sha(OUT/(label+'.log')),'passed':code==0 and summaries==[(str(len(names)),'0','0')]};identity_results.append(result)
 print(json.dumps({'identity_target':label,'summaries':summaries,'passed':result['passed']}),flush=True)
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
for suffix in ['::native_identity_clock_keeps_pg_wire_and_historical_records']:
 matches=[name for name in inventory if name.endswith(suffix)];assert len(matches)==1,(suffix,matches);short.append(matches[0])
cases=[]
for index,name in enumerate(short):
 assert inventory.count(name)==1,name
 tmp=Path(os.environ['RUNNER_TEMP'])/f'pr3-identity-clock-{index}';assert not tmp.exists();tmp.mkdir(mode=0o700)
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
report={'head':head,'base':BASE,'artifact':artifact,'program_sha256':digest,'worker_sha256':worker_digest,'source':EXPECTED,'source_unchanged':True,'inventory':len(inventory),'identity_results':identity_results,'cases':cases,'passed':len(cases)==len(short) and all(c['passed'] and c['settled'] for c in cases)}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
raise SystemExit(0 if report['passed'] else 1)
