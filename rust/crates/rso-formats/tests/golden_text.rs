//! Plain text export against AOO 4.1.17's own "Text (encoded)" export of the corpus documents.
//! Each golden line is one paragraph; the test counts the paragraphs that match.

use std::path::{Path, PathBuf};

use rso_odf::OdtDocument;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// How many lines of `a` and `b` line up, by longest common subsequence.
fn matching(a: &[&str], b: &[&str]) -> usize {
    if a == b {
        return a.len();
    }
    let mut prev = vec![0u32; b.len() + 1];
    let mut cur = vec![0u32; b.len() + 1];
    for x in a {
        for (j, y) in b.iter().enumerate() {
            cur[j + 1] = if x == y {
                prev[j] + 1
            } else {
                cur[j].max(prev[j + 1])
            };
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()] as usize
}

#[test]
fn text_export_matches_aoo_on_99_percent_of_paragraphs() {
    let oracle = std::fs::read_to_string(repo().join("rust/tests/golden/oracle.toml")).unwrap();
    let table: toml::Table = oracle.parse().unwrap();
    let (mut total, mut matched) = (0usize, 0usize);
    let mut worst = Vec::new();
    for d in table["doc"].as_array().unwrap() {
        let path = d["path"].as_str().unwrap();
        let l = path.to_ascii_lowercase();
        if !(l.ends_with(".odt") || l.ends_with(".ott")) || d["status"].as_str() != Some("ok") {
            continue;
        }
        let golden_path = repo().join("rust/tests/golden").join(path).join("text.txt");
        let Ok(golden) = std::fs::read_to_string(&golden_path) else {
            continue;
        };
        let golden = golden.strip_prefix('\u{feff}').unwrap_or(&golden).to_string();
        let doc = OdtDocument::open(&std::fs::read(repo().join(path)).unwrap()).unwrap();
        let ours = rso_formats::txt::export(&doc.text);
        let g: Vec<&str> = golden.lines().collect();
        let o: Vec<&str> = ours.lines().collect();
        let m = matching(&g, &o);
        total += g.len();
        matched += m;
        if m < g.len() {
            worst.push((g.len() - m, g.len(), path.to_string()));
        }
    }
    worst.sort();
    worst.reverse();
    for (miss, n, p) in worst.iter().take(25) {
        eprintln!("{miss:5} of {n:5} lines differ: {p}");
    }
    let pct = matched as f64 * 100.0 / total.max(1) as f64;
    eprintln!("{matched} of {total} paragraphs match ({pct:.2}%)");
    assert!(total > 5000, "only {total} golden paragraphs");
    assert!(pct >= 99.0, "{pct:.2}% of paragraphs match");
}
