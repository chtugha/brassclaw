from pathlib import Path
import gzip,hashlib,json,platform,re,shutil,subprocess,sys
ROOT=Path(__file__).resolve().parents[2]
BASE='c747a8bd09d7da31e036c868dd52c6c7de23fa0f'
OUT=ROOT/'target/host-timezone-qualification'
EXPECTED={'Cargo.lock': '9c93355e2014f8bbcdc3df171e869b667db60f993968c5eaae63f790e0bdec0b', 'crates/brassclaw_host_runtime/Cargo.toml': '33886e89e24b34b0f6dff0f91d79d66e92a5dc39882cc70fc68789b95ede8c13', 'crates/brassclaw_host_runtime/src/first_party_tools/time.rs': '357695af03eb64eb32eaa1ca7a379ce4f7d6c6d59c9d61800160aa6123e93e27', 'crates/brassclaw_host_runtime/src/first_party_tools/memory.rs': '863fb17bdb91cfb0eb0bfb7ab3933f73c34e929e171f334c009ce3ff50961322', 'crates/brassclaw_host_runtime/tests/first_party_builtin_tools.rs': '7f86bc0f0a83550aeef41188eccfbe946a37bbf9c519aa682d1b166eb1ff6dca'}
ALLOWED=set(EXPECTED)|{'.github/workflows/reborn-e2e.yml','scripts/ci/qualify-host-timezone.py'}
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
subprocess.run(['git','merge-base','--is-ancestor',BASE,'HEAD'],cwd=ROOT,check=True)
assert not subprocess.check_output(['git','diff','HEAD','--name-only'],cwd=ROOT)
assert set(subprocess.check_output(['git','diff','--name-only',BASE,'HEAD'],cwd=ROOT,text=True).splitlines())==ALLOWED
head=subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip()
for path,digest in EXPECTED.items():assert sha(ROOT/path)==digest,path
if sys.argv[1:] in [['--preflight'],['--verify-source']]:
 print(json.dumps({'head':head,'source_verified':True,'files':EXPECTED}),flush=True);raise SystemExit(0)
assert not sys.argv[1:]
messages=[]
for line in (OUT/'build.jsonl').read_text().splitlines():
 try:messages.append(json.loads(line))
 except json.JSONDecodeError:pass
assert [m for m in messages if m.get('reason')=='build-finished']==[{'reason':'build-finished','success':True}]
art=[m for m in messages if m.get('reason')=='compiler-artifact' and m.get('manifest_path')==str(ROOT/'crates/brassclaw_host_runtime/Cargo.toml') and m.get('profile',{}).get('test') and m.get('target',{}).get('name')=='first_party_builtin_tools' and m.get('executable')];assert len(art)==1
assert art[0]['profile']['debug_assertions'] and art[0]['profile']['overflow_checks']
program=Path(art[0]['executable']);assert program.is_file() and not program.is_symlink() and program.resolve().is_relative_to(ROOT/'target');digest=sha(program)
with program.open('rb') as a,gzip.open(OUT/'host-timezone-libtest.gz','wb',compresslevel=1) as b:shutil.copyfileobj(a,b)
inventory=subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,text=True);names=[x.removesuffix(': test') for x in inventory.splitlines() if x.endswith(': test')]
assert names and len(names)==len(set(names)),len(names)
selected=[name for name in names if name.startswith(('builtin_time_','memory_write_daily_log_'))]
assert len(selected)>=10 and len(set(selected))==len(selected),selected
command=[str(program),'--exact','--test-threads=1','--no-capture',*selected]
with (OUT/'timezone-tests.log').open('x') as out:code=subprocess.run(command,cwd=ROOT,stdout=out,stderr=subprocess.STDOUT).returncode
log=(OUT/'timezone-tests.log').read_text(errors='replace');summaries=re.findall(r'test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',log)
assert sha(program)==digest
for path,value in EXPECTED.items():assert sha(ROOT/path)==value,path
report={'head':head,'base':BASE,'platform':platform.platform(),'scope':'Actual registered Time primitive and daily-log callers using maintained Common timezone data; not calendar migration, all UTC consumers or full-product acceptance.','artifact':art[0],'program_sha256':digest,'source':EXPECTED,'command':command,'inventory':len(names),'selected_names':selected,'summaries':summaries,'exit_code':code,'source_and_program_unchanged':True,'log_sha256':sha(OUT/'timezone-tests.log'),'passed':code==0 and summaries==[(str(len(selected)),'0','0')]}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
if not report['passed']:print(log[-8000:],flush=True)
raise SystemExit(0 if report['passed'] else 1)
