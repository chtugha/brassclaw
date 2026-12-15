from pathlib import Path
import hashlib,json,os,re,subprocess,sys
ROOT=Path(__file__).resolve().parents[2];OUT=ROOT/'target/timestamp-arithmetic-qualification'
EXPECTED={'crates/brassclaw_host_api/tests/support/timestamp_arithmetic_candidate.rs': 'f401b008e39c6e963b0ae04e1ab309f1c97fb9086a1083a82dda8a098c150160', 'crates/brassclaw_host_api/tests/timestamp_arithmetic_candidate.rs': '238b57bc45056c44a6e4bd8679cde343fe490235f791e9eaf3a158dab08061ea', 'crates/brassclaw_host_api/src/lib.rs': '192d14cc5a007d01c032cd4f665810825bd6ed25c9e6e0f93f7e522124f95975', 'crates/brassclaw_host_api/src/audit.rs': '20a7fdb8c3a257be712c348be343fcd5f4b2be88cedd3718b258200b71f22877', 'crates/brassclaw_host_api/Cargo.toml': '4cbfdf36a9006f4b82a4035bf90a4c9c5bbbe5c032d58bfadcb7afad75ff5973', 'Cargo.lock': 'c5d4ef02feb944bf786d2b0fe0146df579ad073dd11bc8a5807c64832e7e9d90'}
def source():
 for p,h in EXPECTED.items():
  with (ROOT/p).open('rb') as f:assert hashlib.file_digest(f,'sha256').hexdigest()==h,p
 assert not subprocess.check_output(['git','diff','HEAD','--name-only'],cwd=ROOT)
def command(args,name):
 p=subprocess.Popen(args,cwd=ROOT,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,start_new_session=True)
 data,_=p.communicate(timeout=180)
 (OUT/name).write_bytes(data);print(data.decode(errors='replace'),flush=True)
 assert p.returncode==0,(name,p.returncode)
 try:os.killpg(p.pid,0)
 except ProcessLookupError:pass
 else:raise AssertionError('owned command group remains')
 return data
source()
if sys.argv[1:]==['--preflight']:
 print(json.dumps({'source':EXPECTED,'scope':'pure checked arithmetic and SystemTime conversion prerequisite only'}));raise SystemExit(0)
assert not OUT.exists();OUT.mkdir(parents=True)
command(['rustc','--version'],'rustc.log')
raw=command(['cargo','test','--locked','-p','brassclaw_host_api','--test','timestamp_arithmetic_candidate','--no-run','--message-format=json'],'compiler.log')
artifacts=[]
for line in raw.splitlines():
 try:x=json.loads(line)
 except ValueError:continue
 if x.get('reason')=='compiler-artifact' and x.get('target',{}).get('name')=='timestamp_arithmetic_candidate' and x.get('executable'):artifacts.append(x)
assert len(artifacts)==1
artifact=artifacts[0];program=Path(artifact['executable']);before=hashlib.file_digest(program.open('rb'),'sha256').hexdigest()
listed=command([str(program),'--list'],'inventory.log').decode()
names=re.findall(r'^([^ ]+): test$',listed,re.M)
assert sorted(names)==['original_leap_arithmetic_and_duration_boundaries_are_preserved','system_clock_conversion_preserves_negative_epoch_and_original_range']
result=command([str(program),'--nocapture','--test-threads=1'],'tests.log').decode()
assert re.search(r'test result: ok\. 2 passed; 0 failed; 0 ignored;',result)
assert 'actual differential arithmetic: 630 checked add/subtract; 225 signed durations; 45 extreme-i128 refusals' in result
assert 'actual SystemTime conversions: 42; two adjacent out-of-range instants refused' in result
source();assert hashlib.file_digest(program.open('rb'),'sha256').hexdigest()==before
import shutil
shutil.copy2(program,OUT/'actual-test-program')
report={'head':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),'source':EXPECTED,'artifact':artifact,'program_sha256':before,'names':names,'passed':2,'failed':0,'ignored':0,'checked_add_subtract_comparisons':630,'signed_duration_comparisons':225,'system_time_comparisons':42,'extreme_refusals':47,'owned_groups_settled':True,'scope':'Private pure arithmetic/SystemTime conversion prerequisite; no public alias, actual clock caller, PostgreSQL, checkpoint, downstream or advisory-green acceptance.'}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
