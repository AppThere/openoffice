//! Formula text between AOO's API grammar and ODF's.
//!
//! The API (`XCell::setFormula`, `getFormula`) writes references as `A1`, `$Sheet2.B3` and
//! `A1:B2`; ODF writes them in brackets, `[.A1]`, `[$Sheet2.B3]`, `[.A1:.B2]`, behind a
//! namespace prefix (`of:` for OpenFormula, `oooc:` for OOo's own grammar). Functions, operators
//! and `;` separators are the same in both, so only references and the prefix change. This is
//! the first piece of the formula compiler (`main/formula/source/core/api/FormulaCompiler.cxx`
//! and `main/sc/source/core/tool/compiler.cxx`); the full tokenizer replaces it in milestone 3.

/// Turns an API formula (`=SUM(A1:B2)`) into ODF's (`of:=SUM([.A1:.B2])`).
pub fn to_odf(formula: &str) -> String {
    let body = formula.strip_prefix('=').unwrap_or(formula);
    let mut out = String::from("of:=");
    let b = body.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        match c {
            b'"' => {
                let end = string_end(b, i);
                out.push_str(&body[i..end]);
                i = end;
            }
            _ if starts_reference(b, i) && function_at(body, i).is_some() => {
                let (len, name) = function_at(body, i).expect("checked");
                match crate::addins::by_programmatic(name) {
                    Some(a) if !a.odff_is_builtin => out.push_str(a.odff),
                    Some(a) => out.push_str(&a.programmatic.to_ascii_uppercase()),
                    None => out.push_str(name),
                }
                i += len;
            }
            _ if starts_reference(b, i) => {
                if let Some((len, odf)) = api_reference(&body[i..]) {
                    out.push_str(&odf);
                    i += len;
                } else {
                    let end = word_end(b, i);
                    out.push_str(&body[i..end]);
                    i = end;
                }
            }
            _ => {
                let ch = body[i..].chars().next().expect("in bounds");
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    out
}

/// Turns an ODF formula (`of:=SUM([.A1:.B2])`, `oooc:=…`) into the API grammar
/// (`=SUM(A1:B2)`). A formula in another grammar (`msoxl:`) comes back as written, without its
/// prefix.
pub fn from_odf(formula: &str) -> String {
    let (ns, body) = match formula.split_once(':') {
        Some((ns, rest))
            if rest.starts_with('=') && !ns.is_empty() && ns.chars().all(|c| c.is_ascii_alphanumeric()) =>
        {
            (ns, rest)
        }
        _ => ("", formula),
    };
    if !matches!(ns, "" | "of" | "oooc") {
        return body.to_string();
    }
    let b = body.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'"' => {
                let end = string_end(b, i);
                out.push_str(&body[i..end]);
                i = end;
            }
            _ if starts_reference(b, i) && function_at(body, i).is_some() => {
                let (len, name) = function_at(body, i).expect("checked");
                match crate::addins::by_odf_name(name) {
                    Some(a) => out.push_str(a.programmatic),
                    None => out.push_str(name),
                }
                i += len;
            }
            b'[' => {
                let end = bracket_end(b, i);
                let inner = &body[i + 1..end.saturating_sub(1).max(i + 1)];
                out.push_str(&odf_reference(inner));
                i = end;
            }
            _ => {
                let ch = body[i..].chars().next().expect("in bounds");
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    if !out.starts_with('=') {
        out.insert(0, '=');
    }
    out
}

/// A function name at `i`: a word of letters, digits, `.` and `_` followed by `(`.
fn function_at(s: &str, i: usize) -> Option<(usize, &str)> {
    let b = s.as_bytes();
    if !b[i].is_ascii_alphabetic() {
        return None;
    }
    let mut j = i;
    while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'.' || b[j] == b'_') {
        j += 1;
    }
    (b.get(j) == Some(&b'(')).then(|| (j - i, &s[i..j]))
}

fn string_end(b: &[u8], start: usize) -> usize {
    let mut i = start + 1;
    while i < b.len() {
        if b[i] == b'"' {
            if b.get(i + 1) == Some(&b'"') {
                i += 2;
                continue;
            }
            return i + 1;
        }
        i += 1;
    }
    b.len()
}

fn bracket_end(b: &[u8], start: usize) -> usize {
    let mut i = start + 1;
    let mut quoted = false;
    while i < b.len() {
        match b[i] {
            b'\'' => quoted = !quoted,
            b']' if !quoted => return i + 1,
            _ => {}
        }
        i += 1;
    }
    b.len()
}

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'.' || c == b'$' || c >= 0x80
}

fn word_end(b: &[u8], start: usize) -> usize {
    let mut i = start;
    while i < b.len() && is_word(b[i]) {
        i += 1;
    }
    i.max(start + 1)
}

/// Whether a reference could start at `i`: a letter, `$` or `'` not in the middle of a word.
fn starts_reference(b: &[u8], i: usize) -> bool {
    let c = b[i];
    let boundary = i == 0 || !is_word(b[i - 1]);
    boundary && (c.is_ascii_alphabetic() || c == b'$' || c == b'\'' || c >= 0x80)
}

/// One cell reference in API form: optional `$`sheet`.`, then `$A$1`. Returns its length, its
/// sheet part as written (with the dot), and the cell part.
fn api_cell(s: &str) -> Option<(usize, Option<&str>, &str)> {
    let b = s.as_bytes();
    // A sheet name: quoted, or a word followed by a dot.
    let mut sheet_end = None;
    let mut i = 0;
    if b.first() == Some(&b'$') {
        i = 1;
    }
    if b.get(i) == Some(&b'\'') {
        let mut j = i + 1;
        while j < b.len() {
            if b[j] == b'\'' {
                if b.get(j + 1) == Some(&b'\'') {
                    j += 2;
                    continue;
                }
                break;
            }
            j += 1;
        }
        if b.get(j + 1) == Some(&b'.') {
            sheet_end = Some(j + 1);
        } else {
            return None;
        }
    } else {
        let mut j = i;
        while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_' || b[j] >= 0x80) {
            j += 1;
        }
        if j > i && b.get(j) == Some(&b'.') {
            sheet_end = Some(j);
        }
    }
    let (sheet, rest_at) = match sheet_end {
        Some(e) => (Some(&s[..e]), e + 1),
        None => (None, 0),
    };
    let rest = &s.as_bytes()[rest_at..];
    let len = cell_len(rest)?;
    Some((rest_at + len, sheet, &s[rest_at..rest_at + len]))
}

