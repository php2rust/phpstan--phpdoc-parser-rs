//! Port of `DifferTest`. The provider rows are recorded
//! (`tests/data/printer.json`, sections `diff` and `diff_with_replacements`).
//!
//! Upstream: phpstan/phpdoc-parser tests/PHPStan/Printer/DifferTest.php

use php2rs_phpstan_phpdoc_parser::printer::{DiffElem, DiffType, Differ};

use crate::common::{PRINTER, rows};

fn format_diff_string(diff: &[DiffElem<'_, char>]) -> String {
    let mut diff_str = String::new();
    for diff_elem in diff {
        let old = diff_elem.old.copied().unwrap_or_default();
        let new = diff_elem.new.copied().unwrap_or_default();
        match diff_elem.r#type {
            DiffType::Keep => diff_str.push(old),
            DiffType::Remove => diff_str.extend(['-', old]),
            DiffType::Add => diff_str.extend(['+', new]),
            DiffType::Replace => diff_str.extend(['/', old, new]),
        }
    }
    diff_str
}

fn failures(
    section: &str,
    diff: impl for<'a> Fn(
        &Differ<fn(&char, &char) -> bool>,
        &'a [char],
        &'a [char],
    ) -> Vec<DiffElem<'a, char>>,
) -> Vec<String> {
    let differ: Differ<fn(&char, &char) -> bool> = Differ::new(|a, b| a == b);
    rows(&PRINTER, section)
        .iter()
        .filter_map(|row| {
            let old: Vec<char> = row["old"].as_str().expect("old").chars().collect();
            let new: Vec<char> = row["new"].as_str().expect("new").chars().collect();
            let actual = format_diff_string(&diff(&differ, &old, &new));
            (row["expected"] != actual.as_str()).then(|| {
                format!(
                    "{}: expected {}, got {actual}",
                    row["name"], row["expected"]
                )
            })
        })
        .collect()
}

#[test]
fn testDiff() {
    let failures = failures("diff", Differ::diff);
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn testDiffWithReplacements() {
    let failures = failures("diff_with_replacements", Differ::diff_with_replacements);
    assert!(failures.is_empty(), "{failures:#?}");
}
