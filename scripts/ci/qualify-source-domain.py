#!/usr/bin/env python3
"""Actual native Source domain reuse, guard parity, tracked upgrade and original custody."""
from pathlib import Path
import gzip,hashlib,json,os,re,shutil,subprocess,sys,time
ROOT=Path(__file__).resolve().parents[2]
BASE='b039c84d34c59156bea3f42527c2d6447855fa6e'
OUT=ROOT/'target/source-domain'
EXPECTED={'crates/brassclaw_pg/migrations/V237__private_source_domain_metadata.sql': '0fa11d668eec7687b635bb50245ea05f23804808d9b6735299dd932a0381fa00', 'crates/brassclaw_reborn_composition/src/qualified_source_work.rs': 'df379a5e65f86b0c08cad2b5e5fa60710768f1f0228b370f66d17c8f74531f91', 'crates/brassclaw_reborn_composition/src/validation_review.rs': 'ba7e4983f828f373378a3c3b8c966bd8d39b2cb0d811de859bcb220b9a2e28bc', 'crates/brassclaw_reborn_composition/src/private_task_catalogue.rs': 'e30539ed840cc0ef02de64eba465c5956d36f81bf75bd456551c7d9df61b2f14', 'crates/brassclaw_reborn_composition/src/runtime/tests/snapshot_policy_tests.rs': '5408a5781de10455928762d865cce9fa893725df9c0253f066f67a77ec1e5b0a', 'crates/brassclaw_reborn_composition/src/runtime/tests/source_definition_guard_tests.rs': '38e5b952fe7f01cc16b8d442f670021773d9a3ac037abb3ea6981adecf076c05'}
ALLOWED=set(EXPECTED)|{'.github/workflows/reborn-e2e.yml','scripts/ci/qualify-source-domain.py'}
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
worker=ROOT/'target/debug/monty_worker';assert worker.is_file() and not worker.is_symlink();worker_digest=sha(worker)
with worker.open('rb') as a,gzip.open(OUT/'monty-worker.gz','wb',compresslevel=1) as b:shutil.copyfileobj(a,b)
env={**os.environ,'BRASSCLAW_TEST_SOURCE_ROOT':str(ROOT),'RUST_LOG':'debug'}
for k in ['BRASSCLAW_PG_URL','TEST_PG_URL','DATABASE_URL','PGHOST','PGPORT','PGUSER','PGDATABASE','PGPASSWORD','BRASSCLAW_MONTY_WORKER_PATH']:env.pop(k,None)
listing=subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,env=env,text=True);inventory=[x.removesuffix(': test') for x in listing.splitlines() if x.endswith(': test')]
short=[]
for suffix in ['::native_l01_acknowledged_revision_profiles_keep_bytes_nodes_pairs_after_reduction', '::native_source_domain_metadata_upgrade_preserves_originals_and_guard_refusals', '::native_qualified_joint_source_reaches_existing_worker_without_pure_approval', '::native_qualified_pure_source_rejects_swapped_subject_base_and_dependency', '::native_qualified_pure_source_atomic_submit_and_original_readback', '::native_qualified_pure_source_cancel_or_lost_native_delivery_never_passes', '::native_qualified_pure_source_restore_preserves_original_preparation', '::native_qualified_pure_source_upgrade_preserves_v1_and_rejects_unqualified_v2', '::native_source_pending_original_reconciles_without_wake_or_producer_and_seals_once', '::native_source_cancelled_unsealed_original_never_becomes_ready', '::private_prefix_v207_to_v209_upgrade_checks_real_originals_and_both_native_terminals', '::native_private_digest_upgrade_preserves_originals_and_null_binary_semantics']:
 matches=[name for name in inventory if name.endswith(suffix)];assert len(matches)==1,(suffix,matches);short.append(matches[0])
cases=[]
for index,name in enumerate(short):
 assert inventory.count(name)==1,name
 tmp=Path(os.environ['RUNNER_TEMP'])/f'pr3-source-domain-{index}';assert not tmp.exists();tmp.mkdir(mode=0o700)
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
