#!/usr/bin/env python3
"""Qualify exact original structural JSON carriage through native Source Work."""
from pathlib import Path
import gzip,hashlib,json,os,re,shutil,subprocess,sys,time
ROOT=Path(__file__).resolve().parents[2]
BASE='784dad7d6dc6c6455e50da1b10b39358660effa0'
OUT=ROOT/'target/source-json-checked-qualification'
EXPECTED={'crates/brassclaw_reborn_composition/Cargo.toml': '58fa9e1eaff4a043438df6e12742ddf7bc7cf204fadb12886f162ea1546a3902', 'crates/brassclaw_reborn_composition/src/private_task_catalogue.rs': '16a2f6af25d2f9403142689e4842401139d8547bb90fc87fec1b8e1147fb6f9b', 'crates/brassclaw_reborn_composition/src/private_work_definition.rs': '219efa40bf2c939ed1581189bf82d30fed9e76ed9cedf6982ca556cf9e33b13e', 'crates/brassclaw_reborn_composition/src/qualified_source_work.rs': '96e47c055461ec2795564547c518f997f5123870ebf5f25636bc00a72c07bbb0', 'crates/brassclaw_reborn_composition/src/runtime/tests/qualified_source_review_tests.rs': 'c34cc060efb8d92836c31a5beae3a24d22ba79502e61cb09750413012e8151b0', 'crates/brassclaw_reborn_composition/src/validator_input_capture.rs': 'ecb3d79959a9b668957687d76b579e160164f740c2aff43b282ec05a93b0b104', 'crates/brassclaw_reborn_composition/src/pg_review_admission_source.rs': 'b4ad43e844406d533d59a68a12a9622ca23a9a8ae08703eb1dd731d6e6e97498', 'crates/brassclaw_pg/migrations/V235__unescaped_structural_capture_original.sql': '9d0178e2594d0c2784c3537a2f9c4468f1776c22418b5741c24dab4894d2484a', 'crates/brassclaw_reborn_composition/src/pg_review_submission.rs': '5114ab54bc671a78bec46725c7927bf96535f516079780e8d50e8d3634300356', 'crates/brassclaw_reborn_composition/src/qualified_pure_source_review.rs': '555ec6073646616e35c8f72dcdcdd28326aea7fb59ab473a199315306ba3596f', 'crates/brassclaw_reborn_composition/src/validation_review.rs': '37e869c92bdd197df62ce14e7a709fdd789b569f76f4072873cb6cd631815581'}
ALLOWED=set(EXPECTED)|{'.github/workflows/reborn-e2e.yml','scripts/ci/qualify-source-json-checked.py'}
subprocess.run(['git','merge-base','--is-ancestor',BASE,'HEAD'],cwd=ROOT,check=True)
assert not subprocess.check_output(['git','diff','HEAD','--name-only'],cwd=ROOT)
changes=subprocess.check_output(['git','diff','--name-only',BASE,'HEAD'],cwd=ROOT,text=True).splitlines();assert set(changes)==ALLOWED,changes
head=subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip()
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
for p,h in EXPECTED.items():assert sha(ROOT/p)==h,p
if sys.argv[1:]==['--preflight']:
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
worker=ROOT/'target/debug/monty_worker';assert worker.is_file() and not worker.is_symlink();worker_digest=sha(worker)
with worker.open('rb') as a,gzip.open(OUT/'monty-worker.gz','wb',compresslevel=1) as b:shutil.copyfileobj(a,b)
env={**os.environ,'BRASSCLAW_TEST_SOURCE_ROOT':str(ROOT),'RUST_LOG':'debug'}
for k in ['BRASSCLAW_PG_URL','TEST_PG_URL','DATABASE_URL','PGHOST','PGPORT','PGUSER','PGDATABASE','PGPASSWORD','BRASSCLAW_MONTY_WORKER_PATH']:env.pop(k,None)
listing=subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,env=env,text=True);inventory=[x.removesuffix(': test') for x in listing.splitlines() if x.endswith(': test')]
short=[]
for suffix in ['::structural_json_capture_retains_exact_lexeme_and_complete_wire_bounds', '::native_l01_acknowledged_revision_profiles_keep_bytes_nodes_pairs_after_reduction', '::native_qualified_pure_source_restore_preserves_original_preparation', '::native_source_pending_original_reconciles_without_wake_or_producer_and_seals_once', '::native_source_cancelled_unsealed_original_never_becomes_ready', '::private_validator_v207_to_v209_upgrade_preserves_original_and_native_q1']:
 matches=[name for name in inventory if name.endswith(suffix)];assert len(matches)==1,(suffix,matches);short.append(matches[0])
cases=[]
for index,name in enumerate(short):
 assert inventory.count(name)==1,name
 tmp=Path(os.environ['RUNNER_TEMP'])/f'pr3-queue-storage-{index}';assert not tmp.exists();tmp.mkdir(mode=0o700)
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
report={'head':head,'base':BASE,'artifact':artifact,'program_sha256':digest,'worker_sha256':worker_digest,'source':EXPECTED,'source_unchanged':True,'inventory':len(inventory),'cases':cases,'passed':len(cases)==len(short) and all(c['passed'] and c['settled'] for c in cases)}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
raise SystemExit(0 if report['passed'] else 1)
