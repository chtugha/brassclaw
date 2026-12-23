use std::{env,fs};
fn main() {
    let input=fs::read_to_string(env::args().nth(1).expect("input")).expect("read input");
    for line in input.lines() {
        let source:String=serde_json::from_str(line).expect("input string");
        let old=chrono::DateTime::parse_from_rfc2822(&source).ok().map(|t|(t.timestamp(),t.timestamp_subsec_nanos()));
        let maintained=time::OffsetDateTime::parse(&source,&time::format_description::well_known::Rfc2822).ok().map(|t|(t.unix_timestamp(),t.nanosecond()));
        println!("{}",serde_json::json!({"input":source,"original":old,"maintained_without_adapter":maintained}));
    }
}
