from pathlib import Path
import hashlib,json,subprocess,sys
ROOT=Path(__file__).resolve().parents[2]
EXPECTED={'crates/brassclaw_host_api/tests/support/timestamp_candidate.rs': '0dedf22b7aeb77a0ddc706cc57208c350d2650ab20264813ae7c0c4868505358', 'Cargo.lock': 'c5d4ef02feb944bf786d2b0fe0146df579ad073dd11bc8a5807c64832e7e9d90', 'crates/brassclaw_host_api/Cargo.toml': '4cbfdf36a9006f4b82a4035bf90a4c9c5bbbe5c032d58bfadcb7afad75ff5973', 'crates/brassclaw_host_api/tests/timestamp_wire_differential.rs': '5d7843cda68865e5b617b7bd8a4a178be93fa24553319c86dc1c9b8d99022785', 'crates/brassclaw_host_api/tests/timestamp_wire_candidate.rs': '5937d8b175af27ec632a08b7d577150044c24c1bc7c5882dec0898f3edf8522b', 'crates/brassclaw_host_api/tests/timestamp_wire_contract.rs': 'ce22330ecac271a18c7f5da90f5a8fc6b4c71e2b18a52d891ac26cb4553f0112'}
for p,h in EXPECTED.items():
 with (ROOT/p).open('rb') as f:assert hashlib.file_digest(f,'sha256').hexdigest()==h,p
assert not subprocess.check_output(['git','diff','HEAD','--name-only'],cwd=ROOT)
old=subprocess.check_output(['git','show','c646d26d7b12e384d1fc8f264f104734af743862:crates/brassclaw_host_api/tests/support/timestamp_candidate.rs'],cwd=ROOT,text=True)
assert (ROOT/'crates/brassclaw_host_api/tests/support/timestamp_candidate.rs').read_text()==old.replace('pub struct Timestamp','pub(crate) struct Timestamp')
report={'head':subprocess.check_output(['git','rev-parse','HEAD'],cwd=ROOT,text=True).strip(),'source':EXPECTED,'scope':'Strict Clippy only after narrowing private test-support visibility. Reuse actual six wire tests and 14250 comparisons from run 49419485207 / head c646d26d7b12e384d1fc8f264f104734af743862. No new test-execution, clock/arithmetic/PostgreSQL/downstream migration or advisory-green claim.'}
if sys.argv[1:]==['--record']:
 out=ROOT/'target/timestamp-lint-qualification';out.mkdir(parents=True,exist_ok=True);(out/'result.json').write_text(json.dumps(report,indent=2)+'\n')
else:assert sys.argv[1:]==['--preflight']
print(json.dumps(report),flush=True)
