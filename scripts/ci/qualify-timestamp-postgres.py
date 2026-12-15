from pathlib import Path
import hashlib,json,os,re,shutil,subprocess,sys,tempfile
ROOT=Path(__file__).resolve().parents[2];OUT=ROOT/'target/timestamp-postgres-qualification'
EXPECTED={'crates/brassclaw_host_api/tests/support/timestamp_postgres_candidate.rs': '56f50b1bacb2bd3e179c5530dd789dce709dd16a5834061c57890add522c066a', 'crates/brassclaw_host_api/tests/timestamp_postgres_candidate.rs': '108f3757856a9a3aeb8a5a3098a3b2bb3623d4b95f294d0e232add936bdf0387', 'crates/brassclaw_host_api/Cargo.toml': '752c0ed92c5039a79dc04671ea96c2eb84a1d957d4b1c89dd485a7cc99f5e8b0', 'Cargo.lock': 'da44a552a7fad4f953ec73ec969a638f20a121313c517fbdf12b78d0fc0d1908', 'crates/brassclaw_host_api/src/lib.rs': '192d14cc5a007d01c032cd4f665810825bd6ed25c9e6e0f93f7e522124f95975', 'crates/brassclaw_host_api/src/audit.rs': '20a7fdb8c3a257be712c348be343fcd5f4b2be88cedd3718b258200b71f22877'}
def source():
 for p,h in EXPECTED.items():
  with (ROOT/p).open('rb') as f:assert hashlib.file_digest(f,'sha256').hexdigest()==h,p
 assert not subprocess.check_output(['git','diff','HEAD','--name-only'],cwd=ROOT)
def command(args,name,env=None):
 p=subprocess.Popen(args,cwd=ROOT,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,start_new_session=True)
 data,_=p.communicate()
 (OUT/name).write_bytes(data);print(data.decode(errors='replace'),flush=True)
 assert p.returncode==0,(name,p.returncode)
 try:os.killpg(p.pid,0)
 except ProcessLookupError:pass
 else:raise AssertionError('owned command group remains')
 return data
source()
if sys.argv[1:]==['--preflight']:
 print(json.dumps({'source':EXPECTED,'scope':'private binary PostgreSQL compatibility prerequisite only'}));raise SystemExit(0)
assert not OUT.exists();OUT.mkdir(parents=True)
command(['rustc','--version'],'rustc.log')
raw=command(['cargo','test','--locked','-p','brassclaw_host_api','--test','timestamp_postgres_candidate','--no-run','--message-format=json'],'compiler.log')
artifacts=[]
for line in raw.splitlines():
 try:x=json.loads(line)
 except ValueError:continue
 if x.get('reason')=='compiler-artifact' and x.get('target',{}).get('name')=='timestamp_postgres_candidate' and x.get('executable'):artifacts.append(x)
assert len(artifacts)==1
artifact=artifacts[0];program=Path(artifact['executable']);before=hashlib.file_digest(program.open('rb'),'sha256').hexdigest()
profile=artifact['profile'];assert profile['opt_level']=='1' and profile['debug_assertions'] and profile['overflow_checks']
listed=command([str(program),'--list'],'inventory.log').decode();names=re.findall(r'^([^ ]+): test$',listed,re.M)
assert sorted(names)==['actual_postgres_preserves_original_instants_and_historical_rows','postgres_binary_precision_range_and_refusal_match_original_driver']
env=dict(os.environ)
for key in list(env):
 if key in ['DATABASE_URL','BRASSCLAW_PG_URL','TEST_PG_URL'] or key.startswith('PG'):env.pop(key)
owned=Path(tempfile.mkdtemp(prefix='pr3-timestamp-postgres-r1171-',dir=os.environ['RUNNER_TEMP']));data=owned/'data';socket=owned/'socket';socket.mkdir(mode=0o700)
bindir=Path(subprocess.check_output(['pg_config','--bindir'],text=True).strip());assert (bindir/'initdb').is_file() and (bindir/'pg_ctl').is_file()
started=False;settled=False
try:
 command([str(bindir/'initdb'),'-D',str(data),'--username=runner','--no-locale','--encoding=UTF8','--auth=trust'],'initdb.log',env)
 started=True
 command([str(bindir/'pg_ctl'),'-D',str(data),'-l',str(owned/'postgres.log'),'-o',f"-k {socket} -p 5432 -c listen_addresses=''",'-w','start'],'postgres-start.log',env)
 env['PR3_TIMESTAMP_PG_SOCKET']=str(socket)
 result=command([str(program),'--nocapture','--test-threads=1'],'tests.log',env).decode()
 assert re.search(r'test result: ok\. 2 passed; 0 failed; 0 ignored;',result)
 assert 'binary comparisons: 150; range vectors: 13; malformed lengths: 10; wrong types: 4' in result
 assert 'actual PostgreSQL comparisons: 12; historical rows preserved: 12; server range refusals: 2' in result
finally:
 if started and (data/'postmaster.pid').exists():
  # Fast shutdown cleanly rolls back this isolated fixture's unfinished transactions.
  command([str(bindir/'pg_ctl'),'-D',str(data),'-m','fast','-w','stop'],'postgres-stop.log',env)
 probe=subprocess.run(['pgrep','-fa',str(owned)],capture_output=True,text=True)
 remaining=[x for x in probe.stdout.splitlines() if int(x.split()[0])!=os.getpid()]
 settled=not remaining and not (data/'postmaster.pid').exists() and probe.returncode in (0,1) and not probe.stderr
 (OUT/'cleanup.json').write_text(json.dumps({'owned':str(owned),'settled':settled,'remaining':remaining},indent=2)+'\n')
 if (owned/'postgres.log').exists():shutil.copy2(owned/'postgres.log',OUT/'postgres.log')
 assert settled,remaining
 shutil.rmtree(owned)
source();assert hashlib.file_digest(program.open('rb'),'sha256').hexdigest()==before
shutil.copy2(program,OUT/'actual-test-program')
report={'head':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),'source':EXPECTED,'artifact':artifact,'program_sha256':before,'names':names,'passed':2,'failed':0,'ignored':0,'binary_comparisons':150,'range_vectors':13,'malformed_lengths':10,'wrong_types':4,'actual_pg_comparisons':12,'historical_rows_preserved':12,'server_range_refusals':2,'owned_groups_and_pg_settled':settled,'scope':'Private PostgreSQL binary precision/range and real SQL preservation prerequisite; no public alias, clock/scheduler, checkpoint/downstream cutover or advisory-green acceptance.'}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
