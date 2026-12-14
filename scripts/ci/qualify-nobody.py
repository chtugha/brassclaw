from pathlib import Path
import hashlib,json,os,re,subprocess,sys
ROOT=Path(__file__).resolve().parents[2];BASE='784dad7d6dc6c6455e50da1b10b39358660effa0';OUT=ROOT/'target/nobody-qualification'
EXPECTED={'crates/brassclaw_reborn_composition/Cargo.toml': '58fa9e1eaff4a043438df6e12742ddf7bc7cf204fadb12886f162ea1546a3902', 'crates/brassclaw_reborn_composition/src/private_task_catalogue.rs': '16a2f6af25d2f9403142689e4842401139d8547bb90fc87fec1b8e1147fb6f9b', 'crates/brassclaw_reborn_composition/src/private_work_definition.rs': '219efa40bf2c939ed1581189bf82d30fed9e76ed9cedf6982ca556cf9e33b13e', 'crates/brassclaw_reborn_composition/src/qualified_source_work.rs': '96e47c055461ec2795564547c518f997f5123870ebf5f25636bc00a72c07bbb0', 'crates/brassclaw_reborn_composition/src/runtime/tests/qualified_source_review_tests.rs': 'c34cc060efb8d92836c31a5beae3a24d22ba79502e61cb09750413012e8151b0', 'crates/brassclaw_reborn_composition/src/validator_input_capture.rs': 'ecb3d79959a9b668957687d76b579e160164f740c2aff43b282ec05a93b0b104', 'crates/brassclaw_reborn_composition/src/pg_review_admission_source.rs': 'b4ad43e844406d533d59a68a12a9622ca23a9a8ae08703eb1dd731d6e6e97498', 'crates/brassclaw_pg/migrations/V235__unescaped_structural_capture_original.sql': '9d0178e2594d0c2784c3537a2f9c4468f1776c22418b5741c24dab4894d2484a', 'crates/brassclaw_reborn_composition/src/pg_review_submission.rs': '5114ab54bc671a78bec46725c7927bf96535f516079780e8d50e8d3634300356', 'crates/brassclaw_reborn_composition/src/qualified_pure_source_review.rs': '555ec6073646616e35c8f72dcdcdd28326aea7fb59ab473a199315306ba3596f', 'crates/brassclaw_reborn_composition/src/validation_review.rs': '37e869c92bdd197df62ce14e7a709fdd789b569f76f4072873cb6cd631815581', 'crates/brassclaw_reborn_composition/src/webui_body_limit.rs': 'fdfe2b06097d5733327cf6c31f53b552b005522dd11f2d70f6d8c484cf42536a', 'crates/brassclaw_reborn_composition/tests/webui_v2_serve.rs': '0f4aef2209aa1bc06498a84239c81f622b98a5f1ec0cf74239a69d56e0c630a5'}
ALLOWED=set(EXPECTED)|{'.github/workflows/reborn-e2e.yml','scripts/ci/qualify-nobody.py'}
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
subprocess.run(['git','merge-base','--is-ancestor',BASE,'HEAD'],cwd=ROOT,check=True)
assert not subprocess.check_output(['git','diff','HEAD','--name-only'],cwd=ROOT)
assert set(subprocess.check_output(['git','diff','--name-only',BASE,'HEAD'],cwd=ROOT,text=True).splitlines())==ALLOWED
for p,h in EXPECTED.items():assert sha(ROOT/p)==h,p
head=subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip()
if sys.argv[1:]==['--preflight']:
 print(json.dumps({'preflight':'passed','head':head,'source':EXPECTED}),flush=True);raise SystemExit(0)
assert not sys.argv[1:]
messages=[]
for line in (OUT/'build.jsonl').read_text().splitlines():
 try:messages.append(json.loads(line))
 except json.JSONDecodeError:pass
assert [m for m in messages if m.get('reason')=='build-finished']==[{'reason':'build-finished','success':True}]
actual=[m for m in messages if m.get('reason')=='compiler-artifact' and m.get('target',{}).get('name')=='webui_v2_serve' and m.get('executable')]
assert len(actual)==1;artifact=actual[0];program=Path(artifact['executable']);digest=sha(program)
assert program.resolve().is_relative_to(ROOT/'target') and not program.is_symlink()
assert artifact['profile']['opt_level']=='1' and artifact['profile']['debug_assertions'] and artifact['profile']['overflow_checks']
log=OUT/'gateway-tests.log'
with log.open('x') as out:r=subprocess.run([str(program),'--test-threads=1','--nocapture'],cwd=ROOT,stdout=out,stderr=subprocess.STDOUT)
text=log.read_text(errors='replace');summaries=re.findall(r'test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',text)
if r.returncode:print(text[-12000:],flush=True)
for p,h in EXPECTED.items():assert sha(ROOT/p)==h,p
assert sha(program)==digest
report={'head':head,'base':BASE,'scope':'Complete actual gateway Router integration target. NoBody refuses with descriptor-specific 413 for both declared/streamed body paths, independent of bearer. Effective byte limits and protected dynamic preparation unchanged. No PostgreSQL/runtime or complete PR acceptance claim.','source':EXPECTED,'source_unchanged':True,'artifact':artifact,'program_sha256':digest,'exit_code':r.returncode,'summaries':summaries,'log_sha256':sha(log),'passed':r.returncode==0 and summaries==[('48','0','0')]}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True);raise SystemExit(0 if report['passed'] else 1)
