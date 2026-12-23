//! The macro recorder (Tools > Macros > Record Macro): every command run while it is on, kept
//! as JSON for `rso` and the MCP server to play back, and written out as the StarBasic that
//! AOO's recorder writes (`framework/source/recording/dispatchrecorder.cxx`), so a recorded
//! macro runs in AOO too.

use serde_json::{Map, Value, json};

use crate::session::Session;
use crate::{CommandError, CommandSpec};

/// One recorded command.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: &'static str,
    pub uno: Option<&'static str>,
    pub params: Value,
}

/// Commands recorded so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recorder {
    entries: Vec<Entry>,
}

const RULE: &str = "rem ----------------------------------------------------------------------\n";

impl Recorder {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn record(&mut self, spec: &CommandSpec<Session>, params: &Value) {
        self.entries.push(Entry {
            id: spec.id,
            uno: spec.uno,
            params: params.clone(),
        });
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(crate) fn truncate(&mut self, n: usize) {
        self.entries.truncate(n);
    }

    /// The recording as JSON: `[{"command": ".uno:InsertText", "params": {"Text": "Hi"}}]`.
    /// Commands with no `.uno:` name go by their id.
    pub fn to_json(&self) -> Value {
        Value::Array(
            self.entries
                .iter()
                .map(|e| json!({ "command": e.uno.unwrap_or(e.id), "params": e.params }))
                .collect(),
        )
    }

