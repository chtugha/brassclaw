from pathlib import Path
import gzip,hashlib,json,os,re,shutil,subprocess,sys
ROOT=Path(__file__).resolve().parents[2]
BASE='dc02f787b9d3acc529d16c0ca0d600db2b90f503'
EXPECTED={'crates/brassclaw_host_api/tests/support/timestamp_candidate.rs': '87382b19e6c8ae0d6048d250ebd4646b45a90bb4c16098926d1579eb768c447f', 'Cargo.lock': 'c5d4ef02feb944bf786d2b0fe0146df579ad073dd11bc8a5807c64832e7e9d90', 'crates/brassclaw_host_api/Cargo.toml': '4cbfdf36a9006f4b82a4035bf90a4c9c5bbbe5c032d58bfadcb7afad75ff5973', 'crates/brassclaw_host_api/tests/timestamp_wire_differential.rs': '5d7843cda68865e5b617b7bd8a4a178be93fa24553319c86dc1c9b8d99022785', 'crates/brassclaw_host_api/tests/timestamp_wire_candidate.rs': '2a57e190969bf8c650477ef18c249a71f35a82faf8987e4648b1026a84d3120b', 'crates/brassclaw_host_api/tests/timestamp_wire_contract.rs': 'ce22330ecac271a18c7f5da90f5a8fc6b4c71e2b18a52d891ac26cb4553f0112'}
CHANGED=['crates/brassclaw_host_api/tests/support/timestamp_candidate.rs', 'Cargo.lock', 'crates/brassclaw_host_api/Cargo.toml', 'crates/brassclaw_host_api/tests/timestamp_wire_differential.rs', 'crates/brassclaw_host_api/tests/timestamp_wire_candidate.rs', '.github/workflows/reborn-e2e.yml', 'scripts/ci/qualify-timestamp-wire.py']
OUT=ROOT/'target/timestamp-wire-qualification'
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
for p,h in EXPECTED.items():assert sha(ROOT/p)==h,p
assert not subprocess.check_output(['git','diff','HEAD','--name-only'],cwd=ROOT)
assert set(subprocess.check_output(['git','diff','--name-only',BASE,'HEAD'],cwd=ROOT,text=True).splitlines())==set(CHANGED)
u=shutil.disk_usage(ROOT);assert u.free>=max(15*1024**3,(u.total+9)//10)
if sys.argv[1:]==['--preflight']:
 print(json.dumps({'preflight':'passed','source':EXPECTED}),flush=True);raise SystemExit(0)
assert not sys.argv[1:]
messages=[]
for line in (OUT/'build.jsonl').read_text().splitlines():
 try:messages.append(json.loads(line))
 except json.JSONDecodeError:pass
assert [m for m in messages if m.get('reason')=='build-finished']==[{'reason':'build-finished','success':True}]
cases=[]
for name,count in [('timestamp_wire_candidate',4),('timestamp_wire_differential',2)]:
 found=[m for m in messages if m.get('reason')=='compiler-artifact' and m.get('target',{}).get('name')==name and m.get('target',{}).get('kind')==['test'] and m.get('profile',{}).get('test')]
 assert len(found)==1,(name,found)
 artifact=found[0];program=Path(artifact['executable']);digest=sha(program)
 assert program.resolve().is_relative_to(ROOT/'target') and not program.is_symlink()
 listing=subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,text=True);assert len([l for l in listing.splitlines() if l.endswith(': test')])==count
 with program.open('rb') as a,gzip.open(OUT/(name+'.gz'),'wb',compresslevel=1) as b:shutil.copyfileobj(a,b)
 log=OUT/(name+'.log')
 with log.open('x') as out:
  child=subprocess.Popen([str(program),'--test-threads=1','--nocapture'],cwd=ROOT,stdout=out,stderr=subprocess.STDOUT,start_new_session=True);code=child.wait()
 groups=[l for l in subprocess.check_output(['ps','-eo','pgid=,pid=,args='],text=True).splitlines() if l.split() and l.split()[0]==str(child.pid)]
 text=log.read_text();print(text,flush=True)
 summaries=re.findall(r'test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',text)
 cases.append({'name':name,'artifact':artifact,'program_sha256':digest,'log_sha256':sha(log),'exit_code':code,'remaining_group':groups,'passed':code==0 and summaries==[(str(count),'0','0')] and not groups})
 assert sha(program)==digest
for p,h in EXPECTED.items():assert sha(ROOT/p)==h,p
report={'head':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),'source':EXPECTED,'source_unchanged':True,'cases':cases,'passed':all(c['passed'] for c in cases),'scope':'Wire-only private prototype; no clock/arithmetic/PostgreSQL/downstream migration or PR dependency-green claim.'}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
raise SystemExit(0 if report['passed'] else 1)
