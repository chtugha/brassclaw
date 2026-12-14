from pathlib import Path
import gzip,hashlib,json,os,re,shutil,subprocess,sys,time
ROOT=Path(__file__).resolve().parents[2];BASE='7621617abd089e1d10f44ab1deff12933ad71efe';OUT=ROOT/'target/manual-runtime-qualification';TMP=Path(os.environ['RUNNER_TEMP'])/'pr3-manual-runtime-r1120'
TEST='crates/brassclaw_reborn_composition/tests/webui_v2_product_auth_4201.rs'
EXPECTED='6bd731d8e884224d6da81a1261c5cf1fbe755e501519086a01665c82c2aa3f50'
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def git(*args):return subprocess.check_output(['git',*args],cwd=ROOT,text=True).strip()
subprocess.run(['git','merge-base','--is-ancestor',BASE,'HEAD'],cwd=ROOT,check=True)
assert not git('diff','HEAD','--name-only') and set(git('diff','--name-only',BASE,'HEAD').splitlines())=={TEST,'.github/workflows/reborn-e2e.yml','scripts/ci/qualify-manual-runtime.py'}
assert sha(ROOT/TEST)==EXPECTED
if sys.argv[1:]==['--preflight']:print(json.dumps({'preflight':'passed','base':BASE,'test_sha256':EXPECTED}));raise SystemExit(0)
assert not sys.argv[1:] and not TMP.exists();TMP.mkdir(mode=0o700)
source={p:sha(ROOT/p) for p in git('ls-files').splitlines() if (ROOT/p).is_file() and not (ROOT/p).is_symlink()}
messages=[]
for line in (OUT/'build.jsonl').read_text().splitlines():
 try:messages.append(json.loads(line))
 except json.JSONDecodeError:pass
assert [m for m in messages if m.get('reason')=='build-finished']==[{'reason':'build-finished','success':True}]
found=[m for m in messages if m.get('reason')=='compiler-artifact' and m.get('target',{}).get('name')=='webui_v2_product_auth_4201' and m.get('executable')];assert len(found)==1
artifact=found[0];program=Path(artifact['executable']);digest=sha(program);worker=ROOT/'target/debug/monty_worker';worker_digest=sha(worker)
assert program.resolve().is_relative_to(ROOT/'target') and artifact['profile']['opt_level']=='1' and artifact['profile']['debug_assertions'] and artifact['profile']['overflow_checks']
for p,name in [(program,'product-auth-http.gz'),(worker,'monty-worker.gz')]:
 with p.open('rb') as a,gzip.open(OUT/name,'wb',compresslevel=1) as b:shutil.copyfileobj(a,b)
env={**os.environ,'TMPDIR':str(TMP),'BRASSCLAW_TEST_SOURCE_ROOT':str(ROOT)}
for key in ['BRASSCLAW_PG_URL','TEST_PG_URL','DATABASE_URL','PGHOST','PGPORT','PGUSER','PGDATABASE','PGPASSWORD','BRASSCLAW_MONTY_WORKER_PATH']:env.pop(key,None)
names=[x.removesuffix(': test') for x in subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,env=env,text=True).splitlines() if x.endswith(': test')];assert len(names)==44 and names.count('native_manual_http_original_setup_and_reference_use_the_actual_factory_owner')==1
log=OUT/'tests.log';start=time.monotonic()
with log.open('x') as out:
 child=subprocess.Popen([str(program),'--test-threads=1','--nocapture'],cwd=ROOT,env=env,stdout=out,stderr=subprocess.STDOUT,start_new_session=True);code=child.wait()
ps=subprocess.check_output(['ps','-eo','pgid=,pid=,args='],text=True);groups=[x.strip() for x in ps.splitlines() if x.split() and x.split()[0]==str(child.pid)]
probe=subprocess.run(['pgrep','-fa',str(TMP)],capture_output=True,text=True);remaining=[x for x in probe.stdout.splitlines() if int(x.split()[0])!=os.getpid()];pids=list(map(str,TMP.rglob('postmaster.pid')));settled=not groups and not remaining and not pids and probe.returncode in (0,1) and not probe.stderr
summaries=re.findall(r'test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',log.read_text(errors='replace'));unchanged=all(sha(ROOT/p)==h for p,h in source.items()) and sha(program)==digest and sha(worker)==worker_digest
report={'scope':'All 44 actual product-auth HTTP cases, with native original setup on the complete acknowledged runtime; no production settings bypass','base':BASE,'head':git('rev-parse','HEAD'),'test_sha256':EXPECTED,'artifact':artifact,'program_sha256':digest,'worker_sha256':worker_digest,'inventory':len(names),'exit_code':code,'seconds':time.monotonic()-start,'summaries':summaries,'log_sha256':sha(log),'source_unchanged':unchanged,'remaining_groups':groups,'remaining_processes':remaining,'remaining_postmasters':pids,'settled':settled,'passed':code==0 and summaries==[('44','0','0')] and unchanged and settled}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
if code:print(log.read_text(errors='replace')[-10000:],flush=True)
raise SystemExit(0 if report['passed'] else 1)
