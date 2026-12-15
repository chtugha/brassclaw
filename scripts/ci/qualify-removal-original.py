#!/usr/bin/env python3
"""Existing installation-owner removal originals, progress, retention and actual abandoned COMMIT custody."""
from pathlib import Path
import gzip,hashlib,json,os,re,shutil,subprocess,sys,time
ROOT=Path(__file__).resolve().parents[2]
BASE='03270665ecc8872711c6feb19a0c6857908a42f8'
OUT=ROOT/'target/removal-originals'
EXPECTED={'crates/brassclaw_extensions/src/installations.rs': 'f02a9f6e2ee3cc79231b93fad4ed3e8a4b3a80d22bf47d4246bde445acf0f135', 'crates/brassclaw_extensions/src/lib.rs': '46edebe5083ea24a283630c63b71a01a6832be69d4b356254b8697d680c47a04', 'crates/brassclaw_extensions/src/pg_store.rs': '8e492080e7dd5916207fce9134a38e092be9a8cb9e0d197bc10a9b2075e07b36', 'crates/brassclaw_extensions/src/removals.rs': '8bb8176a9b54521a6203b6088e2aba2442de97fefe92a55bd194afb5cd51e58a', 'crates/brassclaw_extensions/src/pg_removals.rs': '3247c3d3abbe5b51ce81e083a4260888ec2a16c8296c17dfe2e41807395ab4e6', 'crates/brassclaw_extensions/tests/installations_contract.rs': '4005929e5a00dd24cbc555128dbf8fedec4e725555db43806dab9751bbff2de0', 'crates/brassclaw_pg/migrations/V238__extension_removal_originals.sql': '8a3f33ca39e01be338a3274b8ae141281aabe403226375e575b5421a5e55be27', 'crates/brassclaw_reborn_composition/src/extension_lifecycle.rs': 'f49891a58df5a67c04d8b3ee99d955231d0a53ce8ecf206ab2d6468d831a3fbd', 'crates/brassclaw_reborn_composition/src/retention_sweep.rs': 'c55070bd2c2a7be2ac6b9b636703712bd3500b2ee474bef73312b05e67b6230a', 'crates/brassclaw_reborn_composition/src/extension_removal_tests.rs': '5045619b62f48b274f22cb6120bf0cd6564173d2e82c0228102603039b63214e'}
ALLOWED=set(EXPECTED)|{'.github/workflows/reborn-e2e.yml','scripts/ci/qualify-removal-original.py'}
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
for suffix in ['::native_extension_removal_retains_original_across_progress_retention_and_reinstall', '::native_extension_removal_concurrent_claims_share_one_disabled_original', '::native_extension_removal_held_commit_preserves_original_and_retires_connection', '::native_installation_generation_upgrade_and_reinstall_fence', '::native_installation_generation_abandoned_commit_retires_one_connection_pool', '::native_pg_reinstall_restores_only_same_identity_and_pair_is_atomic']:
 matches=[name for name in inventory if name.endswith(suffix)];assert len(matches)==1,(suffix,matches);short.append(matches[0])
cases=[]
for index,name in enumerate(short):
 assert inventory.count(name)==1,name
 tmp=Path(os.environ['RUNNER_TEMP'])/f'pr3-removal-original-{index}';assert not tmp.exists();tmp.mkdir(mode=0o700)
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
