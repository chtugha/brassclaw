from pathlib import Path
import hashlib,json,os,re,shutil,subprocess,sys
ROOT=Path(__file__).resolve().parents[2];OUT=ROOT/'target/timestamp-postgres-binary-qualification'
EXPECTED={'crates/brassclaw_host_api/tests/support/timestamp_postgres_candidate.rs': '56f50b1bacb2bd3e179c5530dd789dce709dd16a5834061c57890add522c066a', 'crates/brassclaw_host_api/tests/timestamp_postgres_candidate.rs': 'e0153575f56b3c12028edf8c7aa1a656b609b364642d7b25cb99c25102e101e7', 'crates/brassclaw_host_api/Cargo.toml': '752c0ed92c5039a79dc04671ea96c2eb84a1d957d4b1c89dd485a7cc99f5e8b0', 'Cargo.lock': 'da44a552a7fad4f953ec73ec969a638f20a121313c517fbdf12b78d0fc0d1908', 'crates/brassclaw_host_api/src/lib.rs': '192d14cc5a007d01c032cd4f665810825bd6ed25c9e6e0f93f7e522124f95975', 'crates/brassclaw_host_api/src/audit.rs': '20a7fdb8c3a257be712c348be343fcd5f4b2be88cedd3718b258200b71f22877'}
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
result=command([str(program),'postgres_binary_precision_range_and_refusal_match_original_driver','--exact','--nocapture','--test-threads=1'],'tests.log').decode()
assert re.search(r'test result: ok\. 1 passed; 0 failed; 0 ignored;',result)
assert 'binary comparisons: 150; range vectors: 13; malformed lengths: 10; wrong types: 4' in result
assert 'matched original decode refusals: 1' in result
settled=True
source();assert hashlib.file_digest(program.open('rb'),'sha256').hexdigest()==before
shutil.copy2(program,OUT/'actual-test-program')
report={'head':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),'source':EXPECTED,'artifact':artifact,'program_sha256':before,'names':names,'passed':1,'failed':0,'ignored':0,'binary_comparisons':150,'range_vectors':13,'malformed_lengths':10,'wrong_types':4,'actual_pg_reused_run':49432402389,'actual_pg_reexecuted':False,'matched_original_decode_refusals':1,'owned_command_groups_settled':settled,'scope':'Private PostgreSQL binary precision/range prerequisite; actual unchanged SQL case reuses run 49432402389; no public alias, clock/scheduler, checkpoint/downstream cutover or advisory-green acceptance.'}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