/// The length of `$A$1` at the start of `b`, if it is a valid cell (at most column AMJ, row
/// 1048576), not followed by more of a name or a `(`.
fn cell_len(b: &[u8]) -> Option<usize> {
    let mut i = 0;
    if b.first() == Some(&b'$') {
        i = 1;
    }
    let l0 = i;
    let mut col: u32 = 0;
    while i < b.len() && b[i].is_ascii_alphabetic() {
        col = col * 26 + (b[i].to_ascii_uppercase() - b'A' + 1) as u32;
        i += 1;
        if i - l0 > 3 {
            return None;
        }
    }
    if i == l0 || col > 1024 {
        return None;
    }
    if b.get(i) == Some(&b'$') {
        i += 1;
    }
    let d0 = i;
    let mut row: u64 = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        row = row * 10 + (b[i] - b'0') as u64;
        i += 1;
    }
    if i == d0 || row == 0 || row > 1_048_576 {
        return None;
    }
    if i < b.len() && (is_word(b[i]) && b[i] != b'.' || b[i] == b'(') {
        return None;
    }
    Some(i)
}

/// An API reference or range at the start of `s`, in ODF form.
fn api_reference(s: &str) -> Option<(usize, String)> {
    let (len1, sheet1, cell1) = api_cell(s)?;
    let first = format!("{}.{}", sheet1.unwrap_or(""), cell1);
    if s.as_bytes().get(len1) == Some(&b':')
        && let Some((len2, sheet2, cell2)) = api_cell(&s[len1 + 1..])
    {
        let second = format!("{}.{}", sheet2.unwrap_or(""), cell2);
        return Some((len1 + 1 + len2, format!("[{first}:{second}]")));
    }
    Some((len1, format!("[{first}]")))
}

/// The inside of an ODF bracket, `.A1:.B2` or `$Sheet2.A1`, in API form.
fn odf_reference(inner: &str) -> String {
    let mut parts = Vec::new();
    let mut quoted = false;
    let mut start = 0;
    for (i, c) in inner.char_indices() {
        match c {
            '\'' => quoted = !quoted,
            ':' if !quoted => {
                parts.push(&inner[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&inner[start..]);
    parts
        .iter()
        .map(|p| p.strip_prefix('.').unwrap_or(p))
        .collect::<Vec<_>>()
        .join(":")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_to_odf() {
        assert_eq!(to_odf("=SUM(A100:B100)"), "of:=SUM([.A100:.B100])");
        assert_eq!(to_odf("=A1+$Sheet2.$B$3"), "of:=[.A1]+[$Sheet2.$B$3]");
        assert_eq!(to_odf("='My sheet'.A1*2"), "of:=['My sheet'.A1]*2");
        assert_eq!(to_odf("=LOG10(A1)&\"B2\""), "of:=LOG10([.A1])&\"B2\"");
        assert_eq!(to_odf("=ABCD1+1"), "of:=ABCD1+1");
        assert_eq!(to_odf("=Sheet1.A1:Sheet1.B2"), "of:=[Sheet1.A1:Sheet1.B2]");
    }

    #[test]
    fn odf_to_api() {
        assert_eq!(from_odf("of:=SUM([.A100:.B100])"), "=SUM(A100:B100)");
        assert_eq!(from_odf("oooc:=[$Sheet2.$B$3]+1"), "=$Sheet2.$B$3+1");
        assert_eq!(from_odf("of:=\"[.A1]\""), "=\"[.A1]\"");
        assert_eq!(from_odf("msoxl:=A1"), "=A1");
        assert_eq!(
            from_odf(&to_odf("=IF(A1>0;\"yes\";B2:C3)")),
            "=IF(A1>0;\"yes\";B2:C3)"
        );
    }

    #[test]
    fn add_in_functions_take_their_programmatic_names() {
        assert_eq!(
            from_odf("of:=IMREAL([.C8])"),
            "=com.sun.star.sheet.addin.Analysis.getImreal(C8)"
        );
        assert_eq!(from_odf("of:=ISEVEN(2)"), "=ISEVEN(2)");
        assert_eq!(
            from_odf("of:=ORG.OPENOFFICE.WEEKS(1;2;0)"),
            "=com.sun.star.sheet.addin.DateFunctions.getDiffWeeks(1;2;0)"
        );
        assert_eq!(
            to_odf("=com.sun.star.sheet.addin.Analysis.getImreal(C8)"),
            "of:=IMREAL([.C8])"
        );
    }
}