    /// The recording as a StarBasic `sub`, laid out as AOO's recorder lays it out. A command
    /// with no `.uno:` name has no dispatch, so it is kept as a comment.
    pub fn to_basic(&self, name: &str) -> String {
        let mut s = format!("sub {name}\n");
        s.push_str(RULE);
        s.push_str("rem define variables\n");
        s.push_str("dim document   as object\n");
        s.push_str("dim dispatcher as object\n");
        s.push_str(RULE);
        s.push_str("rem get access to the document\n");
        s.push_str("document   = ThisComponent.CurrentController.Frame\n");
        s.push_str("dispatcher = createUnoService(\"com.sun.star.frame.DispatchHelper\")\n\n");
        for (n, e) in self.entries.iter().enumerate() {
            s.push_str(RULE);
            let Some(uno) = e.uno else {
                s.push_str(&format!("rem rso {} {}\n\n", e.id, e.params));
                continue;
            };
            let args = flatten(&e.params);
            let array = format!("args{}", n + 1);
            if args.is_empty() {
                s.push_str(&format!(
                    "dispatcher.executeDispatch(document, \"{uno}\", \"\", 0, Array())\n\n"
                ));
                continue;
            }
            s.push_str(&format!(
                "dim {array}({}) as new com.sun.star.beans.PropertyValue\n",
                args.len() - 1
            ));
            for (i, (k, v)) in args.iter().enumerate() {
                s.push_str(&format!("{array}({i}).Name = \"{k}\"\n"));
                s.push_str(&format!("{array}({i}).Value = {}\n", basic_value(v)));
            }
            s.push('\n');
            s.push_str(&format!(
                "dispatcher.executeDispatch(document, \"{uno}\", \"\", 0, {array}())\n\n"
            ));
        }
        s.push_str("end sub\n");
        s
    }
}

/// Arguments as AOO passes them: nested objects become dotted names (`SearchItem.SearchString`).
fn flatten(params: &Value) -> Vec<(String, Value)> {
    fn go(prefix: &str, v: &Value, out: &mut Vec<(String, Value)>) {
        match v {
            Value::Object(m) => {
                for (k, v) in m {
                    let name = if prefix.is_empty() {
                        k.clone()
                    } else {
                        format!("{prefix}.{k}")
                    };
                    go(&name, v, out);
                }
            }
            Value::Null => {}
            other => out.push((prefix.to_string(), other.clone())),
        }
    }
    let mut out = Vec::new();
    go("", params, &mut out);
    out
}

/// A value as Basic source. Strings use `CHR$` for quotes and control characters, as AOO's
/// recorder does.
pub fn basic_value(v: &Value) -> String {
    match v {
        Value::String(s) => basic_string(s),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::Array(a) => format!(
            "Array({})",
            a.iter().map(basic_value).collect::<Vec<_>>().join(", ")
        ),
        Value::Null => "Empty".into(),
        Value::Object(_) => basic_string(&v.to_string()),
    }
}

fn basic_string(s: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut cur = String::new();
    for c in s.chars() {
        if (c as u32) < 32 || c == '"' {
            if !cur.is_empty() {
                parts.push(format!("\"{cur}\""));
                cur.clear();
            }
            parts.push(format!("CHR$({})", c as u32));
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() || parts.is_empty() {
        parts.push(format!("\"{cur}\""));
    }
    parts.join(" + ")
}

/// Reads back the dispatches of a recorded Basic macro: each `executeDispatch` with the
/// arguments set up for it. Anything else in the macro is left out.
pub fn parse_basic(src: &str) -> Result<Vec<(String, Value)>, String> {
    let mut arrays: std::collections::HashMap<String, Vec<(String, Value)>> = Default::default();
    let mut out = Vec::new();
    for (n, raw) in src.lines().enumerate() {
        let line = raw.trim();
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("rem") || line.starts_with('\'') || line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("dispatcher.executeDispatch(") {
            let args = split_args(rest.trim_end_matches(')'));
            let [_, url, _, _, arr] = args.as_slice() else {
                return Err(format!("line {}: can't read the dispatch", n + 1));
            };
            let url = parse_value(url).map_err(|e| format!("line {}: {e}", n + 1))?;
            let url = url
                .as_str()
                .ok_or_else(|| format!("line {}: the URL isn't a string", n + 1))?;
            let mut params = Map::new();
            let name = arr.trim().trim_end_matches("()").trim_end_matches('(');
            if name != "Array" {
                for (k, v) in arrays.get(name).cloned().unwrap_or_default() {
                    params.insert(k, v);
                }
            }
            out.push((url.to_string(), Value::Object(params)));
            continue;
        }
        // argsN(i).Name = "X" / argsN(i).Value = ...
        if let Some((lhs, rhs)) = line.split_once('=') {
            let lhs = lhs.trim();
            if let Some((arr, rest)) = lhs.split_once('(')
                && let Some((idx, field)) = rest.split_once(").")
            {
                let i: usize = idx
                    .trim()
                    .parse()
                    .map_err(|_| format!("line {}: bad index", n + 1))?;
                let slot = arrays.entry(arr.to_string()).or_default();
                if slot.len() <= i {
                    slot.resize(i + 1, (String::new(), Value::Null));
                }
                let v = parse_value(rhs.trim()).map_err(|e| format!("line {}: {e}", n + 1))?;
                match field.trim().to_ascii_lowercase().as_str() {
                    "name" => slot[i].0 = v.as_str().unwrap_or_default().to_string(),
                    "value" => slot[i].1 = v,
                    _ => {}
                }
            }
        }
    }
    Ok(out)
}

fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut cur, mut quoted, mut depth) = (String::new(), false, 0);
    for c in s.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                cur.push(c);
            }
            '(' if !quoted => {
                depth += 1;
                cur.push(c);
            }
            ')' if !quoted => {
                depth -= 1;
                cur.push(c);
            }
            ',' if !quoted && depth == 0 => out.push(std::mem::take(&mut cur).trim().to_string()),
            _ => cur.push(c),
        }
    }
    out.push(cur.trim().to_string());
    out
}

