//! Replays `tests/golden/numfmt/input.json.gz`: what Apache OpenOffice's number formatter reads
//! in typed text (`IsNumberFormat`), in several locales and into cells with several formats.
//! `rust/oracle/input_oracle.py` makes it, and records the day it ran: input without a year
//! takes today's, so the test sets that day.

use std::io::Read;

use rso_i18n::localedata;
use rso_numfmt::formatter::Formatter;
use rso_numfmt::input::Ymd;
use serde_json::Value;

const NUMBERFORMAT_DEFINED: i64 = 1;

fn golden() -> Value {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/numfmt/input.json.gz");
    let gz = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut s = String::new();
    flate2::read::GzDecoder::new(&gz[..])
        .read_to_string(&mut s)
        .expect("gunzips");
    serde_json::from_str(&s).expect("parses")
}

fn lang(tag: &str) -> u16 {
    let (l, c) = tag.split_once('-').unwrap_or((tag, ""));
    localedata::language_id(l, c)
}

fn same(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= 1e-9 * a.abs().max(b.abs())
}

#[test]
fn matches_aoo() {
    let g = golden();
    let today: Vec<u32> = g["today"]
        .as_str()
        .unwrap()
        .split('-')
        .map(|p| p.parse().unwrap())
        .collect();
    let mut fm = Formatter::new();
    fm.set_today(Ymd {
        year: today[0] as i64,
        month: today[1],
        day: today[2],
    });
    let mut failures = Vec::new();
    let cases = g["cases"].as_array().unwrap();
    for c in cases {
        let text = c["detect"].as_str().unwrap();
        let tag = c["locale"].as_str().unwrap();
        let l = lang(tag);
        let format = c.get("code").and_then(Value::as_str).map(|code| {
            fm.format(code, l)
                .unwrap_or_else(|p| panic!("{tag} {code:?}: error at {p}"))
        });
        let label = match c.get("code") {
            Some(code) => format!("{tag} {text:?} into {code}"),
            None => format!("{tag} {text:?}"),
        };
        let got = fm.recognize(text, format.as_ref(), l);
        match (c.get("error").is_some(), got) {
            (true, None) => {}
            (true, Some(r)) => failures.push(format!("{label}: AOO reads text, we read {}", r.value)),
            (false, None) => failures.push(format!("{label}: we read text, AOO {}", c["value"])),
            (false, Some(r)) => {
                let value = c["value"].as_f64().unwrap();
                if !same(r.value, value) {
                    failures.push(format!("{label}: value {}, AOO {value}", r.value));
                }
                let changed = c["changed"].as_bool().unwrap();
                let (typ, code) = match (&r.format, &format) {
                    (Some(f), _) => (f.format_type(), f.code().to_string()),
                    (None, Some(f)) => (f.format_type(), String::new()),
                    (None, None) => (fm.general(l).format_type(), String::new()),
                };
                if changed != r.format.is_some() {
                    failures.push(format!("{label}: format changed {}, AOO {changed}", !changed));
                } else if changed && code != c["new_code"].as_str().unwrap() {
                    failures.push(format!("{label}: format {code:?}, AOO {}", c["new_code"]));
                }
                let want_type = c["type"].as_i64().unwrap() & !NUMBERFORMAT_DEFINED;
                if i64::from(typ) & !NUMBERFORMAT_DEFINED != want_type {
                    failures.push(format!("{label}: type {typ}, AOO {want_type}"));
                }
            }
        }
    }
    if let Ok(p) = std::env::var("RSO_NUMFMT_FAILURES") {
        std::fs::write(p, failures.join("\n")).expect("writes the failure list");
    }
    if !failures.is_empty() {
        let n = failures.len();
        failures.truncate(80);
        panic!(
            "{n} of {} cases differ from AOO:\n{}",
            cases.len(),
            failures.join("\n")
        );
    }
}
