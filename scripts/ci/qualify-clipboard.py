from pathlib import Path
import hashlib,json,os,re,subprocess,sys
ROOT=Path(__file__).resolve().parents[2]
BASE='8a310141395ae7dae8875231eeb002743c001838'
OUT=ROOT/'target/clipboard-qualification'
EXPECTED_LOCK='21b6f3cb867d79b6e47cc12bdcefd377b003426c5c89e4f35f1d0e9950cc6984'
ALLOWED={'Cargo.lock','.github/workflows/reborn-e2e.yml','scripts/ci/qualify-identity-clock.py','scripts/ci/qualify-clipboard.py'}
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def git(*a):return subprocess.check_output(['git',*a],cwd=ROOT,text=True).strip()
assert git('merge-base','--is-ancestor',BASE,'HEAD')==''
assert not git('diff','HEAD','--name-only')
assert set(git('diff','--no-renames','--name-only',BASE,'HEAD').splitlines())==ALLOWED
assert sha(ROOT/'Cargo.lock')==EXPECTED_LOCK
if sys.argv[1:] in [['--preflight'],['--verify-source']]:
 print(json.dumps({'source_unchanged':True,'head':git('rev-parse','HEAD'),'lock':EXPECTED_LOCK}));raise SystemExit(0)
assert not sys.argv[1:]
messages=[json.loads(l) for l in (OUT/'build.jsonl').read_text().splitlines() if l.startswith('{')]
assert [m for m in messages if m.get('reason')=='build-finished']==[{'reason':'build-finished','success':True}]
arts={}
for name in ['clipboard_win','arboard','brassclaw_tui']:
 matches=[m for m in messages if m.get('reason')=='compiler-artifact' and m['target']['name']==name and m['target']['kind']==['lib'] and any(p.endswith('.rlib') for p in m['filenames'])]
 assert len(matches)==1,(name,len(matches));arts[name]=matches[0]
assert 'clipboard' in arts['brassclaw_tui']['features']
assert 'clipboard-win@5.4.3' in arts['clipboard_win']['package_id'] or '#clipboard-win@5.4.3' in arts['clipboard_win']['package_id']
assert 'arboard@3.6.1' in arts['arboard']['package_id']
code=r'''
use clipboard_win::{Clipboard,Getter,Setter,raw,formats::Html};
#[test]
fn actual_arboard_text_roundtrip() {
 let mut c=arboard::Clipboard::new().unwrap();
 for text in ["BrassClaw clipboard", "Grüße 東京 🦀", ""] {
  c.set_text(text.to_owned()).unwrap();assert_eq!(c.get_text().unwrap(),text);
 }
 c.clear().unwrap();
}
#[test]
fn actual_arboard_image_roundtrip() {
 let mut c=arboard::Clipboard::new().unwrap();
 let bytes=vec![255,0,0,255,0,255,0,255,0,0,255,255,255,255,255,255];
 c.set_image(arboard::ImageData {width:2,height:2,bytes:std::borrow::Cow::Borrowed(&bytes)}).unwrap();
 let image=c.get_image().unwrap();assert_eq!((image.width,image.height),(2,2));assert_eq!(image.bytes.as_ref(),bytes);
 c.clear().unwrap();
}
#[test]
fn invalid_html_range_is_refused_and_valid_html_still_works() {
 let page="<html><body><!--StartFragment--><b>x</b><!--EndFragment--></body></html>";
 let payload=format!("Version:0.9\r\nStartHTML:0000000105\r\nEndHTML:{:010}\r\nStartFragment:1000000000\r\nEndFragment:1000000016\r\n{page}",105+page.len());
 let format=raw::register_format("HTML Format").unwrap().get();
 let _open=Clipboard::new_attempts(10).unwrap();raw::empty().unwrap();raw::set_without_clear(format,payload.as_bytes()).unwrap();
 let mut output=vec![1,2,3];let before=output.clone();let err=raw::get_html(format,&mut output).unwrap_err();
 assert_eq!(err.raw_code(),13);assert_eq!(output,before);
 let html=Html::new().unwrap();html.write_clipboard(&"<b>valid</b>").unwrap();
 let mut valid=String::new();html.read_clipboard(&mut valid).unwrap();assert_eq!(valid,"<b>valid</b>");raw::empty().unwrap();
}
'''
probe=OUT/'clipboard_probe.rs';probe.write_text(code,encoding='utf-8');exe=OUT/'clipboard_probe.exe'
rlibs={n:next(Path(p) for p in a['filenames'] if p.endswith('.rlib')) for n,a in arts.items()}
args=['rustc','--edition=2024','--test',str(probe),'-o',str(exe)]
dependency_dirs=sorted({str(Path(p).parent) for m in messages if m.get('reason')=='compiler-artifact' for p in m['filenames'] if p.endswith('.rlib')})
for directory in dependency_dirs:args+=['-L','dependency='+directory]
native_dirs=sorted({p for m in messages if m.get('reason')=='build-script-executed' for p in m.get('linked_paths',[])})
for directory in native_dirs:args+=['-L',directory]
for n in ['arboard','clipboard_win']:args+=['--extern',n+'='+str(rlibs[n])]
subprocess.run(args,cwd=ROOT,check=True)
with (OUT/'probe.log').open('x') as out:exit_code=subprocess.run([str(exe),'--test-threads=1','--nocapture'],cwd=ROOT,stdout=out,stderr=subprocess.STDOUT).returncode
log=(OUT/'probe.log').read_text();print(log,flush=True)
summaries=re.findall(r'test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;',log)
report={'head':git('rev-parse','HEAD'),'lock':EXPECTED_LOCK,'artifacts':arts,'rlib_sha256':{n:sha(p) for n,p in rlibs.items()},'probe_sha256':sha(exe),'probe_source_sha256':sha(probe),'probe_exit':exit_code,'summaries':summaries,'passed':exit_code==0 and summaries==[('3','0','0')],'scope':'Actual default-feature Windows TUI library build, exact arboard/clipboard-win artifacts and three real ephemeral-host clipboard probes. No operator desktop or TUI key-event acceptance.'}
(OUT/'result.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report),flush=True)
raise SystemExit(0 if report['passed'] else 1)
