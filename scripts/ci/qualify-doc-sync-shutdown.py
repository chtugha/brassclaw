#!/usr/bin/env python3
"""Qualify owned doc-sync subscriptions and affected actual runtime lifecycles."""
from pathlib import Path
import gzip,hashlib,json,os,re,shutil,subprocess,sys,time
ROOT=Path(__file__).resolve().parents[2]
BASE='178811716b9067f779a064a115cdaffe7704704d'
OUT=ROOT/'target/integration-original-diagnostic'
ALLOWED={'crates/brassclaw_reborn_composition/src/factory.rs', 'crates/brassclaw_reborn_composition/src/input.rs', 'crates/brassclaw_reborn_composition/src/runtime.rs', 'crates/brassclaw_reborn_composition/src/doc_sync_watcher.rs', 'scripts/ci/qualify-doc-sync-shutdown.py', 'crates/brassclaw_reborn_composition/src/webui.rs', 'crates/brassclaw_reborn_composition/src/doc_sync_owner.rs', '.github/workflows/reborn-tests.yml', 'crates/brassclaw_reborn_composition/src/doc_sync_owner_tests.rs'}
EXPECTED={'crates/brassclaw_reborn_composition/src/factory.rs': '49bfcf40fb8316af4818358d6c04e5f76a7e1446b3dcc3d89f1f76adea38b86e', 'crates/brassclaw_reborn_composition/src/input.rs': 'ea492210a525c93079f200cd9b01bbd16026fc790c8a85301a3bb1a1abc803d7', 'crates/brassclaw_reborn_composition/src/runtime.rs': 'b52d65da8aee4fffe8540c4cecb8ce9fc4047fcff8116248e7f4532a112ca822', 'crates/brassclaw_reborn_composition/src/webui.rs': '3ef2842aa79f5ef4d7ab47b7c982d9f8b13c3278d2019eb8028a6feb5ed08a16', 'crates/brassclaw_reborn_composition/src/doc_sync_watcher.rs': 'a75963b5c191217230fcb21884f4ad0b947a212c86e54f01d2646c3a1f2d0ddf', 'crates/brassclaw_reborn_composition/src/doc_sync_owner.rs': '47cbd01850155f7e4b4d520b73db04ca29827a660b856f0462f392cf3ae2318b', 'crates/brassclaw_reborn_composition/src/doc_sync_owner_tests.rs': '02b62b215626e2a11705bfcfd386f76921695efd17906a36811414843a696a23'}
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
env={**os.environ,'BRASSCLAW_TEST_SOURCE_ROOT':str(ROOT),'RUST_LOG':'debug'}
for k in ['BRASSCLAW_PG_URL','TEST_PG_URL','DATABASE_URL','BRASSCLAW_MONTY_WORKER_PATH']:env.pop(k,None)
listing=subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,env=env,text=True);inventory=[x.removesuffix(': test') for x in listing.splitlines() if x.endswith(': test')]
short=['doc_sync_watcher::owner::tests::native_doc_sync_reuses_configured_listener_and_drains_both_event_sources','runtime::tests::provider_boot_tests::native_startup_restores_sempai_before_ingress_without_webui','runtime::tests::authored_catalogue_tests::native_authored_catalogue_activates_validated_usage_without_revalidation']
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
 (OUT/'cases.json').write_text(json.dumps(cases,indent=2)+'\n');print(json.dumps(case),flush=True)
 if not settled:break
 if not any(tmp.iterdir()):tmp.rmdir()
for p,h in EXPECTED.items():assert sha(ROOT/p)==h,p
assert sha(program)==digest and sha(worker)==worker_hash
report={'head':head,'base':BASE,'artifact':artifact,'program_sha256':digest,'worker_sha256':worker_hash,'source':EXPECTED,'source_unchanged':True,'inventory':len(inventory),'cases':cases,'passed':len(cases)==len(short) and all(c['passed'] and c['settled'] for c in cases)}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
raise SystemExit(0 if report['passed'] else 1)
