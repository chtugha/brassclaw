#!/usr/bin/env python3
"""Qualify compact original queue storage, strict legacy readers and actual PostgreSQL custody."""
from pathlib import Path
import gzip,hashlib,json,os,re,shutil,subprocess,sys,time
ROOT=Path(__file__).resolve().parents[2]
BASE='38adec33ae90df0dc4d62bc8e74df5f4b2fbec3c'
OUT=ROOT/'target/compact-queue-qualification'
EXPECTED={'crates/brassclaw_skills/src/review_queue_binding.rs': '5f86c5ebce1bebee8d0d08d0ebd8eb10239fa1aeb57d22588e3b74fa259ef055', 'crates/brassclaw_pg/migrations/V236__compact_original_queue_carrier.sql': '449d8feea4dd9dd74d3a63e6d7b2e308315e9eed90f671cfebb5b48288d7a69f', 'crates/brassclaw_reborn_composition/src/original_queue_binding_tests.rs': '58495665a0d3032487ba3f24db7dac6c6db7adea51433a181e14cd2eb2c415ad', 'crates/brassclaw_reborn_composition/src/original_queue_guard_parity.sql': 'ef3a444b922e18fcd1d8a574bb9e3d33b76ae9c99b2b057dcaf473c834a1fb8b'}
ALLOWED=set(EXPECTED)|{'.github/workflows/reborn-e2e.yml','scripts/ci/qualify-clipboard.py','scripts/ci/qualify-compact-queue.py'}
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
codec_messages=[]
for line in (OUT/'skills-build.jsonl').read_text().splitlines():
 try:codec_messages.append(json.loads(line))
 except json.JSONDecodeError:pass
codec_art=[m for m in codec_messages if m.get('reason')=='compiler-artifact' and m.get('manifest_path')==str(ROOT/'crates/brassclaw_skills/Cargo.toml') and m.get('profile',{}).get('test') and m.get('executable')]
assert len(codec_art)==1
codec_results=[]
for artifact in codec_art:
 profile=artifact['profile'];assert profile['opt_level']=='1' and profile['debug_assertions'] and profile['overflow_checks']
 program=Path(artifact['executable']);assert program.is_file() and not program.is_symlink() and program.resolve().is_relative_to(ROOT/'target');digest=sha(program)
 label=artifact['target']['name']
 with program.open('rb') as a,gzip.open(OUT/(label+'.gz'),'wb',compresslevel=1) as b:shutil.copyfileobj(a,b)
 listing=subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,text=True);names=[x.removesuffix(': test') for x in listing.splitlines() if x.endswith(': test')]
 assert names and len(names)==len(set(names))
 selected=[n for n in names if n.startswith('review_submission_store::queue::encoding_tests::')];assert len(selected)==2,selected
 with (OUT/(label+'.log')).open('x') as out:code=subprocess.run([str(program),'review_submission_store::queue::encoding_tests::','--test-threads=1','--no-capture'],cwd=ROOT,stdout=out,stderr=subprocess.STDOUT).returncode
 log=(OUT/(label+'.log')).read_text(errors='replace');summaries=re.findall(r'test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',log)
 result={'artifact':artifact,'program_sha256':digest,'inventory_names':names,'summaries':summaries,'exit_code':code,'log_sha256':sha(OUT/(label+'.log')),'passed':code==0 and summaries==[(str(len(selected)),'0','0')]};codec_results.append(result)
 print(json.dumps({'codec_target':label,'summaries':summaries,'passed':result['passed']}),flush=True)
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
short=[name for name in inventory if name.startswith('pg_review_submission::queue_tests::')];assert len(short)>=20,short
cases=[]
for index,name in enumerate(short):
 assert inventory.count(name)==1,name
 tmp=Path(os.environ['RUNNER_TEMP'])/f'pr3-compact-queue-{index}';assert not tmp.exists();tmp.mkdir(mode=0o700)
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
report={'head':head,'base':BASE,'artifact':artifact,'program_sha256':digest,'worker_sha256':worker_digest,'source':EXPECTED,'source_unchanged':True,'inventory':len(inventory),'codec_results':codec_results,'cases':cases,'passed':len(cases)==len(short) and all(c['passed'] and c['settled'] for c in cases)}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
raise SystemExit(0 if report['passed'] else 1)
