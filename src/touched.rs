//! Notes each requirement whose `Test:` names a test a change touches, finding a test's short
//! name in the changed lines and the lines enclosing them (decisions/touched-tests.md,
//! requirements/touched-tests.md).

use std::path::Path;

use crate::tend::{Error, Problem, git, run_git};

/// One requirement, as the notes need it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cited {
    /// The line holding its ID.
    pub(crate) line: usize,
    pub(crate) id: String,
    /// The test names its `Test:` line gives, in order.
    pub(crate) tests: Vec<String>,
}

/// The notes for the change from the merge base of `base` and `HEAD` to `HEAD`, for each area's
/// requirements: its path, and each requirement's line, ID, and test names.
pub(crate) fn notes(
    root: &Path,
    base: &str,
    areas: &[(&str, &[Cited])],
) -> Result<Vec<Problem>, Error> {
    if areas
        .iter()
        .all(|(_, cited)| cited.iter().all(|cited| cited.tests.is_empty()))
    {
        return Ok(Vec::new());
    }
    let merge_base = git(root, &["merge-base", base, "HEAD"])?.trim().to_string();
    let diff = lossy(
        root,
        &[
            "-c",
            "core.quotePath=false",
            "diff",
            "-U0",
            "--no-renames",
            "--no-color",
            "--no-ext-diff",
            &format!("{base}...HEAD"),
        ],
    )?;
    let mut lines: Vec<String> = Vec::new();
    for change in changes(&diff) {
        let (revision, path) = if change.added {
            ("HEAD", &change.path)
        } else {
            (merge_base.as_str(), &change.path)
        };
        let Some(text) = file_at(root, revision, path)? else {
            continue;
        };
        let file: Vec<&str> = text.lines().collect();
        for at in &change.lines {
            lines.extend(enclosing(&file, *at).into_iter().map(str::to_string));
        }
    }
    let mut found = Vec::new();
    let mut ordered: Vec<&(&str, &[Cited])> = areas.iter().collect();
    ordered.sort_by(|a, b| a.0.cmp(b.0));
    for (path, cited) in ordered {
        let mut cited: Vec<&Cited> = cited.iter().collect();
        cited.sort_by_key(|cited| cited.line);
        for Cited { line, id, tests } in cited {
            let touched: Vec<&str> = tests
                .iter()
                .filter(|name| lines.iter().any(|text| holds_name(text, short_name(name))))
                .map(String::as_str)
                .collect();
            if !touched.is_empty() {
                found.push(Problem {
                    path: (*path).to_string(),
                    line: *line,
                    message: format!(
                        "{id} cites tests this change touches: {}",
                        touched.join(", ")
                    ),
                });
            }
        }
    }
    Ok(found)
}

/// The lines one file's hunks add, in its file at `HEAD`, or remove, in its file at the merge
/// base; 0-based.
#[derive(Debug, PartialEq, Eq)]
struct Change {
    path: String,
    added: bool,
    lines: Vec<usize>,
}

/// Each file's added and removed lines, from `git diff -U0` output (TOUCH-1).
fn changes(diff: &str) -> Vec<Change> {
    let mut found: Vec<Change> = Vec::new();
    let mut old_path: Option<String> = None;
    let mut new_path: Option<String> = None;
    let (mut old_line, mut new_line) = (0usize, 0usize);
    let mut in_hunk = false;
    let push = |found: &mut Vec<Change>, path: &Option<String>, added: bool, line: usize| {
        let Some(path) = path else {
            return;
        };
        match found
            .iter_mut()
            .find(|change| &change.path == path && change.added == added)
        {
            Some(change) => change.lines.push(line),
            None => found.push(Change {
                path: path.clone(),
                added,
                lines: vec![line],
            }),
        }
    };
    for line in diff.lines() {
        if line.starts_with("diff --git ") {
            old_path = None;
            new_path = None;
            in_hunk = false;
        } else if !in_hunk && let Some(path) = line.strip_prefix("--- ") {
            old_path = side_path(path, "a/");
        } else if !in_hunk && let Some(path) = line.strip_prefix("+++ ") {
            new_path = side_path(path, "b/");
        } else if let Some(header) = line.strip_prefix("@@ -") {
            let mut parts = header.split(' ');
            old_line = start(parts.next().unwrap_or(""));
            new_line = start(parts.next().unwrap_or("").trim_start_matches('+'));
            in_hunk = true;
        } else if in_hunk && line.starts_with('-') {
            push(&mut found, &old_path, false, old_line.saturating_sub(1));
            old_line += 1;
        } else if in_hunk && line.starts_with('+') {
            push(&mut found, &new_path, true, new_line.saturating_sub(1));
            new_line += 1;
        }
    }
    found
}

