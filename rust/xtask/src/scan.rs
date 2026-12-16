//! Finds test cases in AOO's sources.

/// One test case in AOO's own suites.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// `gtest`, `cppunit`, `testuno` or `testgui`.
    pub suite: &'static str,
    /// The fixture or class.
    pub group: String,
    pub name: String,
    /// 1-based line.
    pub line: usize,
}

/// Lines of C++ or Java with comments blanked out, so commented-out tests are not counted.
/// Line numbers are kept.
fn code_lines(source: &str) -> Vec<String> {
    let mut in_block = false;
    source
        .lines()
        .map(|line| {
            let mut out = String::new();
            let mut rest = line;
            loop {
                if in_block {
                    match rest.find("*/") {
                        Some(end) => {
                            rest = &rest[end + 2..];
                            in_block = false;
                        }
                        None => break,
                    }
                } else {
                    let line_comment = rest.find("//");
                    let block = rest.find("/*");
                    match (line_comment, block) {
                        (Some(l), b) if b.is_none_or(|b| l < b) => {
                            out.push_str(&rest[..l]);
                            break;
                        }
                        (_, Some(b)) => {
                            out.push_str(&rest[..b]);
                            rest = &rest[b + 2..];
                            in_block = true;
                        }
                        _ => {
                            out.push_str(rest);
                            break;
                        }
                    }
                }
            }
            out
        })
        .collect()
}

/// The comma-separated arguments of `macro_name(...)` starting on `lines[i]`, if the line holds
/// that macro as a whole word. Arguments may continue onto the next lines.
fn macro_args(lines: &[String], i: usize, macro_name: &str) -> Option<Vec<String>> {
    let line = &lines[i];
    let mut search = 0;
    let start = loop {
        let at = search + line[search..].find(macro_name)?;
        let before_ok = at == 0 || !is_ident(line[..at].chars().next_back()?);
        let after = line[at + macro_name.len()..].trim_start();
        if before_ok && after.starts_with('(') {
            break line.len() - after.len() + 1;
        }
        search = at + macro_name.len();
    };
    let mut text = line[start..].to_string();
    let mut next = i + 1;
    while !text.contains(')') && next < lines.len() && next < i + 4 {
        text.push(' ');
        text.push_str(&lines[next]);
        next += 1;
    }
    let inner = &text[..text.find(')')?];
    Some(inner.split(',').map(|a| a.trim().to_string()).collect())
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn valid_ident(s: &str) -> bool {
    !s.is_empty() && s.chars().all(is_ident)
}

/// `TEST_F(fixture, name)` and `TEST(fixture, name)` in a C++ file.
pub fn gtest(source: &str) -> Vec<Found> {
    let lines = code_lines(source);
    let mut found = Vec::new();
    for i in 0..lines.len() {
        for m in ["TEST_F", "TEST"] {
            if let Some(args) = macro_args(&lines, i, m)
                && let [group, name] = args.as_slice()
                && valid_ident(group)
                && valid_ident(name)
            {
                found.push(Found {
                    suite: "gtest",
                    group: group.clone(),
                    name: name.clone(),
                    line: i + 1,
                });
                break;
            }
        }
    }
    found
}

/// `CPPUNIT_TEST(name)` inside `CPPUNIT_TEST_SUITE(fixture)`.
pub fn cppunit(source: &str) -> Vec<Found> {
    let lines = code_lines(source);
    let mut found = Vec::new();
    let mut group = String::new();
    for i in 0..lines.len() {
        if let Some(args) = macro_args(&lines, i, "CPPUNIT_TEST_SUITE") {
            group = args.first().cloned().unwrap_or_default();
        } else if let Some(args) = macro_args(&lines, i, "CPPUNIT_TEST")
            && let [name] = args.as_slice()
            && valid_ident(name)
        {
            found.push(Found {
                suite: "cppunit",
                group: group.clone(),
                name: name.clone(),
                line: i + 1,
            });
        }
    }
    found
}

/// JUnit 4 `@Test` methods. `suite` is `testuno` or `testgui`; the group is the class name.
pub fn junit(source: &str, suite: &'static str) -> Vec<Found> {
    let lines = code_lines(source);
    let mut found = Vec::new();
    let mut class = String::new();
    let mut pending = false;
    for (i, line) in lines.iter().enumerate() {
        let words: Vec<&str> = line
            .split(|c: char| !(is_ident(c) || c == '@'))
            .filter(|w| !w.is_empty())
            .collect();
        if class.is_empty() {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            if let Some(at) = tokens.iter().position(|w| *w == "class")
                && let Some(name) = tokens.get(at + 1)
            {
                class = name.chars().take_while(|&c| is_ident(c)).collect();
            }
        }
        let mut rest = words.as_slice();
        while !rest.is_empty() {
            if rest[0] == "@Test" {
                pending = true;
            } else if pending && rest[0] == "void" && rest.len() > 1 {
                found.push(Found {
                    suite,
                    group: class.clone(),
                    name: rest[1].to_string(),
                    line: i + 1,
                });
                pending = false;
            }
            rest = &rest[1..];
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_gtest_cases() {
        let src =
            "#include <x>\n\nTEST_F(b2dhommatrix, equal)\n{\n}\nTEST(Plain, two) {}\n// TEST_F(not, this)\n";
        let found = gtest(src);
        assert_eq!(
            found,
            vec![
                Found {
                    suite: "gtest",
                    group: "b2dhommatrix".into(),
                    name: "equal".into(),
                    line: 3
                },
                Found {
                    suite: "gtest",
                    group: "Plain".into(),
                    name: "two".into(),
                    line: 6
                },
            ]
        );
    }

    #[test]
    fn finds_cppunit_cases() {
        let src = "class T {\n    CPPUNIT_TEST_SUITE(SwDocTest);\n    CPPUNIT_TEST(randomTest);\n    CPPUNIT_TEST(testPageDesc);\n    CPPUNIT_TEST_SUITE_END();\n};\n";
        let found = cppunit(src);
        assert_eq!(found.len(), 2);
        assert_eq!(
            found[0],
            Found {
                suite: "cppunit",
                group: "SwDocTest".into(),
                name: "randomTest".into(),
                line: 3
            }
        );
        assert_eq!(found[1].name, "testPageDesc");
    }

    #[test]
    fn finds_junit_cases() {
        let src = "package fvt.uno.sw;\npublic class CharacterBackColor {\n  @Before\n  public void setUp() {}\n  @Test\n  public void testCharacterBackColorSetting() throws Exception {\n  }\n  @Test(timeout = 10)\n  public void other() {}\n  @Ignore(\"x\") @Test public void ignoredOne() {}\n}\n";
        let found = junit(src, "testuno");
        let names: Vec<_> = found
            .iter()
            .map(|f| (f.group.as_str(), f.name.as_str(), f.line))
            .collect();
        assert_eq!(
            names,
            [
                ("CharacterBackColor", "testCharacterBackColorSetting", 6),
                ("CharacterBackColor", "other", 9),
                ("CharacterBackColor", "ignoredOne", 10),
            ]
        );
    }
}
