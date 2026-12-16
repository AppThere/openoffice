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

/// `TEST_F(fixture, name)` and `TEST(fixture, name)` in a C++ file.
pub fn gtest(source: &str) -> Vec<Found> {
    let _ = source;
    todo!("scan gtest macros")
}

/// `CPPUNIT_TEST(name)` inside `CPPUNIT_TEST_SUITE(fixture)`.
pub fn cppunit(source: &str) -> Vec<Found> {
    let _ = source;
    todo!("scan cppunit macros")
}

/// JUnit 4 `@Test` methods. `suite` is `testuno` or `testgui`; the group is the class name.
pub fn junit(source: &str, suite: &'static str) -> Vec<Found> {
    let _ = (source, suite);
    todo!("scan JUnit @Test methods")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_gtest_cases() {
        let src = "#include <x>\n\nTEST_F(b2dhommatrix, equal)\n{\n}\nTEST(Plain, two) {}\n// TEST_F(not, this)\n";
        let found = gtest(src);
        assert_eq!(
            found,
            vec![
                Found { suite: "gtest", group: "b2dhommatrix".into(), name: "equal".into(), line: 3 },
                Found { suite: "gtest", group: "Plain".into(), name: "two".into(), line: 6 },
            ]
        );
    }

    #[test]
    fn finds_cppunit_cases() {
        let src = "class T {\n    CPPUNIT_TEST_SUITE(SwDocTest);\n    CPPUNIT_TEST(randomTest);\n    CPPUNIT_TEST(testPageDesc);\n    CPPUNIT_TEST_SUITE_END();\n};\n";
        let found = cppunit(src);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0], Found { suite: "cppunit", group: "SwDocTest".into(), name: "randomTest".into(), line: 3 });
        assert_eq!(found[1].name, "testPageDesc");
    }

    #[test]
    fn finds_junit_cases() {
        let src = "package fvt.uno.sw;\npublic class CharacterBackColor {\n  @Before\n  public void setUp() {}\n  @Test\n  public void testCharacterBackColorSetting() throws Exception {\n  }\n  @Test(timeout = 10)\n  public void other() {}\n  @Ignore(\"x\") @Test public void ignoredOne() {}\n}\n";
        let found = junit(src, "testuno");
        let names: Vec<_> = found.iter().map(|f| (f.group.as_str(), f.name.as_str(), f.line)).collect();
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
