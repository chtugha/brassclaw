#!/usr/bin/env python3
"""Actual bounded queue-read reduction with full native original/refusal checks."""
from pathlib import Path
import gzip,hashlib,json,os,re,shutil,subprocess,sys,time
ROOT=Path(__file__).resolve().parents[2]
BASE='b2a628022c9870bfcee8dfc5a6970101f396e2a1'
OUT=ROOT/'target/queue-agreement'
EXPECTED={'crates/brassclaw_skills/src/review_queue_binding.rs': '3623920cda7353b4df030237c52e8616783137324820e4c8111b1d37a9be232a', 'crates/brassclaw_reborn_composition/src/original_queue_binding_tests.rs': 'd280d70683e11957c629e847f62e81483627bf0f363caecf2218c50157c63c3e'}
ALLOWED=set(EXPECTED)|{'.github/workflows/reborn-e2e.yml','scripts/ci/qualify-queue-agreement.py'}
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
def test_artifact(file,package):
 messages=[]
 for line in (OUT/file).read_text().splitlines():
  try:messages.append(json.loads(line))
  except json.JSONDecodeError:pass
 assert [m for m in messages if m.get('reason')=='build-finished']==[{'reason':'build-finished','success':True}]
 found=[m for m in messages if m.get('reason')=='compiler-artifact' and m.get('manifest_path')==str(ROOT/f'crates/{package}/Cargo.toml') and m.get('target',{}).get('kind')==['lib'] and m.get('profile',{}).get('test')]
 assert len(found)==1
 artifact=found[0];profile=artifact['profile'];assert profile['opt_level']=='1' and profile['debug_assertions'] and profile['overflow_checks']
 return artifact
skills=test_artifact('skills-build.jsonl','brassclaw_skills')
skills_program=Path(skills['executable']);skills_digest=sha(skills_program)
with skills_program.open('rb') as a,gzip.open(OUT/'skills-libtest.gz','wb',compresslevel=1) as b:shutil.copyfileobj(a,b)
with (OUT/'skills-codec.log').open('x') as out:
 unit=subprocess.run([str(skills_program),'review_submission_store::queue::encoding_tests::','--test-threads=1','--nocapture'],cwd=ROOT,stdout=out,stderr=subprocess.STDOUT)
unit_text=(OUT/'skills-codec.log').read_text();print(unit_text,flush=True)
assert unit.returncode==0 and re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;',unit_text)==[('3','0','0')]
(OUT/'skills-result.json').write_text(json.dumps({'artifact':skills,'program_sha256':skills_digest,'source':EXPECTED,'passed':True},indent=2)+'\n')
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
for suffix in ['::original_queue_escaped_source_near_revision_limit_roundtrips_without_seal_quota', '::original_queue_compact_carrier_retains_large_original_without_duplicate_storage', '::original_queue_agreement_ignores_only_actual_only_fields', '::original_queue_v1_projection_inventories_every_current_class_column', '::original_queue_a_cannot_certify_b_or_changed_cas', '::original_queue_storage_upgrade_preserves_binding_and_native_guard_refusals', '::original_queue_operator_create_retry_and_q2_historical_readback', '::original_queue_two_changed_roots_require_both_current_projections', '::original_queue_lost_commit_ack_reads_the_original_without_reinsert', '::original_queue_tool_skill_and_binding_capture_rejects_missing_and_mismatched_metadata']:
 matches=[name for name in inventory if name.endswith(suffix)];assert len(matches)==1,(suffix,matches);short.append(matches[0])
cases=[]
for index,name in enumerate(short):
 assert inventory.count(name)==1,name
 tmp=Path(os.environ['RUNNER_TEMP'])/f'pr3-queue-agreement-{index}';assert not tmp.exists();tmp.mkdir(mode=0o700)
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
assert sha(skills_program)==skills_digest
report={'head':head,'base':BASE,'artifact':artifact,'program_sha256':digest,'source':EXPECTED,'source_unchanged':True,'inventory':len(inventory),'cases':cases,'passed':len(cases)==len(short) and all(c['passed'] and c['settled'] for c in cases)}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
raise SystemExit(0 if report['passed'] else 1)
