#!/usr/bin/env python3
"""Private actual native finish cancellation, unchanged containment, review reconciliation and no-replay qualification."""
from pathlib import Path
import gzip,hashlib,json,os,re,shutil,subprocess,sys,time
ROOT=Path(__file__).resolve().parents[2]
BASE='b9cd7be9129c486144ea0684be995dedd32cc37c'
OUT=ROOT/'target/finish-cancellation'
EXPECTED={'crates/brassclaw_monty_host/src/service.rs': 'e34774d297e0ededeae33c0e0c969a4682c58e726558a2b073ea442b3d582ca9', 'crates/brassclaw_monty_host/README.md': '679fa6c71f054a2233452f5a762223689bb0a976872b604df77b4d58cce312f8', 'crates/brassclaw_reborn_composition/src/global_recipe_ports.rs': '3f1a648946ab2a50ddfaf5a3a32189c24b7a9fb13991212420c663576489a651', 'crates/brassclaw_reborn_composition/src/completed_turn_review/backend.rs': '6a3ffc2d31cf59e918b76c10c7b1e622eeb8ae7d70772f14e9d166aca60e9716', 'crates/brassclaw_reborn_composition/src/completed_turn_review/ports.rs': 'f35c5c1d5eaa501a02749717f612e51b6d086f6826b0aa92eca90bc618741c9e', 'crates/brassclaw_engine/orchestrator/global_mode.py': 'e9e09ea0e49c7782f9c46854e79552d81294c93e44478c89197445a03e9ff01f', 'crates/brassclaw_reborn_composition/src/runtime/tests/private_work_admission_tests.rs': '6c13674f0c50975730fdf4cb48327a5103457d7e79cbc220d4fd9686306ae380', 'crates/brassclaw_reborn_composition/src/runtime/tests/private_work_finish_cancel.rs': 'e533fdc20af98f5410cacbad8b029383d8716572f096953740fe0be741d87d8a'}
ALLOWED=set(EXPECTED)|{'.github/workflows/reborn-e2e.yml','scripts/ci/qualify-finish-cancellation.py'}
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
for suffix in ['::native_cancel_during_accepted_finish_keeps_effects_and_same_vm', '::native_startup_restores_sempai_before_ingress_without_webui', '::private_same_id_capture_race_ready_reconstruction_and_worker_fallback_keep_original_bytes', '::private_cancel_before_submit_and_running_native_task_keep_exact_terminals', '::private_prefix_v207_to_v209_upgrade_checks_real_originals_and_both_native_terminals', '::native_private_structure_recipe_joins_original_inventory_definitions_contracts_and_sealed_observer', '::native_private_pure_structure_recipe_checks_all_exports_and_hidden_host_calls', '::native_qualified_pure_source_atomic_submit_and_original_readback', '::native_post_turn_review_uses_global_service_and_retains_unreviewed_candidates', '::native_review_reconciliation_retains_response_after_lost_write_without_replay', '::native_review_reconciliation_preserves_partial_batch_without_completion_or_replay', '::native_post_turn_review_uses_qualified_prefix_and_retains_original_wire']:
 matches=[name for name in inventory if name.endswith(suffix)];assert len(matches)==1,(suffix,matches);short.append(matches[0])
cases=[]
for index,name in enumerate(short):
 assert inventory.count(name)==1,name
 tmp=Path(os.environ['RUNNER_TEMP'])/f'pr3-finish-cancellation-{index}';assert not tmp.exists();tmp.mkdir(mode=0o700)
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
