#!/usr/bin/env python3
"""Qualify the actual queue storage successor with default profiles and deadlines."""
from pathlib import Path
import gzip,hashlib,json,os,re,shutil,subprocess,sys,time
ROOT=Path(__file__).resolve().parents[2]
BASE='1bcbca6bd168621bf20b4f9741d1ab9a5ab66436'
OUT=ROOT/'target/integration-original-diagnostic'
ALLOWED={'crates/brassclaw_skills/Cargo.toml', 'scripts/ci/qualify-original-queue-storage.py', 'crates/brassclaw_reborn_composition/src/validation_review.rs', 'crates/brassclaw_skills/src/review_queue_binding.rs', '.github/workflows/reborn-tests.yml'}
EXPECTED={'crates/brassclaw_pg/migrations/V232__bounded_original_queue_binding_storage.sql': '83a2d8a3ca7db990770f21dcd9e156f55e7ccbbbfa4c9ebc7eecd79cccbad8df', 'crates/brassclaw_pg/migrations/V233__lossless_private_preparation_storage.sql': '5a0e9652fe9ed34908c5127bd4fbfd1c278844b4892f9509ed0e1bfa4359bcb5', 'crates/brassclaw_pg/migrations/V234__single_parse_component_revision_fields.sql': 'ee33307e50483a0c346cbc275c2221cd2620c591242b4631b10bf8e27cb118e7', 'crates/brassclaw_pg/src/migrations.rs': '6f36a6c812cf8534fd04f1b3d3d458acb18f4dec463cef45de25897b32a3777a', 'crates/brassclaw_pg/src/revision_fields_upgrade_tests.rs': '74d6e115b0867daacba080249a1b59e91a3d2df37b65b43fb2af39f79b5a6305', 'crates/brassclaw_pg/src/revision_fields_parity.sql': 'f46700adacf51b3925a3b8957c46bb0ca29ec5198985b55e4f17b882f42ffabc', 'crates/brassclaw_reborn_composition/src/original_queue_binding_tests.rs': '7f28fcd1e475d0e61602506a2e021e98bab8d048bab0499bedc42e28684f8c45', 'crates/brassclaw_skills/Cargo.toml': 'a06eba56d64bc1008b26c59a3349e325bbbc1912c10818f5b46dc6fc128197f3', 'crates/brassclaw_skills/src/review_queue_binding.rs': '0a4270f417c296dbdc4730d23b34467200522158877538801edb685850b60cfe', 'crates/brassclaw_reborn_composition/src/validation_review.rs': '331229feabe5620e9c81d54076b11804e2eb6fdfa2e5ceab2fec36e17632dddf'}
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
worker=ROOT/'target/debug/monty_worker';assert worker.is_file() and not worker.is_symlink();worker_hash=sha(worker)
with program.open('rb') as a,gzip.open(OUT/'composition-libtest.gz','wb',compresslevel=1) as b:shutil.copyfileobj(a,b)
with worker.open('rb') as a,gzip.open(OUT/'monty-worker.gz','wb',compresslevel=1) as b:shutil.copyfileobj(a,b)
env={**os.environ,'BRASSCLAW_TEST_SOURCE_ROOT':str(ROOT)}
for k in ['BRASSCLAW_PG_URL','TEST_PG_URL','DATABASE_URL','BRASSCLAW_MONTY_WORKER_PATH']:env.pop(k,None)
listing=subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,env=env,text=True);inventory=[x.removesuffix(': test') for x in listing.splitlines() if x.endswith(': test')]
short=['original_queue_storage_upgrade_preserves_binding_and_native_guard_refusals','original_queue_operator_create_retry_and_q2_historical_readback','original_queue_a_cannot_certify_b_or_changed_cas','original_queue_competing_authors_keep_one_atomic_original','original_queue_lost_commit_ack_reads_the_original_without_reinsert','original_queue_joint_context_is_retained_and_never_partially_graduated','original_queue_recipe_and_catalogue_create_preserve_complete_documents','original_queue_foreign_payload_and_historical_rows_fail_without_subject_allocation','original_queue_tool_skill_and_binding_capture_rejects_missing_and_mismatched_metadata','original_queue_escaped_source_near_revision_limit_roundtrips_without_seal_quota','runtime::tests::snapshot_policy_tests::native_l01_acknowledged_revision_profiles_keep_bytes_nodes_pairs_after_reduction']
cases=[]
for index,name in enumerate(short):
 name=('pg_review_submission::queue_tests::'+name) if not name.startswith('runtime::') else name;assert inventory.count(name)==1,name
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
assert sha(program)==digest and sha(worker)==worker_hash
report={'head':head,'base':BASE,'artifact':artifact,'program_sha256':digest,'worker_sha256':worker_hash,'source':EXPECTED,'source_unchanged':True,'inventory':len(inventory),'cases':cases,'passed':len(cases)==len(short) and all(c['passed'] and c['settled'] for c in cases)}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
raise SystemExit(0 if report['passed'] else 1)
