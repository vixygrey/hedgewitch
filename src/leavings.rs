//! Leavings (#4): debris from past work, such as agent scratch folders and stray plans and
//! logs, found by `.gitignore`-style patterns (decisions/walk-report.md).

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use std::process::Command;

use ignore::gitignore::{Gitignore, GitignoreBuilder};

use crate::grounds::Leavings;
use crate::report::{Commit, Finding};

/// The patterns every walk uses unless the grounds file replaces them.
pub const DEFAULT_PATTERNS: &[&str] = &[".agent/", "PLAN*.md", "*.log", "scratch/"];

/// Why leavings couldn't be found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A pattern that isn't valid `.gitignore` syntax.
    BadPattern { pattern: String, detail: String },
    /// `git` couldn't say when a path last changed.
    Git { command: String, detail: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::BadPattern { pattern, detail } => write!(
                f,
                "The leavings pattern `{pattern}` isn't valid .gitignore syntax ({detail}). Fix \
                 it in the grounds file."
            ),
            Error::Git { command, detail } => write!(f, "`{command}` failed: {detail}"),
        }
    }
}

impl std::error::Error for Error {}

/// The patterns a walk uses: the built-in ones plus the grounds file's, or only the grounds
/// file's when it replaces them.
pub fn patterns(leavings: &Leavings) -> Vec<String> {
    let mut patterns: Vec<String> = if leavings.replace {
        Vec::new()
    } else {
        DEFAULT_PATTERNS.iter().map(|p| (*p).to_string()).collect()
    };
    patterns.extend(leavings.patterns.iter().cloned());
    patterns
}

/// Builds a matcher for `patterns`, refusing any that isn't valid `.gitignore` syntax.
pub fn matcher(patterns: &[String]) -> Result<Gitignore, Error> {
    let mut builder = GitignoreBuilder::new("");
    for pattern in patterns {
        builder
            .add_line(None, pattern)
            .map_err(|error| Error::BadPattern {
                pattern: pattern.clone(),
                detail: error.to_string(),
            })?;
    }
    builder.build().map_err(|error| Error::BadPattern {
        pattern: patterns.join(", "),
        detail: error.to_string(),
    })
}

/// A match: the reported path, the pattern that matched it, and the files it covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub path: String,
    pub pattern: String,
    pub files: usize,
}

/// Which of `files`, every path on the default branch, are leavings. A file under a matched
/// directory is reported once, as that directory, the highest one matched.
pub fn find(matcher: &Gitignore, files: &[String]) -> Vec<Match> {
    let mut found: BTreeMap<String, Match> = BTreeMap::new();
    for file in files {
        let Some((path, pattern)) = first_match(matcher, file) else {
            continue;
        };
        found
            .entry(path.clone())
            .and_modify(|m| m.files += 1)
            .or_insert(Match {
                path,
                pattern,
                files: 1,
            });
    }
    found.into_values().collect()
}

/// The highest directory above `file` that a pattern matches, or `file` itself.
fn first_match(matcher: &Gitignore, file: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = file.split('/').collect();
    for depth in 1..parts.len() {
        let dir = parts[..depth].join("/");
        let matched = matcher.matched(&dir, true);
        if matched.is_ignore() {
            let pattern = matched.inner().map(|g| g.original().to_string())?;
            return Some((dir, pattern));
        }
    }
    let matched = matcher.matched(file, false);
    if matched.is_ignore() {
        let pattern = matched.inner().map(|g| g.original().to_string())?;
        return Some((file.to_string(), pattern));
    }
    None
}

