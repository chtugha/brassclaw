from pathlib import Path
import gzip,hashlib,json,os,shutil,subprocess,sys
ROOT=Path(__file__).resolve().parents[2]
BASE='dc02f787b9d3acc529d16c0ca0d600db2b90f503'
EXPECTED={'tests/monty_control/Cargo.lock': 'bf31c73ba603dadf64a32dcd128decdb8877ac8dbae374ad29f609c9f01ce7f8', 'tests/monty_v1_upgrade/Cargo.lock': '78bd0dfb2acadc8e503ee68dda5dbf364d150f2620e05881e50d788f348f783b', 'crates/brassclaw_reborn_composition/src/original_queue_binding_tests.rs': '03ce9e44a40182778a4cc0ce71c2d8e1566b7115f39e4b70ed82e06deed36dfd'}
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
for p,h in EXPECTED.items():assert sha(ROOT/p)==h,p
assert not subprocess.check_output(['git','diff','HEAD','--name-only'],cwd=ROOT)
changes=subprocess.check_output(['git','diff','--name-only',BASE,'HEAD'],cwd=ROOT,text=True).splitlines()
assert set(changes)==set(EXPECTED)|{'.github/workflows/reborn-e2e.yml','scripts/ci/qualify-leaf-locks.py'},changes
if sys.argv[1:]==['--disk']:
 u=shutil.disk_usage(ROOT);assert u.free>=max(15*1024**3,(u.total+9)//10);print(json.dumps({'disk_free':u.free}));raise SystemExit(0)
if sys.argv[1:]==['--preflight']:
 print(json.dumps({'preflight':'passed','source':EXPECTED}),flush=True);raise SystemExit(0)
assert sys.argv[1:]==['--retain']
out=ROOT/'target/leaf-lock-qualification';out.mkdir(parents=True,exist_ok=True)
programs=[]
for directory in [ROOT/'target/debug/deps',ROOT/'tests/monty_control/target/debug/deps',ROOT/'tests/monty_v1_upgrade/target/debug/deps',ROOT/'tests/monty_legacy_baseline/target/debug/deps']:
 if not directory.exists():continue
 for p in sorted(directory.iterdir()):
  if not p.is_file() or p.is_symlink() or not p.stat().st_mode&0o111 or p.suffix:continue
  with p.open('rb') as f:header=f.read(4)
  if header!=b'\x7fELF':continue
  digest=sha(p);archive=out/(digest+'.gz')
  if not archive.exists():
   u=shutil.disk_usage(ROOT);assert u.free>=max(15*1024**3,(u.total+9)//10)+p.stat().st_size
   with p.open('rb') as a,gzip.open(archive,'wb',compresslevel=1) as b:shutil.copyfileobj(a,b)
  programs.append({'path':str(p.relative_to(ROOT)),'sha256':digest,'archive_sha256':sha(archive)})
report={'head':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),'source':EXPECTED,'programs':programs,'scope':'Original unchanged Linux upgrade/control gates, including their separate locked workspaces; actual command exits and test summaries are retained in the Actions job log.'}
(out/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
