//! Checks that the README and AGENTS.md state the same status level, from Muniment's list
//! (decisions/status-checks.md, requirements/status.md).

use std::path::Path;

use crate::tend::{Error, Problem, read, staged};

/// The README, at the repository's root.
pub const README: &str = "README.md";
/// AGENTS.md, at the repository's root.
pub const AGENTS: &str = "AGENTS.md";
/// The README's status line starts with this.
const README_PREFIX: &str = "> **Status: ";
/// AGENTS.md's status line starts with this.
const AGENTS_PREFIX: &str = "**Current status: ";
/// What ends the level on a status line.
const LEVEL_END: &str = ".**";
/// The levels, copied from Muniment's status record.
pub const LEVELS: [&str; 7] = [
    "pre-implementation",
    "early development",
    "working",
    "released",
    "deployed",
    "in use",
    "pressed",
];

/// One status line: its line number, and its level, when it has a closing `.**`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct StatusLine {
    line: usize,
    level: Option<String>,
}

/// Checks both files' status lines. Every failure is staged, so it is added to `warnings`
/// until v0.5.0 (TEND-15).
pub(crate) fn check(
    root: &Path,
    files: &[String],
    warnings: &mut Vec<Problem>,
) -> Result<(), Error> {
    let mut found = Vec::new();
    let mut levels = Vec::new();
    for (path, prefix) in [(README, README_PREFIX), (AGENTS, AGENTS_PREFIX)] {
        if !files.iter().any(|listed| listed == path) {
            found.push((
                path,
                1,
                format!("the repository has no {path} at its root, to state its status."),
            ));
            continue;
        }
        let text = read(root, path)?;
        let lines = status_lines(&text, prefix);
        match lines.as_slice() {
            [] => found.push((
                path,
                1,
                format!("{path} has no status line; add one starting `{prefix}`, such as `{prefix}working.**`."),
            )),
            [one] => match &one.level {
                None => found.push((path, one.line, format!("the status line has no `{LEVEL_END}` closing its level."))),
                Some(level) => {
                    if !LEVELS.contains(&level.as_str()) {
                        found.push((
                            path,
                            one.line,
                            format!("the level is {level:?}; it is one of {}.", LEVELS.map(|l| format!("{l:?}")).join(", ")),
                        ));
                    }
                    levels.push((path, one.line, level.clone()));
                }
            },
            [_, second, ..] => found.push((
                path,
                second.line,
                format!("{path} has {} status lines; it has exactly one.", lines.len()),
            )),
        }
        for one in &lines {
            if let Some(id) = task_id(&paragraph(&text, one.line)) {
                found.push((
                    path,
                    one.line,
                    format!(
                        "the status names the task ID {id:?}; name issues or milestones instead."
                    ),
                ));
            }
        }
    }
    if let [(_, readme_line, readme), (agents, agents_line, level)] = levels.as_slice()
        && readme != level
    {
        found.push((
            agents,
            *agents_line,
            format!("the level is {level:?}, but {README}:{readme_line} says {readme:?}."),
        ));
    }
    for (path, line, message) in found {
        warnings.push(Problem {
            path: path.to_string(),
            line,
            message: staged(message),
        });
    }
    Ok(())
}

/// Every line outside fenced code that starts with `prefix`, and its level (STATUS-2).
fn status_lines(text: &str, prefix: &str) -> Vec<StatusLine> {
    let mut fence: Option<&str> = None;
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let opener = ["```", "~~~"]
            .into_iter()
            .find(|mark| trimmed.starts_with(mark));
        match (fence, opener) {
            (None, Some(mark)) => {
                fence = Some(mark);
                continue;
            }
            (Some(open), Some(mark)) if open == mark => {
                fence = None;
                continue;
            }
            (Some(_), _) => continue,
            _ => {}
        }
        if let Some(rest) = line.strip_prefix(prefix) {
            found.push(StatusLine {
                line: index + 1,
                level: rest.find(LEVEL_END).map(|end| rest[..end].to_string()),
            });
        }
    }
    found
}