/// A diff header's path, or none for `/dev/null`.
fn side_path(path: &str, prefix: &str) -> Option<String> {
    let path = path.trim_end_matches('\t');
    let path = path
        .strip_prefix('"')
        .and_then(|path| path.strip_suffix('"'))
        .unwrap_or(path);
    path.strip_prefix(prefix).map(str::to_string)
}

/// The first line number of a hunk range, `N` or `N,M`.
fn start(range: &str) -> usize {
    range
        .split(',')
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

/// A changed line, at 0-based `at`, and its enclosing lines: walking up, each non-blank line
/// with fewer leading spaces and tabs than every non-blank line after it up to and including
/// the changed line (TOUCH-3).
fn enclosing<'a>(file: &[&'a str], at: usize) -> Vec<&'a str> {
    let Some(changed) = file.get(at) else {
        return Vec::new();
    };
    let mut found = vec![*changed];
    let mut least = if changed.trim().is_empty() {
        usize::MAX
    } else {
        indent(changed)
    };
    for line in file[..at].iter().rev() {
        if line.trim().is_empty() {
            continue;
        }
        let width = indent(line);
        if width < least {
            found.push(line);
            least = width;
            if least == 0 {
                break;
            }
        }
    }
    found
}

/// A line's leading spaces and tabs, each counting 1.
fn indent(line: &str) -> usize {
    line.chars().take_while(|c| *c == ' ' || *c == '\t').count()
}

/// A test's short name: its name after the last `::`, or the whole name (TOUCH-4).
fn short_name(name: &str) -> &str {
    name.rsplit_once("::").map_or(name, |(_, short)| short)
}

/// Whether `text` holds `name` with no letter, digit, or `_` just before or after it.
fn holds_name(text: &str, name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let word = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(name).any(|(at, _)| {
        let before = text[..at].chars().next_back().is_none_or(|c| !word(c));
        let after = text[at + name.len()..]
            .chars()
            .next()
            .is_none_or(|c| !word(c));
        before && after
    })
}