/// A Basic value as the recorder writes them: strings joined with `+` or `&`, `CHR$(n)`,
/// numbers, `true`/`false` and `Array(...)`.
fn parse_value(s: &str) -> Result<Value, String> {
    let s = s.trim();
    if s.eq_ignore_ascii_case("true") {
        return Ok(Value::Bool(true));
    }
    if s.eq_ignore_ascii_case("false") {
        return Ok(Value::Bool(false));
    }
    if let Ok(i) = s.parse::<i64>() {
        return Ok(json!(i));
    }
    if let Ok(f) = s.parse::<f64>() {
        return Ok(json!(f));
    }
    if let Some(inner) = s.strip_prefix("Array(").and_then(|r| r.strip_suffix(')')) {
        if inner.trim().is_empty() {
            return Ok(Value::Array(vec![]));
        }
        return split_args(inner)
            .iter()
            .map(|a| parse_value(a))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array);
    }
    // A string expression.
    let mut out = String::new();
    let mut rest = s;
    loop {
        rest = rest.trim_start();
        if let Some(r) = rest.strip_prefix('"') {
            let mut lit = String::new();
            let mut chars = r.char_indices().peekable();
            let mut end = None;
            while let Some((i, c)) = chars.next() {
                if c == '"' {
                    if chars.peek().map(|(_, c)| *c) == Some('"') {
                        lit.push('"');
                        chars.next();
                    } else {
                        end = Some(i + 1);
                        break;
                    }
                } else {
                    lit.push(c);
                }
            }
            let end = end.ok_or("a string isn't closed")?;
            out.push_str(&lit);
            rest = &r[end..];
        } else if rest.len() >= 5 && rest[..5].eq_ignore_ascii_case("chr$(") {
            let close = rest.find(')').ok_or("CHR$ isn't closed")?;
            let n: u32 = rest[5..close].trim().parse().map_err(|_| "bad CHR$ code")?;
            out.push(char::from_u32(n).ok_or("bad CHR$ code")?);
            rest = &rest[close + 1..];
        } else {
            return Err(format!("can't read `{s}`"));
        }
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        rest = rest
            .strip_prefix('+')
            .or_else(|| rest.strip_prefix('&'))
            .ok_or_else(|| format!("can't read `{s}`"))?;
    }
    Ok(Value::String(out))
}

/// Plays back a recording, as JSON (what [`Recorder::to_json`] writes) or as recorded Basic.
/// Each command runs on its own, so Undo takes them back one at a time, as in AOO.
pub fn play(session: &mut Session, macro_text: &str) -> Result<usize, (usize, CommandError)> {
    let commands: Vec<(String, Value)> = match serde_json::from_str::<Value>(macro_text) {
        Ok(Value::Array(items)) => items
            .into_iter()
            .map(|i| {
                (
                    i["command"].as_str().unwrap_or_default().to_string(),
                    i.get("params").cloned().unwrap_or_else(|| json!({})),
                )
            })
            .collect(),
        _ => parse_basic(macro_text).map_err(|message| {
            (
                0,
                CommandError::InvalidParams {
                    id: "macro".into(),
                    message,
                },
            )
        })?,
    };
    for (i, (name, params)) in commands.iter().enumerate() {
        session.run(name, params).map_err(|e| (i, e))?;
    }
    Ok(commands.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_use_chr_for_quotes_and_control_characters() {
        assert_eq!(basic_value(&json!("a\"b")), "\"a\" + CHR$(34) + \"b\"");
        assert_eq!(basic_value(&json!("\t")), "CHR$(9)");
        assert_eq!(basic_value(&json!("")), "\"\"");
        assert_eq!(parse_value("\"a\" + CHR$(34) + \"b\"").unwrap(), json!("a\"b"));
        assert_eq!(parse_value("\"x\" & CHR$(9)").unwrap(), json!("x\t"));
        assert_eq!(parse_value("3").unwrap(), json!(3));
        assert_eq!(parse_value("true").unwrap(), json!(true));
    }

    #[test]
    fn dispatches_read_back() {
        let src = r#"sub Main
rem ----------------------------------------------------------------------
dim document   as object
document   = ThisComponent.CurrentController.Frame
dim args1(1) as new com.sun.star.beans.PropertyValue
args1(0).Name = "Count"
args1(0).Value = 2
args1(1).Name = "Select"
args1(1).Value = false

dispatcher.executeDispatch(document, ".uno:GoRight", "", 0, args1())
dispatcher.executeDispatch(document, ".uno:Bold", "", 0, Array())
end sub
"#;
        let d = parse_basic(src).unwrap();
        assert_eq!(d.len(), 2);
        assert_eq!(
            d[0],
            (".uno:GoRight".into(), json!({"Count": 2, "Select": false}))
        );
        assert_eq!(d[1], (".uno:Bold".into(), json!({})));
    }
}
