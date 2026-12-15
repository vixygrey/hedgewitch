//! How prune and press change a repository: a Writ, one signed commit on its own branch,
//! and a pull request that closes the Writ (ADR-0004, ADR-0012).
//!
//! A hidden marker in the Writ lets a rerun find it, and reuse it and its pull request.

use std::fmt;
use std::path::Path;

use serde::Deserialize;

use crate::cache::{self, Cache};
use crate::gh::{self, Gh};
use crate::vcs::{self, Change, Edit};

/// Why a change couldn't be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Gh(gh::Error),
    Cache(cache::Error),
    Vcs(vcs::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Gh(error) => error.fmt(f),
            Error::Cache(error) => error.fmt(f),
            Error::Vcs(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

impl From<gh::Error> for Error {
    fn from(error: gh::Error) -> Self {
        Error::Gh(error)
    }
}

impl From<cache::Error> for Error {
    fn from(error: cache::Error) -> Self {
        Error::Cache(error)
    }
}

impl From<vcs::Error> for Error {
    fn from(error: vcs::Error) -> Self {
        Error::Vcs(error)
    }
}

/// The open Writ an earlier run filed, found by `marker` among the open issues that the
/// account running Hedgewitch opened.
pub fn find_writ(gh: &Gh, owner: &str, repo: &str, marker: &str) -> Result<Option<u64>, Error> {
    #[derive(Deserialize)]
    struct Issue {
        number: u64,
        body: String,
    }
    let full = format!("{owner}/{repo}");
    let text = gh.run(&[
        "issue",
        "list",
        "--repo",
        &full,
        "--state",
        "open",
        "--author",
        "@me",
        "--limit",
        "100",
        "--json",
        "number,body",
    ])?;
    let issues: Vec<Issue> = parse(&text, "gh issue list")?;
    Ok(issues
        .into_iter()
        .filter(|issue| issue.body.contains(marker))
        .map(|issue| issue.number)
        .min())
}

/// The open pull request from `branch`.
pub fn find_pull_request(
    gh: &Gh,
    owner: &str,
    repo: &str,
    branch: &str,
) -> Result<Option<u64>, Error> {
    #[derive(Deserialize)]
    struct PullRequest {
        number: u64,
    }
    let full = format!("{owner}/{repo}");
    let text = gh.run(&[
        "pr", "list", "--repo", &full, "--head", branch, "--state", "open", "--json", "number",
    ])?;
    let found: Vec<PullRequest> = parse(&text, "gh pr list")?;
    Ok(found.first().map(|pr| pr.number))
}

pub(crate) fn parse<T: for<'de> Deserialize<'de>>(
    text: &str,
    request: &str,
) -> Result<T, gh::Error> {
    serde_json::from_str(text).map_err(|error| gh::Error::Failed {
        request: request.into(),
        detail: format!("its answer wasn't the expected shape: {error}"),
    })
}

/// The number at the end of an issue or pull request URL that `gh ... create` printed.
pub(crate) fn number_from_url(text: &str, request: &str) -> Result<u64, gh::Error> {
    text.trim()
        .rsplit('/')
        .next()
        .and_then(|n| n.parse().ok())
        .ok_or_else(|| gh::Error::Failed {
            request: request.into(),
            detail: format!("it printed `{}`, not the URL it made", text.trim()),
        })
}

/// One change to a repository, with its texts. The branch, commit message, and pull
/// request body depend on the Writ's number, known only once it is filed.
pub struct Request<'a> {
    pub owner: &'a str,
    pub repo: &'a str,
    pub default_branch: &'a str,
    /// An open Writ from an earlier run, to reuse.
    pub writ: Option<u64>,
    /// An open pull request from an earlier run, to update.
    pub pull_request: Option<u64>,
    pub writ_title: &'a str,
    pub writ_body: &'a str,
    /// The pull request's title.
    pub title: &'a str,
    pub branch: &'a dyn Fn(u64) -> String,
    pub message: &'a dyn Fn(u64) -> String,
    pub pull_request_body: &'a dyn Fn(u64) -> String,
    pub edits: &'a [Edit],
    /// Whether the default branch has a `.pre-commit-config.yaml`, for a git push's scan.
    pub hook_config: bool,
}

/// What a change did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    pub writ: u64,
    pub branch: String,
    pub pull_request: u64,
}

/// Makes `request` in the clone at `clone`: files or updates the Writ, makes and pushes the
/// signed commit, and opens or updates the pull request. Nothing is filed unless the push
/// can be scanned. `env` is added to every jj, git, and pre-commit command, after the
/// cache's own.
pub fn submit(
    request: &Request<'_>,
    clone: &Path,
    gh: &Gh,
    cache: &Cache,
    env: &[(String, String)],
) -> Result<Done, Error> {
    let mut env_all = cache.git_env();
    env_all.extend_from_slice(env);
    let tool = vcs::choose(cache.root(), &env_all, request.hook_config)?;
    let full = format!("{}/{}", request.owner, request.repo);

    let writ = match request.writ {
        Some(writ) => {
            let number = writ.to_string();
            gh.run(&[
                "issue",
                "edit",
                &number,
                "--repo",
                &full,
                "--body",
                request.writ_body,
            ])?;
            writ
        }
        None => number_from_url(
            &gh.run(&[
                "issue",
                "create",
                "--repo",
                &full,
                "--title",
                request.writ_title,
                "--body",
                request.writ_body,
            ])?,
            "gh issue create",
        )?,
    };
    let branch = (request.branch)(writ);
    let message = (request.message)(writ);
    let change = Change {
        edits: request.edits,
        message: &message,
        branch: &branch,
    };
    cache.with_checkout(clone, |checkout| -> Result<(), vcs::Error> {
        let id = vcs::commit(tool, checkout, &env_all, request.default_branch, &change)?;
        vcs::push(
            tool,
            checkout,
            &env_all,
            request.default_branch,
            &branch,
            &id,
        )
    })??;

    let body = (request.pull_request_body)(writ);
    let pull_request = match request.pull_request {
        Some(pr) => {
            let number = pr.to_string();
            gh.run(&["pr", "edit", &number, "--repo", &full, "--body", &body])?;
            pr
        }
        None => number_from_url(
            &gh.run(&[
                "pr",
                "create",
                "--repo",
                &full,
                "--base",
                request.default_branch,
                "--head",
                &branch,
                "--title",
                request.title,
                "--body",
                &body,
            ])?,
            "gh pr create",
        )?,
    };
    Ok(Done {
        writ,
        branch,
        pull_request,
    })
}

/// `text` wrapped at word boundaries to 72 columns, as commit message bodies are. A
/// word longer than that, such as a URL, gets a line of its own.
pub fn wrap(text: &str) -> String {
    const WIDTH: usize = 72;
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > WIDTH {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_wraps_at_72_columns_by_words() {
        let text = "word ".repeat(40);
        let wrapped = wrap(&text);
        assert!(wrapped.lines().all(|l| l.len() <= 72), "{wrapped}");
        assert_eq!(wrapped.split_whitespace().count(), 40);
        let long = "x".repeat(80);
        assert_eq!(wrap(&format!("a {long} b")), format!("a\n{long}\nb"));
        assert_eq!(wrap(""), "");
    }

    #[test]
    fn numbers_are_read_from_the_urls_gh_prints() {
        assert_eq!(
            number_from_url("https://github.com/o/r/issues/12\n", "x").unwrap(),
            12
        );
        assert!(number_from_url("oops", "x").is_err());
    }
}
