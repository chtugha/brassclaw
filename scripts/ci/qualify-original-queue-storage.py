#!/usr/bin/env python3
"""Qualify the actual queue storage successor with default profiles and deadlines."""
from pathlib import Path
import gzip,hashlib,json,os,re,shutil,subprocess,sys,time
ROOT=Path(__file__).resolve().parents[2]
BASE='577aa78f91225c7ae25b2b2aeaf697dab4d5d895'
OUT=ROOT/'target/queue-storage-qualification'
ALLOWED={'scripts/ci/qualify-original-queue-storage.py', 'crates/brassclaw_reborn_composition/src/original_queue_binding_tests.rs', '.github/workflows/reborn-tests.yml', 'crates/brassclaw_pg/migrations/V232__bounded_original_queue_binding_storage.sql', 'crates/brassclaw_reborn_composition/src/original_queue_guard_parity.sql', 'crates/brassclaw_reborn_composition/src/credential_cleanup_custody_tests.rs', 'crates/brassclaw_reborn_composition/src/pg_review_submission.rs', 'crates/brassclaw_reborn_composition/src/validation_review.rs', 'crates/brassclaw_reborn_composition/src/pg_review_submission_io.rs'}
EXPECTED={'crates/brassclaw_pg/migrations/V232__bounded_original_queue_binding_storage.sql': 'f405fd4268c519d5ef05e2bf05872213738a4f575d21fcb3d919b6d169d24931', 'crates/brassclaw_reborn_composition/src/original_queue_binding_tests.rs': 'd79bc0d760e80a9fe765ef5ac2e32ff4151dab85745faad5d215353cb07f483d', 'crates/brassclaw_reborn_composition/src/original_queue_guard_parity.sql': 'dd9c34f9b94484198274f8c75f9dd45491e9300dd926916e9fba1758b0075f2f', 'crates/brassclaw_reborn_composition/src/pg_review_submission.rs': 'd2b6b3f00eb82e9b3135a1ccfe33d09f2f9015f6d527bc01a4e208cf1dd7b02a', 'crates/brassclaw_reborn_composition/src/pg_review_submission_io.rs': '7e4c0f0fe81c1c78add3f966c7414a0e7c7bf68a45ce280a65a1522dd72c144e', 'crates/brassclaw_reborn_composition/src/validation_review.rs': '4fa1e8b6ca17ee07eecc3335294efa128cd4d726d82939d8742c0fd612d3009f', 'crates/brassclaw_reborn_composition/src/credential_cleanup_custody_tests.rs': '8fab225565db242f0399ab7be2ca0be3ecf7d8a50fd3038c336e6b443c0582bb'}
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
env={**os.environ,'BRASSCLAW_TEST_SOURCE_ROOT':str(ROOT)}
for k in ['BRASSCLAW_PG_URL','TEST_PG_URL','DATABASE_URL','BRASSCLAW_MONTY_WORKER_PATH']:env.pop(k,None)
listing=subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,env=env,text=True);inventory=[x.removesuffix(': test') for x in listing.splitlines() if x.endswith(': test')]
short=['original_queue_storage_upgrade_preserves_binding_and_native_guard_refusals','original_queue_operator_create_retry_and_q2_historical_readback','original_queue_a_cannot_certify_b_or_changed_cas','original_queue_competing_authors_keep_one_atomic_original','original_queue_lost_commit_ack_reads_the_original_without_reinsert','original_queue_joint_context_is_retained_and_never_partially_graduated','original_queue_recipe_and_catalogue_create_preserve_complete_documents','original_queue_foreign_payload_and_historical_rows_fail_without_subject_allocation','original_queue_tool_skill_and_binding_capture_rejects_missing_and_mismatched_metadata','original_queue_escaped_source_near_revision_limit_roundtrips_without_seal_quota']
cases=[]
for index,name in enumerate(short):
 name='pg_review_submission::queue_tests::'+name;assert inventory.count(name)==1,name
 tmp=Path(os.environ['RUNNER_TEMP'])/f'pr3-queue-storage-{index}';assert not tmp.exists();tmp.mkdir(mode=0o700)
 log=OUT/f'case-{index}.log';start=time.monotonic();print('CASE',name,flush=True)
 with log.open('x') as out:
  child=subprocess.Popen([str(program),name,'--exact','--test-threads=1','--nocapture'],cwd=ROOT,env={**env,'TMPDIR':str(tmp)},stdout=out,stderr=subprocess.STDOUT,start_new_session=True);code=child.wait()
 ps=subprocess.run(['ps','-eo','pgid=,pid=,args='],capture_output=True,text=True,check=True);groups=[x.strip() for x in ps.stdout.splitlines() if x.split() and x.split()[0]==str(child.pid)]
 probe=subprocess.run(['pgrep','-fa',str(tmp)],capture_output=True,text=True);remaining=[x for x in probe.stdout.splitlines() if int(x.split()[0])!=os.getpid()];pids=list(map(str,tmp.rglob('postmaster.pid')))
 summaries=re.findall(r'test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',log.read_text(errors='replace'));settled=not groups and not remaining and not pids and probe.returncode in (0,1) and not probe.stderr
 case={'case':name,'exit_code':code,'seconds':time.monotonic()-start,'summaries':summaries,'log_sha256':sha(log),'remaining_groups':groups,'remaining_processes':remaining,'remaining_postmasters':pids,'settled':settled,'passed':code==0 and summaries==[('1','0','0')]};cases.append(case)
 (OUT/'cases.json').write_text(json.dumps(cases,indent=2)+'\n');print(json.dumps(case),flush=True)
 if not settled:break
 if not any(tmp.iterdir()):tmp.rmdir()
for p,h in EXPECTED.items():assert sha(ROOT/p)==h,p
assert sha(program)==digest
report={'head':head,'base':BASE,'artifact':artifact,'program_sha256':digest,'source':EXPECTED,'source_unchanged':True,'inventory':len(inventory),'cases':cases,'passed':len(cases)==len(short) and all(c['passed'] and c['settled'] for c in cases)}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
raise SystemExit(0 if report['passed'] else 1)
