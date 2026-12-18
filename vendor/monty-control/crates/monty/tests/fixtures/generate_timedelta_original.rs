use std::{fs::OpenOptions, io::Write};

use monty::{Dump, MontyRepl, ReplProgress, Session, SessionRef, dump};
use monty_types::{CompileOptions, MontyObject, PrintWriter, ResourceTracker};

fn complete(progress: ReplProgress) -> (MontyRepl, MontyObject) {
    let ReplProgress::Complete { repl, value } = progress else {
        panic!("the duration snapshot must perform pure interpreter work only");
    };
    (repl, value)
}

fn main() {
    let target = std::env::args_os().nth(1).expect("owned output path");
    assert_eq!(std::env::args_os().count(), 2);
    let source = r#"from datetime import timedelta
keys = [
    timedelta(days=-999999999),
    timedelta(days=-1, microseconds=500000),
    timedelta(microseconds=-1),
    timedelta(),
    timedelta(microseconds=1),
    timedelta(days=999999999, seconds=86399, microseconds=999999),
]
saved = {key: index for index, key in enumerate(keys)}
members = set(keys)
def verify_original():
    rebuilt = [
        timedelta(days=-999999999),
        timedelta(days=-1, microseconds=500000),
        timedelta(microseconds=-1),
        timedelta(),
        timedelta(microseconds=1),
        timedelta(days=999999999, seconds=86399, microseconds=999999),
    ]
    assert [saved[key] for key in rebuilt] == [0, 1, 2, 3, 4, 5]
    assert set(rebuilt) == members
    assert len(saved) == 6
    assert rebuilt[2].days == -1
    assert rebuilt[2].seconds == 86399
    assert rebuilt[2].microseconds == 999999
    assert rebuilt[2] / 2 == timedelta()
    assert rebuilt[2] // 2 == rebuilt[2]
    assert timedelta(days=2) + rebuilt[2] == timedelta(days=1, seconds=86399, microseconds=999999)
    return 'retained-timedelta-keys'
verify_original()
"#;
    let repl = MontyRepl::new(
        "timedelta-original.py",
        ResourceTracker::default(),
        CompileOptions::default(),
    );
    let (repl, result) = complete(
        repl.feed_start(source, vec![], PrintWriter::Disabled)
            .unwrap(),
    );
    assert_eq!(result, MontyObject::string("retained-timedelta-keys"));
    let bytes = dump("timedelta-original.py", None, SessionRef::Idle(&repl)).unwrap();
    let Session::Idle(restored) = Dump::load(&bytes).unwrap().state else {
        panic!("the captured original is an idle interpreter session");
    };
    let (_, result) = complete(
        restored
            .feed_start("verify_original()", vec![], PrintWriter::Disabled)
            .unwrap(),
    );
    assert_eq!(result, MontyObject::string("retained-timedelta-keys"));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)
        .unwrap();
    file.write_all(&bytes).unwrap();
    file.sync_all().unwrap();
    println!(
        "old interpreter dump and actual dictionary/set lookup accepted; {} bytes",
        bytes.len()
    );
}