/// git's output, read lossily, so a file that isn't UTF-8 doesn't stop the notes.
fn lossy(root: &Path, args: &[&str]) -> Result<String, Error> {
    let output = run_git(root, args)?;
    if !output.status.success() {
        return Err(Error::Git {
            args: args.join(" "),
            detail: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// `path` at `revision`, or none when it has no such file.
fn file_at(root: &Path, revision: &str, path: &str) -> Result<Option<String>, Error> {
    let spec = format!("{revision}:{path}");
    if !run_git(root, &["cat-file", "-e", &spec])?.status.success() {
        return Ok(None);
    }
    lossy(root, &["show", &spec]).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::temp_dir;
    use std::process::Command;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static RUNS: AtomicUsize = AtomicUsize::new(0);

    fn git_in(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    const LIB: &str = "pub fn lock() {}

#[cfg(test)]
mod tests {
    #[test]
    fn locks_once() {
        let vault = 1;
        assert_eq!(vault, 1);
    }

    #[test]
    fn unlocks() {
        assert!(true);
    }
}
";

    /// A repository on `main` holding `LIB`, then a branch that commits `changed` in its place.
    fn change(changed: &str) -> std::path::PathBuf {
        let dir = temp_dir(&format!("touched-{}", RUNS.fetch_add(1, Ordering::SeqCst)));
        git_in(&dir, &["init", "-q", "-b", "main"]);
        std::fs::write(dir.join("lib.rs"), LIB).unwrap();
        git_in(&dir, &["add", "-A"]);
        git_in(&dir, &["commit", "-q", "-m", "base"]);
        git_in(&dir, &["switch", "-q", "-c", "change"]);
        std::fs::write(dir.join("lib.rs"), changed).unwrap();
        git_in(&dir, &["commit", "-q", "-am", "change", "--allow-empty"]);
        dir
    }

    fn cited(line: usize, id: &str, tests: &[&str]) -> Cited {
        Cited {
            line,
            id: id.to_string(),
            tests: tests.iter().map(ToString::to_string).collect(),
        }
    }

    fn noted(dir: &Path, cites: &[Cited]) -> Vec<String> {
        notes(dir, "main", &[("docs/requirements/vault.md", cites)])
            .unwrap()
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn added_and_removed_lines_are_read() {
        let diff = "diff --git a/lib.rs b/lib.rs\n--- a/lib.rs\n+++ b/lib.rs\n@@ -3,2 +3 @@ fn x\n-one\n-two\n+three\n@@ -10,0 +11,2 @@\n+four\n+five\n\
                    diff --git a/new.rs b/new.rs\n--- /dev/null\n+++ b/new.rs\n@@ -0,0 +1 @@\n+six\n\
                    diff --git a/logo.png b/logo.png\nBinary files a/logo.png and b/logo.png differ\n";
        assert_eq!(
            changes(diff),
            [
                Change {
                    path: "lib.rs".to_string(),
                    added: false,
                    lines: vec![2, 3]
                },
                Change {
                    path: "lib.rs".to_string(),
                    added: true,
                    lines: vec![2, 10, 11]
                },
                Change {
                    path: "new.rs".to_string(),
                    added: true,
                    lines: vec![0]
                },
            ]
        );
        let removed = change(&LIB.replace(
            "        let vault = 1;\n        assert_eq!(vault, 1);\n",
            "",
        ));
        assert_eq!(
            noted(
                &removed,
                &[cited(5, "VAULT-1", &["vault::tests::locks_once"])]
            ),
            [
                "docs/requirements/vault.md:5: VAULT-1 cites tests this change touches: vault::tests::locks_once"
            ]
        );
    }

    #[test]
    fn enclosing_lines_are_found_by_indentation() {
        let file: Vec<&str> = LIB.lines().collect();
        assert_eq!(
            enclosing(&file, 7),
            [
                "        assert_eq!(vault, 1);",
                "    fn locks_once() {",
                "mod tests {"
            ]
        );
        let blank: Vec<&str> = vec!["mod a {", "    fn b() {", "", "        c();", "", "    }"];
        assert_eq!(
            enclosing(&blank, 4),
            ["", "        c();", "    fn b() {", "mod a {"]
        );
        let tabs: Vec<&str> = vec!["fn a() {", "\tlet b = 1;", "\t\tc();"];
        assert_eq!(
            enclosing(&tabs, 2),
            ["\t\tc();", "\tlet b = 1;", "fn a() {"]
        );
    }

    #[test]
    fn a_test_is_touched_by_its_short_name() {
        assert_eq!(short_name("vault::tests::locks_once"), "locks_once");
        assert_eq!(
            short_name("tend_notes_requirements"),
            "tend_notes_requirements"
        );
        assert!(holds_name("    fn locks_once() {", "locks_once"));
        assert!(!holds_name("    fn locks_once_more() {", "locks_once"));
        assert!(!holds_name("    fn relocks_once() {", "locks_once"));
        assert!(!holds_name("    fn élocks_once() {", "locks_once"));
        assert!(holds_name("it(\"locks once\", () => {", "locks once"));
        let dir = change(&LIB.replace("let vault = 1;", "let vault = 2;"));
        assert_eq!(
            noted(
                &dir,
                &[
                    cited(5, "VAULT-1", &["vault::tests::unlocks"]),
                    cited(9, "VAULT-2", &["vault::tests::locks_once"])
                ]
            ),
            [
                "docs/requirements/vault.md:9: VAULT-2 cites tests this change touches: vault::tests::locks_once"
            ]
        );
    }

    #[test]
    fn each_requirement_is_noted_once() {
        let dir = change(
            &LIB.replace("let vault = 1;", "let vault = 2;")
                .replace("assert!(true);", "assert!(!false);"),
        );
        let both = &[
            "vault::tests::unlocks",
            "vault::tests::other",
            "vault::tests::locks_once",
        ];
        let found = notes(
            &dir,
            "main",
            &[
                (
                    "docs/requirements/z.md",
                    &[cited(3, "Z-1", &["vault::tests::unlocks"])],
                ),
                (
                    "docs/requirements/a.md",
                    &[
                        cited(9, "A-2", both),
                        cited(4, "A-1", &["vault::tests::locks_once"]),
                    ],
                ),
            ],
        )
        .unwrap();
        assert_eq!(
            found.iter().map(ToString::to_string).collect::<Vec<_>>(),
            [
                "docs/requirements/a.md:4: A-1 cites tests this change touches: vault::tests::locks_once",
                "docs/requirements/a.md:9: A-2 cites tests this change touches: vault::tests::unlocks, vault::tests::locks_once",
                "docs/requirements/z.md:3: Z-1 cites tests this change touches: vault::tests::unlocks",
            ]
        );
    }

    #[test]
    fn no_base_no_notes() {
        let dir = change(&LIB.replace("let vault = 1;", "let vault = 2;"));
        std::fs::create_dir_all(dir.join("docs/requirements")).unwrap();
        for (path, text) in crate::status::tests::FIXTURES {
            std::fs::write(dir.join(path), text).unwrap();
        }
        let outcome = crate::tend::check(&dir, &crate::requirements::Inputs::default()).unwrap();
        assert_eq!(outcome.notes, []);
    }
}
