#!/usr/bin/env python3
"""Existing manual publication owner: retire uncertain transactions and retain original credential effects."""
from pathlib import Path
import gzip,hashlib,json,os,re,shutil,subprocess,sys,time
ROOT=Path(__file__).resolve().parents[2]
BASE='d20cb058b2f1dbbab57622e04a8d51328df8446e'
OUT=ROOT/'target/manual-submit'
EXPECTED={'crates/brassclaw_reborn_composition/src/pg_auth_manual.rs': '850bd8abe72c21c019c067504d5b84e490bb32e28ec4d89de34999b908f535e5', 'crates/brassclaw_reborn_composition/src/pg_auth_manual_setup_tests.rs': 'efc6c48dbf70bf292e3bfd5e2c17c405eb8cb9681cabbc665048b57351bdab27'}
ALLOWED=set(EXPECTED)|{'.github/workflows/reborn-e2e.yml','scripts/ci/qualify-manual-submit.py'}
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
env={**os.environ,'BRASSCLAW_TEST_SOURCE_ROOT':str(ROOT),'RUST_LOG':'debug'}
for k in ['BRASSCLAW_PG_URL','TEST_PG_URL','DATABASE_URL','PGHOST','PGPORT','PGUSER','PGDATABASE','PGPASSWORD','BRASSCLAW_MONTY_WORKER_PATH']:env.pop(k,None)
listing=subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,env=env,text=True);inventory=[x.removesuffix(': test') for x in listing.splitlines() if x.endswith(': test')]
short=[]
for suffix in ['::native_manual_submit_held_commit_retires_connection_and_retains_publication', '::native_manual_setup_held_commit_retires_connection_and_retains_original_pair', '::native_manual_lost_commit_recovers_original_without_reselecting_a_newer_account', '::native_manual_actual_facade_never_recovers_a_changed_raw_input_as_latest_account', '::native_manual_occupied_output_rolls_back_new_original_without_cleanup_or_overwrite', '::native_manual_independent_changed_inputs_publish_exactly_one_winner']:
 matches=[name for name in inventory if name.endswith(suffix)];assert len(matches)==1,(suffix,matches);short.append(matches[0])
cases=[]
for index,name in enumerate(short):
 assert inventory.count(name)==1,name
 tmp=Path(os.environ['RUNNER_TEMP'])/f'pr3-manual-submit-{index}';assert not tmp.exists();tmp.mkdir(mode=0o700)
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
assert sha(program)==digest
report={'head':head,'base':BASE,'artifact':artifact,'program_sha256':digest,'source':EXPECTED,'source_unchanged':True,'inventory':len(inventory),'cases':cases,'passed':len(cases)==len(short) and all(c['passed'] and c['settled'] for c in cases)}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
raise SystemExit(0 if report['passed'] else 1)
