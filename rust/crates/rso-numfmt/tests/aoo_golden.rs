//! Replays `tests/golden/numfmt/aoo.json.gz`: the text Apache OpenOffice's Calc shows for
//! each value or string with each format code, for the built-in codes of every locale
//! rso-i18n carries and a list of hand-picked codes. `rust/oracle/numfmt_oracle.py` makes it.

use std::io::Read;

use rso_i18n::localedata;
use rso_numfmt::formatter::Formatter;
use serde_json::Value;

fn cases() -> Vec<Value> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden/numfmt/aoo.json.gz");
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

#[test]
fn matches_aoo() {
    let mut fm = Formatter::new();
    let mut failures = Vec::new();
    let mut checked = 0;
    for c in cases() {
        let code = c["code"].as_str().unwrap();
        let tag = c["locale"].as_str().unwrap();
        let what = if let Some(s) = c.get("string") {
            format!("{s}")
        } else {
            format!("{}", c["value"])
        };
        let got = fm.format(code, lang(tag));
        match (c.get("error").and_then(Value::as_str), got) {
            (Some(e), Err(_)) if e.ends_with("MalformedNumberFormatException") => {}
            (Some(e), Ok(f)) if e.ends_with("MalformedNumberFormatException") => {
                failures.push(format!("{tag} {code:?}: AOO rejects it, we parse {:?}", f.code()))
            }
            (Some(_), _) => continue,
            (None, Err(pos)) => failures.push(format!("{tag} {code:?}: error at {pos}")),
            (None, Ok(f)) => {
                let want = c["text"].as_str().unwrap();
                let out = match c.get("string").and_then(Value::as_str) {
                    Some(s) => f.output_text(s).map(|o| o.text).unwrap_or_else(|| s.to_string()),
                    None => f.output(c["value"].as_f64().unwrap()).text,
                };
                if out != want {
                    failures.push(format!("{tag} {code:?} {what}: want {want:?}, got {out:?}"));
                }
            }
        }
        checked += 1;
    }
    if let Ok(p) = std::env::var("RSO_NUMFMT_FAILURES") {
        std::fs::write(p, failures.join("\n")).expect("writes the failure list");
    }
    if !failures.is_empty() {
        let n = failures.len();
        failures.truncate(80);
        panic!("{n} of {checked} cases differ from AOO:\n{}", failures.join("\n"));
    }
}
