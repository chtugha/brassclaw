from pathlib import Path
import hashlib,json,os,re,shutil,subprocess,sys
ROOT=Path(__file__).resolve().parents[2];OUT=ROOT/'target/timestamp-consumers-qualification'
BASE='fe1b483a72ff0c3aebf33641ebdd892c61bbc30f'
EXPECTED={'crates/brassclaw_conversations/Cargo.toml': '793e792b9b67f4f14d3043c4e212ce504d7470b166ee5a9ff30eb1db97710ba3', 'crates/brassclaw_conversations/src/inbound.rs': '891548b9d4216b68b11c729964566e9212e0da50db1e7825b1b174c5685836f4', 'crates/brassclaw_conversations/src/types.rs': 'f4a1e6becc259d5688178d88e6fb029af010450acd9c2ee9dd7edd928f353d77', 'crates/brassclaw_outbound/Cargo.toml': 'efbdc5180c815e7b32aad732d7caf748fdd2c0b632516d578e1c0c8e861365d1', 'crates/brassclaw_outbound/src/pg_store.rs': 'a72c2a653a39b5947401365b50df65c91c130381f637499a4ccfb33639fdf4f2', 'Cargo.lock': '21b6f3cb867d79b6e47cc12bdcefd377b003426c5c89e4f35f1d0e9950cc6984', 'crates/brassclaw_host_api/src/lib.rs': '192d14cc5a007d01c032cd4f665810825bd6ed25c9e6e0f93f7e522124f95975'}
def source():
 for p,h in EXPECTED.items():
  with (ROOT/p).open('rb') as f:assert hashlib.file_digest(f,'sha256').hexdigest()==h,p
 assert not subprocess.check_output(['git','diff','HEAD','--name-only'],cwd=ROOT)
 changes=set(subprocess.check_output(['git','diff','--name-only',BASE,'HEAD'],cwd=ROOT,text=True).splitlines())
 assert changes==set(EXPECTED)-{'Cargo.lock','crates/brassclaw_host_api/src/lib.rs'}|{'.github/workflows/reborn-e2e.yml','scripts/ci/qualify-timestamp-consumers.py'}
def command(args,name):
 p=subprocess.Popen(args,cwd=ROOT,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,start_new_session=True)
 raw,_=p.communicate();(OUT/name).write_bytes(raw);print(raw.decode(errors='replace'),flush=True)
 assert p.returncode==0,(name,p.returncode)
 try:os.killpg(p.pid,0)
 except ProcessLookupError:pass
 else:raise AssertionError('owned command group remains')
 return raw
source()
if sys.argv[1:]==['--preflight']:
 print(json.dumps({'source':EXPECTED,'scope':'existing neutral Timestamp aliases in two actual boundary consumers only'}));raise SystemExit(0)
assert not OUT.exists();OUT.mkdir(parents=True)
command(['rustc','--version'],'rustc.log')
trees=command(['cargo','tree','--locked','--workspace','--invert','chrono','--edges','normal','--depth','1'],'normal-chrono-parents.log').decode()
trees=re.sub(r'\x1b\[[0-?]*[ -/]*[@-~]','',trees)
parents=[l for l in trees.splitlines() if re.match(r'[├└]── ',l)]
assert len(parents)==35 and not any('brassclaw_conversations ' in l or 'brassclaw_outbound ' in l for l in parents)
cases=[]
for package,targets in [('brassclaw_conversations',['inbound_contract','filesystem_store_contract']),('brassclaw_outbound',['outbound_policy_service_contract'])]:
 args=['cargo','test','--locked','-p',package,'--all-features','--lib']
 for target in targets:args+=['--test',target]
 raw=command(args+['--no-run','--message-format=json'],package+'-compiler.log')
 artifacts=[]
 for line in raw.splitlines():
  try:x=json.loads(line)
  except ValueError:continue
  if x.get('reason')=='compiler-artifact' and x.get('manifest_path')==str(ROOT/'crates'/package/'Cargo.toml') and x.get('profile',{}).get('test') and x.get('executable'):artifacts.append(x)
 assert len(artifacts)==1+len(targets)
 for artifact in artifacts:
  profile=artifact['profile'];assert profile['opt_level']=='1' and profile['debug_assertions'] and profile['overflow_checks']
  program=Path(artifact['executable']);before=hashlib.file_digest(program.open('rb'),'sha256').hexdigest();label=package+'-'+artifact['target']['name']
  listing=command([str(program),'--list'],label+'-inventory.log').decode();names=re.findall(r'^([^ ]+): test$',listing,re.M)
  assert names and len(names)==len(set(names))
  result=command([str(program),'--nocapture','--test-threads=1'],label+'-tests.log').decode()
  summaries=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;',result)
  assert summaries==[(str(len(names)),'0','0')]
  assert hashlib.file_digest(program.open('rb'),'sha256').hexdigest()==before
  shutil.copy2(program,OUT/(label+'-actual-test-program'))
  cases.append({'artifact':artifact,'names':names,'program_sha256':before,'passed':len(names),'failed':0,'ignored':0})
source()
report={'head':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),'base':BASE,'source':EXPECTED,'source_unchanged':True,'targets':cases,'target_count':len(cases),'passed':sum(c['passed'] for c in cases),'failed':0,'ignored':0,'normal_chrono_parents':35,'owned_command_groups_settled':True,'scope':'Two actual consumers use the existing Timestamp alias; historical type/JSON/SQL representation unchanged. Actual selected library, inbound, filesystem and outbound-policy tests; no new PostgreSQL server execution, public alias/clock change or advisory-green claim.'}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
