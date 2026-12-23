use chrono::TimeZone;
fn main() {
    let format = time::format_description::parse_strftime_borrowed("%Y%m%dT%H%M%S").unwrap();
    let mut values=Vec::new();
    for year in [-262143,-10000,-1,0,1,9999,10000,262142] {
        let utc=chrono::Utc.with_ymd_and_hms(year,1,2,12,34,56).single().unwrap();
        for offset in [-23*3600,-5*3600,0,2*3600,23*3600] {
            let original=utc.with_timezone(&chrono::FixedOffset::east_opt(offset).unwrap()).format("%Y%m%dT%H%M%S").to_string();
            let maintained=time::UtcDateTime::from_unix_timestamp(utc.timestamp()).unwrap().to_offset(time::UtcOffset::from_whole_seconds(offset).unwrap()).format(&format).unwrap();
            values.push(serde_json::json!({"unix_seconds":utc.timestamp(),"offset":offset,"original":format!("trace_{original}.json"),"maintained":format!("trace_{maintained}.json")}));
        }
    }
    println!("{}",serde_json::to_string_pretty(&values).unwrap());
}
