//! Tests for `tend --draft`, on real git repositories.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use super::*;
use crate::gh::tests::temp_dir;

const PATH: &str = "docs/decisions/planting.md";

const RECORD: &str = "---
status: accepted
area: process
scope: repo
---

# Planting

The garden is sown in spring, rather than autumn, so the seedlings live. The cost is a later harvest.

## Decision

- Sow after the last frost.

## Options considered

- **Spring (chosen):** the seedlings live.
- **Autumn:** frost takes them.

## Consequences

- A later harvest.

## History

- 2026-12-18: first recorded (#1).
";

const INDEX: &str = "# Decision records

The estate-wide records are [Muniment's](https://github.com/vixygrey/muniment/tree/main/docs/decisions).

<!-- tend:topics -->
No decision records yet.
<!-- /tend:topics -->
";

/// A git repository holding `files` and the status fixtures, with no commits.
fn repository(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = temp_dir(&format!("draft-{name}"));
    let status = Command::new("git")
        .arg("-C")
        .arg(&dir)
        .args(["init", "-q"])
        .status()
        .unwrap();
    assert!(status.success());
    for (path, text) in files.iter().chain(crate::status::tests::FIXTURES.iter()) {
        let path = dir.join(path);
        if !path.exists() {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }
    dir
}

fn problems(dir: &Path, text: &str) -> Vec<String> {
    check(dir, PATH, text, &Inputs::default())
        .unwrap()
        .problems
        .iter()
        .map(ToString::to_string)
        .collect()
}

/// Every file under `dir` but `.git`, with its bytes.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in std::fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            if path.ends_with(".git") {
                continue;
            }
            if path.is_dir() {
                pending.push(path);
            } else {
                files.insert(path.clone(), std::fs::read(&path).unwrap());
            }
        }
    }
    files
}

#[test]
fn a_draft_is_checked_as_if_it_were_at_its_path() {
    let dir = repository("new", &[("docs/decisions/README.md", INDEX)]);
    assert_eq!(problems(&dir, RECORD), Vec::<String>::new());
    let broken = RECORD.replace(" (chosen)", "");
    assert_eq!(
        problems(&dir, &broken),
        [format!(
            "{PATH}:15: exactly one option is marked (chosen); 0 are."
        )]
    );
    // Without the draft, the repository has no record at all.
    assert_eq!(tend::check(&dir, &Inputs::default()).unwrap().records, 0);
}

#[test]
fn a_draft_replaces_the_file_at_its_path() {
    let broken = RECORD.replace(" (chosen)", "");
    let dir = repository(
        "replaced",
        &[("docs/decisions/README.md", INDEX), (PATH, &broken)],
    );
    assert_eq!(problems(&dir, RECORD), Vec::<String>::new());
    assert_eq!(std::fs::read_to_string(dir.join(PATH)).unwrap(), broken);
}

#[test]
fn only_the_drafts_own_problems_are_printed() {
    let other = RECORD
        .replace(" (chosen)", "")
        .replace("Planting", "Weeding");
    let dir = repository(
        "others",
        &[
            ("docs/decisions/README.md", INDEX),
            ("docs/decisions/weeding.md", &other),
        ],
    );
    let whole = tend::check(&dir, &Inputs::default()).unwrap();
    assert!(
        whole
            .problems
            .iter()
            .any(|problem| problem.path == "docs/decisions/weeding.md")
    );
    let draft = check(&dir, PATH, RECORD, &Inputs::default()).unwrap();
    assert_eq!(draft.problems, Vec::new());
    assert_eq!(draft.warnings, Vec::new());
    assert_eq!(draft.notes, Vec::new());
    // The draft no longer stands in once the check is done.
    assert_eq!(super::path(), None);
}

#[test]
fn a_draft_check_says_what_it_leaves_out() {
    assert_eq!(
        note(PATH),
        "docs/decisions/planting.md:0: note: checked as a draft; problems in other files are not shown"
    );
}

#[test]
fn a_path_outside_the_records_and_specs_is_wrong_usage() {
    for fine in [PATH, "docs/specs/vault.md"] {
        assert_eq!(path_problem(fine), None, "{fine}");
    }
    for wrong in [
        "docs/decisions/README.md",
        "docs/decisions/_template.md",
        "docs/specs/README.md",
        "docs/decisions/planting.txt",
        "docs/decisions/.md",
        "docs/decisions/old/planting.md",
        "docs/design/planting.md",
        "docs/requirements/vault.md",
        "./docs/decisions/planting.md",
        "planting.md",
    ] {
        assert!(path_problem(wrong).is_some(), "{wrong}");
    }
}

#[test]
fn a_draft_check_writes_nothing() {
    let dir = repository("still", &[("docs/decisions/README.md", INDEX)]);
    let before = snapshot(&dir);
    check(&dir, PATH, RECORD, &Inputs::default()).unwrap();
    check(&dir, "docs/specs/vault.md", "# Vault\n", &Inputs::default()).unwrap();
    assert_eq!(snapshot(&dir), before);
}
