from pathlib import Path
import gzip,hashlib,json,platform,re,shutil,subprocess,sys
ROOT=Path(__file__).resolve().parents[2]
BASE='b9cd7be9129c486144ea0684be995dedd32cc37c'
OUT=ROOT/'target/common-timezone-qualification'
EXPECTED={
 'Cargo.lock':'4667753e6703c6edcd181a180489aa03c07fd1622bf065cf38faa4a52a029da7',
 'crates/brassclaw_common/Cargo.toml':'c2d6af2eff53116603a9c7cefcb57fad4f0f07f92ab05e299be9da0ab0153720',
 'crates/brassclaw_common/src/timezone.rs':'7d56d4e4c25dac9ce8c2ddcc9508d05fa15a8ecf0a82fdb72768b98e662edd49',
 'crates/brassclaw_common/tests/fixtures/timezone-names-0.10.4.txt':'92b90ad47e72e7d816bee5df595b9dc387ba95b43f48090cf47a9953064cdfa1',
}
ALLOWED=set(EXPECTED)|{'.github/workflows/reborn-e2e.yml','scripts/ci/qualify-common-timezone.py'}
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
art=[m for m in messages if m.get('reason')=='compiler-artifact' and m.get('manifest_path')==str(ROOT/'crates/brassclaw_common/Cargo.toml') and m.get('profile',{}).get('test') and m.get('executable')];assert len(art)==1
assert art[0]['profile']['debug_assertions'] and art[0]['profile']['overflow_checks']
program=Path(art[0]['executable']);assert program.is_file() and not program.is_symlink() and program.resolve().is_relative_to(ROOT/'target');digest=sha(program)
with program.open('rb') as a,gzip.open(OUT/'common-libtest.gz','wb',compresslevel=1) as b:shutil.copyfileobj(a,b)
inventory=subprocess.check_output([str(program),'--list','--format','terse'],cwd=ROOT,text=True);names=[x.removesuffix(': test') for x in inventory.splitlines() if x.endswith(': test')]
assert names and len(names)==len(set(names)),len(names)
for suffix in ['::historical_timezone_names_keep_their_exact_wire_identity','::timezone_names_remain_case_sensitive']:
 assert len([name for name in names if name.endswith(suffix)])==1,suffix
command=[str(program),'--test-threads=1','--no-capture']
with (OUT/'common-tests.log').open('x') as out:code=subprocess.run(command,cwd=ROOT,stdout=out,stderr=subprocess.STDOUT).returncode
log=(OUT/'common-tests.log').read_text(errors='replace');summaries=re.findall(r'test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',log)
assert sha(program)==digest
for path,value in EXPECTED.items():assert sha(ROOT/path)==value,path
report={'head':head,'base':BASE,'platform':platform.platform(),'scope':'Common validated timezone names, parsed immutable data, all 597 old wire names and the actual complete library inventory. Not full Time Tool/calendar migration or Chrono removal.','artifact':art[0],'program_sha256':digest,'source':EXPECTED,'command':command,'inventory':len(names),'summaries':summaries,'exit_code':code,'source_and_program_unchanged':True,'log_sha256':sha(OUT/'common-tests.log'),'passed':code==0 and summaries==[(str(len(names)),'0','0')]}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
if not report['passed']:print(log[-8000:],flush=True)
raise SystemExit(0 if report['passed'] else 1)
