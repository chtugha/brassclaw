#!/usr/bin/env python3
"""Run actual selected integration targets without weakening their deadlines."""
from pathlib import Path
import gzip,hashlib,json,os,re,shutil,subprocess,sys,time
ROOT=Path(__file__).resolve().parents[2]
BASE='2fae393983eed7589c84c614a0967c29334f0b3c'
OUT=ROOT/'target/integration-original-diagnostic'
ALLOWED={'crates/brassclaw_conversations/src/filesystem_store.rs', 'scripts/ci/profile-integration-original.py', 'crates/brassclaw_conversations/src/traits.rs', 'crates/brassclaw_conversations/tests/filesystem_store_contract.rs', '.github/workflows/reborn-tests.yml', 'crates/brassclaw_conversations/src/memory.rs', 'crates/brassclaw_conversations/src/inbound.rs'}
EXPECTED={'crates/brassclaw_conversations/src/traits.rs': 'b10273a52a9ce76c535122634fbcc89cf51d66bbd700bc61daf36a2ccc71c4ed', 'crates/brassclaw_conversations/src/memory.rs': 'a634605718bbfa25c90c0d68ae3268ca4545dee8789ad708c3d2825242f42b5e', 'crates/brassclaw_conversations/src/filesystem_store.rs': '18ab5f49fb18dfaa965560081415addfbf346bc13016b5ef9160155d94cc02ad', 'crates/brassclaw_conversations/src/inbound.rs': 'e168e058dd8008031aabd4948c6e0869296e42e1f682a0bd5f935a4c00a55cde', 'crates/brassclaw_conversations/tests/filesystem_store_contract.rs': 'c6b8ceb24efbf01dd435369e8252bd16e5703dbed6f1b841e6c4e78cf60aed4e'}
subprocess.run(['git','merge-base','--is-ancestor',BASE,'HEAD'],cwd=ROOT,check=True)
assert not subprocess.check_output(['git','diff','HEAD','--name-only'],cwd=ROOT)
changes=subprocess.check_output(['git','diff','--name-only',BASE,'HEAD'],cwd=ROOT,text=True).splitlines()
assert set(changes)==ALLOWED,changes
head=subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip()
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
for path,digest in EXPECTED.items():assert sha(ROOT/path)==digest,path
if sys.argv[1:]==['--preflight']:
 print(json.dumps({'preflight':'passed','base':BASE,'head':head,'guarded_source_files':len(EXPECTED)}),flush=True);raise SystemExit(0)
assert not sys.argv[1:]
messages=[]
for line in (OUT/'build.jsonl').read_text().splitlines():
 try:messages.append(json.loads(line))
 except json.JSONDecodeError:pass
assert [m for m in messages if m.get('reason')=='build-finished']==[{'reason':'build-finished','success':True}]
artifacts={}
for target in ['trigger_poller_e2e']:
 found=[m for m in messages if m.get('reason')=='compiler-artifact' and m.get('manifest_path')==str(ROOT/'crates/brassclaw_reborn_composition/Cargo.toml') and m.get('target',{}).get('name')==target and m.get('target',{}).get('kind')==['test']]
 assert len(found)==1,(target,found)
 a=found[0];assert a['profile']['opt_level']=='1' and a['profile']['debug_assertions'] and a['profile']['overflow_checks']
 program=Path(a['executable']);assert program.is_file() and not program.is_symlink() and program.is_relative_to(ROOT/'target')
 artifacts[target]={'artifact':a,'sha256':sha(program),'bytes':program.stat().st_size}
worker=ROOT/'target/debug/monty_worker';assert worker.is_file() and not worker.is_symlink()
worker_sha=sha(worker)
for target,item in artifacts.items():
 with Path(item['artifact']['executable']).open('rb') as src,gzip.open(OUT/(target+'.gz'),'wb',compresslevel=1) as dst:shutil.copyfileobj(src,dst)
with worker.open('rb') as src,gzip.open(OUT/'monty_worker.gz','wb',compresslevel=1) as dst:shutil.copyfileobj(src,dst)
env={**os.environ,'BRASSCLAW_MONTY_WORKER_PATH':str(worker),'BRASSCLAW_TEST_SOURCE_ROOT':str(ROOT),'RUST_LOG':'debug'}
for key in ['BRASSCLAW_PG_URL','TEST_PG_URL','DATABASE_URL']:env.pop(key,None)
selected=[('trigger_poller_e2e', 'trigger_poller_drives_trusted_ingress_for_due_scheduled_trigger'), ('trigger_poller_e2e', 'builtin_trigger_create_pairs_creator_and_poller_submits_turn'), ('trigger_poller_e2e', 'trigger_conversation_pairing_returns_none_when_poller_disabled'), ('trigger_poller_e2e', 'trigger_poller_does_not_fire_trigger_with_future_next_run_at'), ('trigger_poller_e2e', 'trigger_poller_does_not_submit_turn_for_unpaired_actor'), ('trigger_poller_e2e', 'trigger_poller_fires_recurring_trigger_and_leaves_it_scheduled')]
cases=[]
for index,(target,name) in enumerate(selected):
 item=artifacts[target];program=Path(item['artifact']['executable'])
 listing=subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,env=env,text=True)
 inventory=[line.removesuffix(': test') for line in listing.splitlines() if line.endswith(': test')];assert inventory.count(name)==1
 tmp=Path(os.environ['RUNNER_TEMP'])/f'pr3-integration-{index}';assert not tmp.exists();tmp.mkdir(mode=0o700)
 log=OUT/f'case-{index}.log';start=time.monotonic();print('CASE',target,name,flush=True)
 with log.open('x') as stream:
  child=subprocess.Popen([str(program),name,'--exact','--test-threads=1','--nocapture'],cwd=ROOT,env={**env,'TMPDIR':str(tmp)},stdout=stream,stderr=subprocess.STDOUT,start_new_session=True)
  code=child.wait()
 ps=subprocess.run(['ps','-eo','pgid=,pid=,args='],capture_output=True,text=True,check=True)
 groups=[line.strip() for line in ps.stdout.splitlines() if line.split() and line.split()[0]==str(child.pid)]
 probe=subprocess.run(['pgrep','-fa',str(tmp)],capture_output=True,text=True)
 remaining=[line for line in probe.stdout.splitlines() if int(line.split()[0])!=os.getpid()]
 pids=list(map(str,tmp.rglob('postmaster.pid')))
 summaries=re.findall(r'test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',log.read_text(errors='replace'))
 settled=not groups and not remaining and not pids and probe.returncode in (0,1) and not probe.stderr
 case={'target':target,'case':name,'inventory':inventory,'exit_code':code,'seconds':time.monotonic()-start,'summaries':summaries,'log_sha256':sha(log),'remaining_groups':groups,'remaining_processes':remaining,'remaining_postmasters':pids,'settled':settled,'passed':code==0 and summaries==[('1','0','0')]}
 cases.append(case);(OUT/'cases.json').write_text(json.dumps(cases,indent=2)+'\n');print(json.dumps(case),flush=True)
 if not settled:break
 if not any(tmp.iterdir()):tmp.rmdir()
for path,digest in EXPECTED.items():assert sha(ROOT/path)==digest,path
for item in artifacts.values():assert sha(Path(item['artifact']['executable']))==item['sha256']
assert sha(worker)==worker_sha
report={'head':head,'base':BASE,'artifacts':artifacts,'worker_sha256':worker_sha,'source':EXPECTED,'source_unchanged':True,'cases':cases,'passed':len(cases)==len(selected) and all(c['passed'] and c['settled'] for c in cases)}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
raise SystemExit(0 if report['passed'] else 1)
