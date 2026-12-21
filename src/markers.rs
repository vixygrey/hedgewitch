//! Design markers whose issue no longer tracks the work: closed, a pull request, or missing
//! (WALKDOCS-12).

use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser, Tag};

use crate::gh::{self, Gh};
use crate::report::{MarkerState, StaleMarker};

/// The marker DESIGN-8 sets out.
const MARKER: &str = "> **Target design, not built:**";

/// What GitHub says an issue number is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Issue {
    Open,
    Closed,
    PullRequest,
    NotFound,
}

/// Each marker in a design file outside code, with its line and the issue it names as
/// ¦(owner, repo, number)¦, ¦#N¦ naming one in ¦owner/repo¦. A marker that names no issue is
/// left to tend.
pub fn markers(text: &str, owner: &str, repo: &str) -> Vec<(usize, String, String, u64)> {
    let code = code_ranges(text);
    let mut at = 0;
    let mut found = Vec::new();
    for (index, line) in text.split_inclusive('\n').enumerate() {
        let start = at;
        at += line.len();
        if code.iter().any(|range| range.contains(&start)) {
            continue;
        }
        let Some(rest) = line.trim_end().strip_prefix(MARKER) else {
            continue;
        };
        let Some(reference) = rest
            .strip_prefix(' ')
            .and_then(|rest| rest.strip_suffix('.'))
        else {
            continue;
        };
        let Some((repository, number)) = reference.rsplit_once('#') else {
            continue;
        };
        let Some(number) = number.parse::<u64>().ok().filter(|n| *n > 0) else {
            continue;
        };
        let (issue_owner, issue_repo) = match repository.split_once('/') {
            _ if repository.is_empty() => (owner.to_string(), repo.to_string()),
            Some((o, r)) if !o.is_empty() && !r.is_empty() && !r.contains('/') => {
                (o.to_string(), r.to_string())
            }
            _ => continue,
        };
        found.push((index + 1, issue_owner, issue_repo, number));
    }
    found
}

/// The stale markers in the design file at ¦path¦, asking ¦lookup(owner, repo, number)¦ about
/// each. A failed lookup stops the check, so the repository is reported as unreadable.
pub fn stale(
    path: &str,
    text: &str,
    owner: &str,
    repo: &str,
    mut lookup: impl FnMut(&str, &str, u64) -> Result<Issue, gh::Error>,
) -> Result<Vec<StaleMarker>, gh::Error> {
    let mut found = Vec::new();
    for (line, issue_owner, issue_repo, number) in markers(text, owner, repo) {
        let state = match lookup(&issue_owner, &issue_repo, number)? {
            Issue::Open => continue,
            Issue::Closed => MarkerState::Closed,
            Issue::PullRequest => MarkerState::PullRequest,
            Issue::NotFound => MarkerState::NotFound,
        };
        found.push(StaleMarker {
            path: path.to_string(),
            line,
            issue: format!("{issue_owner}/{issue_repo}#{number}"),
            state,
        });
    }
    Ok(found)
}

/// What GitHub says ¦owner/repo#number¦ is, through ¦gh¦.
pub fn lookup(gh: &Gh, owner: &str, repo: &str, number: u64) -> Result<Issue, gh::Error> {
    let endpoint = format!("repos/{owner}/{repo}/issues/{number}");
    #[derive(serde::Deserialize)]
    struct Answer {
        state: String,
        pull_request: Option<serde_json::Value>,
    }
    let text = match gh.api(&[&endpoint]) {
        Ok(text) => text,
        Err(gh::Error::NotFound { .. }) => return Ok(Issue::NotFound),
        Err(error) => return Err(error),
    };
    let answer: Answer = serde_json::from_str(&text).map_err(|error| gh::Error::Failed {
        request: format!("gh api {endpoint}"),
        detail: format!("GitHub's answer wasn't the expected shape: {error}"),
    })?;
    Ok(if answer.pull_request.is_some() {
        Issue::PullRequest
    } else if answer.state == "open" {
        Issue::Open
    } else {
        Issue::Closed
    })
}

/// The byte ranges of fenced and indented code in ¦text¦.
fn code_ranges(text: &str) -> Vec<Range<usize>> {
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    Parser::new_ext(text, options)
        .into_offset_iter()
        .filter_map(|(event, range)| {
            matches!(event, Event::Start(Tag::CodeBlock(_))).then_some(range)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::{fake_gh, temp_dir};

    const DESIGN: &str = "---
status: partly-built
decisions: []
areas: []
---

# Sync

> **Target design, not built:** #5.

> **Target design, not built:** #6.

> **Target design, not built:** #7.

> **Target design, not built:** other/tools#8.

> **Target design, not built:** #9.

> **Target design, not built:** later.

¦¦¦text
> **Target design, not built:** #10.
¦¦¦
";

    #[test]
    fn markers_for_closed_or_missing_issues_are_reported() {
        let design = DESIGN.replace('¦', "`");
        let mut asked = Vec::new();
        let found = stale(
            "docs/design.md",
            &design,
            "o",
            "r",
            |owner, repo, number| {
                asked.push(format!("{owner}/{repo}#{number}"));
                Ok(match number {
                    5 => Issue::Open,
                    6 => Issue::Closed,
                    7 => Issue::PullRequest,
                    _ => Issue::NotFound,
                })
            },
        )
        .unwrap();
        assert_eq!(asked, ["o/r#5", "o/r#6", "o/r#7", "other/tools#8", "o/r#9"]);
        let summary: Vec<(usize, &str, MarkerState)> = found
            .iter()
            .map(|marker| (marker.line, marker.issue.as_str(), marker.state))
            .collect();
        assert_eq!(
            summary,
            [
                (11, "o/r#6", MarkerState::Closed),
                (13, "o/r#7", MarkerState::PullRequest),
                (15, "other/tools#8", MarkerState::NotFound),
                (17, "o/r#9", MarkerState::NotFound),
            ]
        );
        assert!(found.iter().all(|marker| marker.path == "docs/design.md"));
        let failed = stale("docs/design.md", &design, "o", "r", |_, _, _| {
            Err(gh::Error::Failed {
                request: "gh api".into(),
                detail: "HTTP 502".into(),
            })
        });
        assert!(failed.is_err());
        let dir = temp_dir("markers-gh");
        let gh = |stdout: &str, stderr: &str, status: i32| {
            Gh::new(fake_gh(&dir, stdout, stderr, status).to_string_lossy())
        };
        assert_eq!(
            lookup(&gh(r#"{"state":"open"}"#, "", 0), "o", "r", 5).unwrap(),
            Issue::Open
        );
        assert_eq!(
            lookup(&gh(r#"{"state":"closed"}"#, "", 0), "o", "r", 5).unwrap(),
            Issue::Closed
        );
        assert_eq!(
            lookup(
                &gh(r#"{"state":"open","pull_request":{}}"#, "", 0),
                "o",
                "r",
                5
            )
            .unwrap(),
            Issue::PullRequest
        );
        assert_eq!(
            lookup(&gh("", "gh: Not Found (HTTP 404)", 1), "o", "r", 5).unwrap(),
            Issue::NotFound
        );
        assert!(lookup(&gh("", "gh: Server Error (HTTP 502)", 1), "o", "r", 5).is_err());
    }
}