/// The paragraph holding line `number`: the lines around it up to a blank line, or one that is
/// only `>` (STATUS-6).
fn paragraph(text: &str, number: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let ends = |line: &&str| line.trim().is_empty() || line.trim() == ">";
    let at = number - 1;
    let start = lines[..at].iter().rposition(&ends).map_or(0, |p| p + 1);
    let end = lines[at..]
        .iter()
        .position(ends)
        .map_or(lines.len(), |p| at + p);
    lines[start..end].join("\n")
}

/// The first task ID in `text`: `T`, or `task` or `tasks` in any case and a space, then digit
/// runs joined by at least one dot, with no letter or digit just before it (STATUS-7).
fn task_id(text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    for start in 0..chars.len() {
        if start > 0 && chars[start - 1].is_alphanumeric() {
            continue;
        }
        let rest: String = chars[start..].iter().collect();
        let lower = rest.to_lowercase();
        let after = if lower.starts_with("tasks ") {
            6
        } else if lower.starts_with("task ") {
            5
        } else if rest.starts_with('T') {
            1
        } else {
            continue;
        };
        let number = dotted(&rest[after..]);
        if let Some(number) = number {
            return Some(format!("{}{number}", &rest[..after]));
        }
    }
    None
}

/// The digit runs joined by dots at the start of `text`, when there are at least two.
fn dotted(text: &str) -> Option<String> {
    let mut end = 0;
    let mut runs = 0;
    let bytes = text.as_bytes();
    loop {
        let digits = bytes[end..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count();
        if digits == 0 {
            break;
        }
        end += digits;
        runs += 1;
        if bytes.get(end) == Some(&b'.') && bytes.get(end + 1).is_some_and(u8::is_ascii_digit) {
            end += 1;
        } else {
            break;
        }
    }
    (runs >= 2).then(|| text[..end].to_string())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::gh::tests::temp_dir;

    const README_TEXT: &str = "# Garden

> **Status: working.** Walks and prunes; presses since #12.
> More detail here.

## Use
";

    const AGENTS_TEXT: &str = "# Agents

**Current status: working.** The details are in the [README](README.md).
";

    /// What `check` says, with only the files named in `files` listed.
    /// A status line for each file, for other modules' test repositories to hold.
    pub(crate) const FIXTURES: [(&str, &str); 2] = [
        (README, "> **Status: working.**\n"),
        (AGENTS, "**Current status: working.**\n"),
    ];

    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    fn findings(name: &str, files: &[(&str, &str)]) -> Vec<String> {
        let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = temp_dir(&format!("status-{name}-{run}"));
        for (path, text) in files {
            std::fs::write(dir.join(path), text).unwrap();
        }
        let listed: Vec<String> = files.iter().map(|(path, _)| path.to_string()).collect();
        let mut warnings = Vec::new();
        check(&dir, &listed, &mut warnings).unwrap();
        warnings
            .iter()
            .map(|w| {
                w.to_string()
                    .replace(" This warns until v0.5.0, then fails.", "")
            })
            .collect()
    }

    fn both(readme: &str, agents: &str) -> Vec<String> {
        findings("both", &[(README, readme), (AGENTS, agents)])
    }

    fn assert_one(found: &[String], wanted: &str) {
        assert!(
            found.len() == 1 && found[0].contains(wanted),
            "wanted one finding containing {wanted:?}, got {found:#?}"
        );
    }

    #[test]
    fn the_level_is_read_from_each_file() {
        assert_eq!(both(README_TEXT, AGENTS_TEXT), Vec::<String>::new());
        assert_eq!(
            status_lines(README_TEXT, README_PREFIX),
            [StatusLine {
                line: 3,
                level: Some("working".to_string())
            }]
        );
        let fenced =
            format!("{README_TEXT}\n¦¦¦markdown\n> **Status: released.**\n¦¦¦\n").replace('¦', "`");
        assert_eq!(both(&fenced, AGENTS_TEXT), Vec::<String>::new());
        let indented = README_TEXT.replace("> **Status:", " > **Status:");
        assert_one(
            &both(&indented, AGENTS_TEXT),
            "README.md has no status line",
        );
    }

    #[test]
    fn a_missing_file_or_status_line_fails() {
        assert_one(
            &findings("no-agents", &[(README, README_TEXT)]),
            "AGENTS.md:1: the repository has no AGENTS.md at its root",
        );
        assert_one(
            &findings(
                "lowercase",
                &[("readme.md", README_TEXT), (AGENTS, AGENTS_TEXT)],
            ),
            "README.md:1: the repository has no README.md at its root",
        );
        assert_one(
            &both("# Garden\n", AGENTS_TEXT),
            "README.md:1: README.md has no status line",
        );
        assert_one(
            &both(
                &format!("{README_TEXT}\n> **Status: working.**\n"),
                AGENTS_TEXT,
            ),
            "README.md:8: README.md has 2 status lines",
        );
        assert_one(
            &both(README_TEXT, "**Current status: working**\n"),
            "AGENTS.md:1: the status line has no",
        );
    }

    #[test]
    fn a_level_off_the_list_fails() {
        for bad in ["seedling", "Working", "working ", "In use"] {
            let readme = README_TEXT.replace("working.**", &format!("{bad}.**"));
            let agents = AGENTS_TEXT.replace("working.**", &format!("{bad}.**"));
            let found = both(&readme, &agents);
            assert_eq!(found.len(), 2, "{bad}: {found:#?}");
            assert!(
                found
                    .iter()
                    .all(|f| f.contains(&format!("the level is {bad:?}; it is one of")))
            );
        }
        for level in LEVELS {
            let readme = README_TEXT.replace("working.**", &format!("{level}.**"));
            let agents = AGENTS_TEXT.replace("working.**", &format!("{level}.**"));
            assert_eq!(both(&readme, &agents), Vec::<String>::new(), "{level}");
        }
    }

    #[test]
    fn the_two_levels_must_match() {
        assert_one(
            &both(README_TEXT, &AGENTS_TEXT.replace("working", "released")),
            "AGENTS.md:3: the level is \"released\", but README.md:3 says \"working\".",
        );
        let found = both(
            &README_TEXT.replace("working", "seedling"),
            &AGENTS_TEXT.replace("working", "early development"),
        );
        assert!(
            found
                .iter()
                .any(|f| f.contains("but README.md:3 says \"seedling\"")),
            "{found:#?}"
        );
    }

    #[test]
    fn a_status_paragraph_names_no_task_ids() {
        let readme = README_TEXT.replace("> More detail here.", "> Waits on T1.12.");
        assert_one(
            &both(&readme, AGENTS_TEXT),
            "README.md:3: the status names the task ID \"T1.12\"",
        );
        let apart = README_TEXT.replace("> More detail here.", ">\n> Waits on T1.12.");
        assert_eq!(both(&apart, AGENTS_TEXT), Vec::<String>::new());
        let agents = AGENTS_TEXT.replace("The details", "Task 1.1 is done; the details");
        assert_one(
            &both(README_TEXT, &agents),
            "the status names the task ID \"Task 1.1\"",
        );
    }

    #[test]
    fn task_ids_are_read_as_written() {
        for (text, wanted) in [
            ("see T1.12.", Some("T1.12")),
            ("(task 1.1)", Some("task 1.1")),
            ("TASKS 2.3.4 done", Some("TASKS 2.3.4")),
            ("T1 only", None),
            ("t1.1 lower", None),
            ("subtask 1.1", None),
            ("AT1.2", None),
            ("task 3", None),
            ("v0.4.0 T.1", None),
        ] {
            assert_eq!(task_id(text).as_deref(), wanted, "{text}");
        }
    }
}