/// The last commit on the default branch of the bare clone at `clone` that touched `path`.
pub fn last_commit(clone: &Path, path: &str) -> Result<Commit, Error> {
    let args = ["log", "-1", "--format=%H%x00%cI%x00%s", "HEAD", "--", path];
    let shown = format!("git {}", args.join(" "));
    let output = Command::new("git")
        .arg("-C")
        .arg(clone)
        .args(args)
        .output()
        .map_err(|error| Error::Git {
            command: shown.clone(),
            detail: error.to_string(),
        })?;
    if !output.status.success() {
        return Err(Error::Git {
            command: shown,
            detail: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut fields = text.trim_end_matches('\n').splitn(3, '\0');
    match (fields.next(), fields.next(), fields.next()) {
        (Some(sha), Some(date), Some(subject)) if sha.len() == 40 => Ok(Commit {
            sha: sha.to_string(),
            date: date.to_string(),
            subject: subject.to_string(),
        }),
        _ => Err(Error::Git {
            command: shown,
            detail: format!("no commit touches `{path}`"),
        }),
    }
}

/// The leavings findings for the bare clone at `clone`, whose default branch has `files`.
pub fn check(clone: &Path, files: &[String], leavings: &Leavings) -> Result<Vec<Finding>, Error> {
    let matcher = matcher(&patterns(leavings))?;
    find(&matcher, files)
        .into_iter()
        .map(|m| {
            Ok(Finding::Leaving {
                last_commit: last_commit(clone, &m.path)?,
                path: m.path,
                pattern: m.pattern,
                files: m.files,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::temp_dir;

    fn strings(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|p| (*p).to_string()).collect()
    }

    fn defaults() -> Gitignore {
        matcher(&patterns(&Leavings::default())).unwrap()
    }

    #[test]
    fn the_built_in_patterns_find_common_debris() {
        let files = strings(&[
            ".agent/plan.md",
            ".agent/notes/a.md",
            "PLAN.md",
            "docs/PLAN-v2.md",
            "logs/build.log",
            "scratch/try.rs",
            "src/main.rs",
            "README.md",
            "docs/plan.md",
        ]);
        let found = find(&defaults(), &files);
        let summary: Vec<(&str, &str, usize)> = found
            .iter()
            .map(|m| (m.path.as_str(), m.pattern.as_str(), m.files))
            .collect();
        assert_eq!(
            summary,
            [
                (".agent", ".agent/", 2),
                ("PLAN.md", "PLAN*.md", 1),
                ("docs/PLAN-v2.md", "PLAN*.md", 1),
                ("logs/build.log", "*.log", 1),
                ("scratch", "scratch/", 1),
            ]
        );
    }

    #[test]
    fn the_grounds_file_extends_or_replaces_the_patterns() {
        let extend = Leavings {
            patterns: vec!["tmp/".into()],
            replace: false,
        };
        let all = patterns(&extend);
        assert_eq!(all.len(), DEFAULT_PATTERNS.len() + 1);
        assert_eq!(all.last().map(String::as_str), Some("tmp/"));
        let replace = Leavings {
            patterns: vec!["tmp/".into()],
            replace: true,
        };
        assert_eq!(patterns(&replace), ["tmp/"]);
        let found = find(
            &matcher(&patterns(&replace)).unwrap(),
            &strings(&["tmp/x", "PLAN.md"]),
        );
        assert_eq!(
            found.len(),
            1,
            "PLAN.md isn't matched once the defaults are replaced"
        );
    }

    #[test]
    fn anchored_and_negated_patterns_follow_gitignore() {
        let m = matcher(&strings(&["/notes.md", "*.log", "!keep.log"])).unwrap();
        let found = find(
            &m,
            &strings(&["notes.md", "docs/notes.md", "a.log", "keep.log"]),
        );
        let paths: Vec<&str> = found.iter().map(|m| m.path.as_str()).collect();
        assert_eq!(paths, ["a.log", "notes.md"]);
    }

    #[test]
    fn an_invalid_pattern_is_named() {
        // A reversed range is invalid; an unclosed bracket, like git, is taken literally.
        assert!(matcher(&strings(&["src/[a-"])).is_ok());
        let error = matcher(&strings(&["log[z-a].txt"])).unwrap_err();
        assert!(matches!(&error, Error::BadPattern { pattern, .. } if pattern == "log[z-a].txt"));
        assert!(error.to_string().contains("grounds file"));
    }

    fn git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.com",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    #[test]
    fn each_leaving_cites_the_last_commit_that_touched_it() {
        let dir = temp_dir("leavings-log");
        let work = dir.join("work");
        std::fs::create_dir_all(work.join(".agent")).unwrap();
        git(&work, &["init", "--quiet", "--initial-branch=main"]);
        std::fs::write(work.join(".agent/plan.md"), "plan").unwrap();
        std::fs::write(work.join("README.md"), "hi").unwrap();
        git(&work, &["add", "."]);
        git(&work, &["commit", "--quiet", "-m", "chore: leave a plan"]);
        std::fs::write(work.join("README.md"), "hello").unwrap();
        git(&work, &["commit", "--quiet", "-am", "docs: say hello"]);
        let bare = dir.join("bare.git");
        let status = Command::new("git")
            .args(["clone", "--quiet", "--bare"])
            .arg(&work)
            .arg(&bare)
            .status()
            .unwrap();
        assert!(status.success());

        let files = crate::cache::files(&bare).unwrap();
        let findings = check(&bare, &files, &Leavings::default()).unwrap();
        assert_eq!(findings.len(), 1);
        let Finding::Leaving {
            path,
            files,
            last_commit,
            ..
        } = &findings[0]
        else {
            panic!("expected a leaving: {findings:?}");
        };
        assert_eq!((path.as_str(), *files), (".agent", 1));
        assert_eq!(last_commit.subject, "chore: leave a plan");
        assert_eq!(last_commit.sha.len(), 40);
    }
}
