//! `press` (#9): retires a repository on purpose, in two stages that each ask first
//! (decisions/writing-changes.md, decisions/press.md).
//!
//! The first stage tags and publishes the final release, if they don't exist, and files a
//! Writ and opens the pull request that adds the Pressed note to the README. Once that
//! lands, the second stage sets the description and archives the repository. Every run
//! reads what is already done and plans only the rest.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::cache::{self, Cache};
use crate::change;
use crate::gh::{self, Gh};
use crate::github;
use crate::grounds::Grounds;
use crate::status::{self, Found};
use crate::vcs::{self, Edit};

/// Marks the Pressed note in the README, and the Writ that adds it.
pub const MARKER: &str = "<!-- hedgewitch:pressed -->";
/// The Writ's title.
pub const WRIT_TITLE: &str = "writ: add the Pressed note";
/// The level press sets (PRESS-9).
const PRESSED: &str = "pressed";
/// The commit's and pull request's title.
pub const TITLE: &str = "docs: add the Pressed note";

/// What press was asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub repo: String,
    /// The final release's version, such as `2.0.1`.
    pub at: String,
    /// Why the project is pressed, in one line.
    pub reason: String,
    /// The repository that grew in its place, owned by the same account.
    pub successor: Option<String>,
}

/// Why press stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The repository isn't in the grounds file.
    NotInGrounds {
        repo: String,
    },
    /// The reason spans more than one line, or is empty.
    BadReason,
    /// The successor isn't a repository name.
    BadSuccessor {
        successor: String,
    },
    Gh(gh::Error),
    Cache(cache::Error),
    Vcs(vcs::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotInGrounds { repo } => write!(
                f,
                "`{repo}` isn't in the grounds file, so press doesn't know it. Add it as \
                 `repo \"{repo}\"`, then press again."
            ),
            Error::BadReason => write!(
                f,
                "--reason must be one line of text, saying why the project is pressed."
            ),
            Error::BadSuccessor { successor } => write!(
                f,
                "`{successor}` isn't a repository name. Name the successor as the grounds \
                 file names repositories, such as `malefica-mcp`."
            ),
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

impl From<change::Error> for Error {
    fn from(error: change::Error) -> Self {
        match error {
            change::Error::Gh(error) => Error::Gh(error),
            change::Error::Cache(error) => Error::Cache(error),
            change::Error::Vcs(error) => Error::Vcs(error),
        }
    }
}

/// Where a repository stands, and what press would do next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub owner: String,
    pub request: Request,
    pub default_branch: String,
    /// The release's tag, existing or to be made.
    pub tag: String,
    /// The commit the tag names, or would name.
    pub tag_commit: String,
    pub tag_exists: bool,
    /// The release's page, when it is published.
    pub release: Option<String>,
    /// The README's path, when the repository has one.
    pub readme: Option<String>,
    /// The README on the default branch, the note added to it if it isn't there yet.
    pub noted_readme: Option<String>,
    /// Whether the Pressed note is on the default branch.
    pub note_landed: bool,
    /// What README.md and AGENTS.md hold of their status lines on the default branch.
    pub status: Vec<(String, Found)>,
    /// AGENTS.md with its level set to pressed, when that changes it (PRESS-9).
    pub pressed_agents: Option<String>,
    /// Files on the default branch that differ from the release's, the note aside.
    pub differing: Vec<String>,
    pub writ: Option<u64>,
    pub pull_request: Option<u64>,
    pub hook_config: bool,
    /// The description to set, when it doesn't say the project is pressed yet.
    pub new_description: Option<String>,
    pub archived: bool,
}

/// What press would do next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// Something must be fixed first.
    Blocked(String),
    /// Tag, publish, and propose the note, as needed.
    First,
    /// The note's pull request is open; it must land first.
    Waiting(u64),
    /// Set the description, as needed, and archive.
    Archive,
    /// Already pressed and archived.
    Done,
}

impl Plan {
    /// The branch the note goes on, once the Writ's number is known.
    pub fn branch(writ: u64) -> String {
        format!("chore/{writ}-press")
    }

    /// What press would do next.
    pub fn next(&self) -> Next {
        let full = format!("{}/{}", self.owner, self.request.repo);
        if self.archived {
            return if self.note_landed {
                Next::Done
            } else {
                Next::Blocked(format!(
                    "{full} is archived without a Pressed note, so press can't add one. \
                     Unarchive it in its Settings to press it."
                ))
            };
        }
        if self.readme.is_none() {
            return Next::Blocked(format!(
                "{full} has no README.md at its root for the Pressed note. Add one, then \
                 press again."
            ));
        }
        let several: Vec<String> = self
            .status
            .iter()
            .filter_map(|(path, found)| match found {
                Found::Several(lines) => Some(
                    lines
                        .iter()
                        .map(|line| format!("{path}:{line}"))
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
                _ => None,
            })
            .collect();
        if !several.is_empty() {
            return Next::Blocked(format!(
                "press sets the one status line in README.md and in AGENTS.md to pressed, \
                 but these are several: {}. Keep one in each file, then press again.",
                several.join(", ")
            ));
        }
        if !self.differing.is_empty() {
            return Next::Blocked(format!(
                "`{}` differs from {} in {}. Press only a default branch whose files match \
                 the release: roll the branch back through a pull request, or press a newer \
                 release.",
                self.default_branch,
                self.tag,
                some_of(&self.differing)
            ));
        }
        if self.note_landed {
            return Next::Archive;
        }
        match (self.tag_exists && self.release.is_some(), self.pull_request) {
            (true, Some(pr)) => Next::Waiting(pr),
            _ => Next::First,
        }
    }
}

/// How many differing paths a refusal names; the rest are counted.
const NAMED: usize = 10;

/// `paths`, all of them when there are few, or the first few and how many more.
fn some_of(paths: &[String]) -> String {
    match paths.len() {
        1 => format!("1 file: {}", paths[0]),
        n if n <= NAMED => format!("{n} files: {}", paths.join(", ")),
        n => format!(
            "{n} files, such as {}, and {} more",
            paths[..NAMED].join(", "),
            n - NAMED
        ),
    }
}

/// Reads where `request.repo` stands and plans what press would do, changing nothing.
/// Returns the plan and the cached clone it was read from.
pub fn plan(
    grounds: &Grounds,
    request: &Request,
    today: &str,
    gh: &Gh,
    cache: &Cache,
) -> Result<(Plan, PathBuf), Error> {
    let Some(entry) = grounds.repos.iter().find(|r| r.name == request.repo) else {
        return Err(Error::NotInGrounds {
            repo: request.repo.clone(),
        });
    };
    if request.reason.trim().is_empty() || request.reason.contains('\n') {
        return Err(Error::BadReason);
    }
    if let Some(successor) = &request.successor
        && !cache::valid_name(successor)
    {
        return Err(Error::BadSuccessor {
            successor: successor.clone(),
        });
    }
    let owner = &grounds.owner;
    let repo = &request.repo;
    let github = github::repository(gh, owner, repo)?;
    let clone = cache.clone_or_fetch(owner, repo)?;
    let head = cache
        .commit_of(&clone, &github.default_branch)?
        .ok_or_else(|| cache::Error::Git {
            command: format!("find {}", github.default_branch),
            detail: "the default branch isn't in the clone".into(),
        })?;

    // The tag is `v<version>`, or `<version>` when only that exists.
    let mut tag = format!("v{}", request.at);
    let mut tag_commit = cache.commit_of(&clone, &format!("refs/tags/{tag}"))?;
    if tag_commit.is_none()
        && let Some(bare) = cache.commit_of(&clone, &format!("refs/tags/{}", request.at))?
    {
        tag = request.at.clone();
        tag_commit = Some(bare);
    }
    let tag_exists = tag_commit.is_some();
    let tag_commit = tag_commit.unwrap_or_else(|| head.clone());

    let files = cache::files(&clone)?;
    let readme = files.iter().find(|f| *f == "README.md").cloned();
    let readme_at_head = match &readme {
        Some(path) => cache.read(&clone, &head, path)?,
        None => None,
    };
    let note_landed = readme_at_head
        .as_deref()
        .is_some_and(|r| r.contains(MARKER));
    let release = release_url(gh, owner, repo, &tag)?;

    let agents_at_head = if files.iter().any(|f| f == status::AGENTS) {
        cache.read(&clone, &head, status::AGENTS)?
    } else {
        None
    };

    // Every file must match the release's, aside from the README's note once it has
    // landed, and status lines that differ only in a level of pressed (PRESS-2).
    let mut differing = cache.differing(&clone, &tag_commit, &head)?;
    for path in [status::README, status::AGENTS] {
        if !differing.iter().any(|p| p == path) {
            continue;
        }
        let at_head = if path == status::README {
            readme_at_head.clone()
        } else {
            agents_at_head.clone()
        };
        let (Some(at_head), Some(at_tag)) = (at_head, cache.read(&clone, &tag_commit, path)?)
        else {
            continue;
        };
        let at_head = if path == status::README && note_landed {
            remove_note(&at_head).unwrap_or(at_head)
        } else {
            at_head
        };
        if at_head == at_tag || at_head == status::set_level(&at_tag, path, PRESSED) {
            differing.retain(|p| p != path);
        }
    }
    let status = vec![
        (
            status::README.to_string(),
            status::find(readme_at_head.as_deref(), status::README),
        ),
        (
            status::AGENTS.to_string(),
            status::find(agents_at_head.as_deref(), status::AGENTS),
        ),
    ];
    let pressed_agents = agents_at_head.as_deref().and_then(|text| {
        let pressed = status::set_level(text, status::AGENTS, PRESSED);
        (pressed != text).then_some(pressed)
    });

    let release_link = release
        .clone()
        .unwrap_or_else(|| format!("https://github.com/{owner}/{repo}/releases/tag/{tag}"));
    let note = note_text(owner, request, &tag, &release_link, today);
    let noted_readme = readme_at_head.as_deref().map(|text| {
        if note_landed {
            text.to_string()
        } else {
            status::set_level(&insert_note(text, &note), status::README, PRESSED)
        }
    });

    let writ = change::find_writ(gh, owner, repo, MARKER)?;
    let pull_request = match writ {
        Some(writ) => change::find_pull_request(gh, owner, repo, &Plan::branch(writ))?,
        None => None,
    };
    let new_description = pressed_description(
        github.description.as_deref(),
        entry.glyph.as_deref(),
        &request.at,
    );
    Ok((
        Plan {
            owner: owner.clone(),
            request: request.clone(),
            default_branch: github.default_branch,
            tag,
            tag_commit,
            tag_exists,
            release,
            readme,
            noted_readme,
            note_landed,
            status,
            pressed_agents,
            differing,
            writ,
            pull_request,
            hook_config: files.iter().any(|f| f == ".pre-commit-config.yaml"),
            new_description,
            archived: github.archived,
        },
        clone,
    ))
}

/// The release page for `tag`, or `None` when it has no release.
fn release_url(gh: &Gh, owner: &str, repo: &str, tag: &str) -> Result<Option<String>, Error> {
    #[derive(serde::Deserialize)]
    struct Release {
        url: String,
    }
    let full = format!("{owner}/{repo}");
    match gh.run(&["release", "view", tag, "--repo", &full, "--json", "url"]) {
        Ok(text) => Ok(Some(
            change::parse::<Release>(&text, "gh release view")?.url,
        )),
        // gh says "release not found" when the tag has no release.
        Err(gh::Error::NotFound { .. }) => Ok(None),
        Err(gh::Error::Failed { detail, .. }) if detail.contains("release not found") => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// The Pressed note, with its marker. A blank line separates the marker from the quote,
/// as Prettier and markdownlint format Markdown, so the note passes their checks.
pub fn note_text(owner: &str, request: &Request, tag: &str, release: &str, today: &str) -> String {
    let mut note = format!(
        "{MARKER}\n\n> **Pressed** (retired on purpose, and archived) on {today}, at [{tag}]({release}).\n> {}\n",
        request.reason.trim()
    );
    if let Some(successor) = &request.successor {
        note.push_str(&format!(
            "> Its successor is [{successor}](https://github.com/{owner}/{successor}).\n"
        ));
    }
    note
}

/// `readme` with `note` at its top, after any leading HTML comments, which tools such as
/// markdownlint read there.
pub fn insert_note(readme: &str, note: &str) -> String {
    let lines: Vec<&str> = readme.split_inclusive('\n').collect();
    let lead = lines
        .iter()
        .take_while(|line| {
            let line = line.trim();
            line.starts_with("<!--") && line.ends_with("-->")
        })
        .count();
    let mut text: String = lines[..lead].concat();
    text.push_str(note);
    text.push('\n');
    text.push_str(&lines[lead..].concat());
    text
}

/// `readme` without the Pressed note, or `None` when it has none. The marker may be
/// followed by a blank line before the quote, as press writes it, or not, as press wrote
/// it before.
pub fn remove_note(readme: &str) -> Option<String> {
    let lines: Vec<&str> = readme.split_inclusive('\n').collect();
    let start = lines.iter().position(|line| line.trim_end() == MARKER)?;
    let mut end = start + 1;
    if end < lines.len()
        && lines[end].trim().is_empty()
        && lines.get(end + 1).is_some_and(|line| line.starts_with('>'))
    {
        end += 1;
    }
    while end < lines.len() && lines[end].starts_with('>') {
        end += 1;
    }
    if end < lines.len() && lines[end].trim().is_empty() {
        end += 1;
    }
    Some([&lines[..start], &lines[end..]].concat().concat())
}

/// The description to set, or `None` when it already says the project is pressed at `at`:
/// the glyph, then `Pressed at <at>.`, then the rest.
pub fn pressed_description(current: Option<&str>, glyph: Option<&str>, at: &str) -> Option<String> {
    let current = current.unwrap_or("").trim();
    if current.contains(&format!("Pressed at {at}")) {
        return None;
    }
    let rest = glyph
        .and_then(|g| current.strip_prefix(g))
        .unwrap_or(current)
        .trim();
    let mut text = String::new();
    if let Some(glyph) = glyph {
        text.push_str(glyph);
        text.push(' ');
    }
    text.push_str(&format!("Pressed at {at}."));
    if !rest.is_empty() {
        text.push(' ');
        text.push_str(rest);
    }
    Some(text)
}

/// What press would do, in plain words.
pub fn describe(plan: &Plan) -> String {
    let full = format!("{}/{}", plan.owner, plan.request.repo);
    match plan.next() {
        Next::Blocked(why) => format!("Press {full}: can't go on.\n  {why}\n"),
        Next::Done => format!("{full} is already pressed and archived.\n"),
        Next::Waiting(pr) => format!(
            "Press {full}: waiting for pull request #{pr}, which adds the Pressed note. Land \
             it, then press again to archive.\n"
        ),
        Next::First => {
            let mut text = format!(
                "Press {full} at {} (pressed means retired on purpose, and archived).\n\
                 First stage:\n",
                plan.tag
            );
            if !plan.tag_exists {
                text.push_str(&format!(
                    "  make the signed tag {} on {} ({}) and push it\n",
                    plan.tag,
                    plan.default_branch,
                    &plan.tag_commit[..plan.tag_commit.len().min(12)]
                ));
            }
            if plan.release.is_none() {
                text.push_str(&format!("  publish the GitHub release {}\n", plan.tag));
            }
            match plan.writ {
                Some(writ) => text.push_str(&format!(
                    "  update issue #{writ}, the Writ an earlier press filed\n"
                )),
                None => text.push_str(&format!(
                    "  file an issue (a Writ, the estate's planned-work issue) titled \
                     \"{WRIT_TITLE}\"\n"
                )),
            }
            text.push_str("  push one signed commit adding the Pressed note to the top of README.md, and in it:\n");
            for (path, found) in &plan.status {
                text.push_str(&format!("    {}\n", status_step(path, found)));
            }
            text.push_str(&format!(
                "  {} a pull request into {} titled \"{TITLE}\"\n\
                 Then land that pull request, and press again to archive.\n",
                if plan.pull_request.is_some() {
                    "update"
                } else {
                    "open"
                },
                plan.default_branch
            ));
            text
        }
        Next::Archive => {
            let mut text = format!("Press {full}: the Pressed note has landed.\nSecond stage:\n");
            if let Some(description) = &plan.new_description {
                text.push_str(&format!("  set the description to \"{description}\"\n"));
            }
            text.push_str(
                "  archive the repository, which makes it read-only; only its Settings on \
                 GitHub can undo that\n",
            );
            text
        }
    }
}

/// What a stage did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    /// The first stage: the note's Writ and pull request.
    Proposed(change::Done),
    /// The second stage.
    Archived,
}

/// Carries out the stage `plan` is at, whose clone is at `clone`, after `ask` says yes to
/// the question it is given. Returns `None` when there is nothing to do or `ask` says no.
/// `env` is added to every git and pre-commit command, after the cache's own.
pub fn press(
    plan: &Plan,
    clone: &Path,
    gh: &Gh,
    cache: &Cache,
    env: &[(String, String)],
    ask: &mut dyn FnMut(&str) -> bool,
) -> Result<Option<Done>, Error> {
    let full = format!("{}/{}", plan.owner, plan.request.repo);
    match plan.next() {
        Next::Blocked(_) | Next::Done | Next::Waiting(_) => Ok(None),
        Next::First => {
            if !ask("Carry out the first stage?") {
                return Ok(None);
            }
            let mut env_all = cache.git_env();
            env_all.extend_from_slice(env);
            // Before anything changes, make sure the note's push can be scanned.
            vcs::check_push_is_scanned(cache.root(), &env_all, plan.hook_config)?;
            if !plan.tag_exists {
                vcs::sign_and_push_tag(
                    clone,
                    &env_all,
                    &plan.tag,
                    &plan.tag_commit,
                    &format!(
                        "{} {}: pressed. {}",
                        plan.request.repo, plan.tag, plan.request.reason
                    ),
                )?;
            }
            let release = match &plan.release {
                Some(url) => url.clone(),
                None => gh
                    .run(&[
                        "release",
                        "create",
                        &plan.tag,
                        "--repo",
                        &full,
                        "--verify-tag",
                        "--title",
                        &plan.tag,
                        "--notes",
                        &release_notes(plan),
                    ])?
                    .trim()
                    .to_string(),
            };
            let (Some(readme), Some(noted)) = (&plan.readme, &plan.noted_readme) else {
                return Ok(None);
            };
            // The note links to the release page, known for certain only now.
            let noted = noted.replace(
                &format!("https://github.com/{full}/releases/tag/{}", plan.tag),
                &release,
            );
            let mut edits = vec![Edit::Write {
                path: readme.clone(),
                contents: noted,
            }];
            if let Some(agents) = &plan.pressed_agents {
                edits.push(Edit::Write {
                    path: status::AGENTS.to_string(),
                    contents: agents.clone(),
                });
            }
            let writ_body = writ_body(plan);
            let change_request = change::Request {
                owner: &plan.owner,
                repo: &plan.request.repo,
                default_branch: &plan.default_branch,
                writ: plan.writ,
                pull_request: plan.pull_request,
                writ_title: WRIT_TITLE,
                writ_body: &writ_body,
                title: TITLE,
                branch: &Plan::branch,
                message: &|writ| commit_message(plan, writ),
                pull_request_body: &|writ| pull_request_body(plan, writ),
                edits: &edits,
                hook_config: plan.hook_config,
            };
            Ok(Some(Done::Proposed(change::submit(
                &change_request,
                clone,
                gh,
                cache,
                env,
            )?)))
        }
        Next::Archive => {
            if !ask(&format!("Archive {full}?")) {
                return Ok(None);
            }
            if let Some(description) = &plan.new_description {
                gh.run(&["repo", "edit", &full, "--description", description])?;
            }
            gh.run(&["repo", "archive", &full, "--yes"])?;
            Ok(Some(Done::Archived))
        }
    }
}

fn release_notes(plan: &Plan) -> String {
    let mut notes = format!(
        "The final release of {}, which is pressed: retired on purpose, and archived.\n\n{}\n",
        plan.request.repo,
        plan.request.reason.trim()
    );
    if let Some(successor) = &plan.request.successor {
        notes.push_str(&format!(
            "\nIts successor is [{successor}](https://github.com/{}/{successor}).\n",
            plan.owner
        ));
    }
    notes
}

/// One plan line for a file's status line (PRESS-12).
fn status_step(path: &str, found: &Found) -> String {
    match found {
        Found::Level(_, level) => format!("set {path}'s status level to pressed (was {level:?})"),
        Found::Absent => format!("leave {path} as it is: it is absent"),
        Found::NoLine => format!("leave {path} as it is: it has no status line"),
        Found::Unclosed(line) => {
            format!("leave {path} as it is: its status line, {path}:{line}, has no `.**`")
        }
        Found::Several(_) => format!("leave {path} as it is: it has several status lines"),
    }
}

fn writ_body(plan: &Plan) -> String {
    format!(
        "### The problem\n\n{} is being pressed at {}: retired on purpose, and then \
         archived. Readers of its README should see that first.\n\n{}\n\n\
         ### Acceptance criteria\n\n- [ ] README.md starts with the Pressed note, saying when, \
         at which release, and why.\n- [ ] Each status line in README.md and AGENTS.md says \
         `pressed`.\n- [ ] Then the repository is archived, by a second run of \
         `hedgewitch press`.\n\n{MARKER}\n",
        plan.request.repo,
        plan.tag,
        plan.request.reason.trim()
    )
}

fn pull_request_body(plan: &Plan, writ: u64) -> String {
    format!(
        "Closes #{writ}\n\n## What changed and why\n\nAdds the Pressed note to the top of \
         README.md: {} is retired on purpose at {}, and will be archived once this lands.\n\n\
         {}## Verification\n\nThe commit changes only {}. Hedgewitch made it with \
         `hedgewitch press`, signed with the committer's own key.\n\n{MARKER}\n",
        plan.request.repo,
        plan.tag,
        if plan
            .status
            .iter()
            .any(|(_, found)| matches!(found, Found::Level(..)))
        {
            "It also sets the status level to pressed.\n\n"
        } else {
            ""
        },
        if plan.pressed_agents.is_some() {
            "README.md and AGENTS.md"
        } else {
            "README.md"
        }
    )
}

fn commit_message(plan: &Plan, writ: u64) -> String {
    let body = change::wrap(&format!(
        "Say at the top of the README that {} is pressed at {}: retired on purpose, and \
         to be archived.",
        plan.request.repo, plan.tag
    ));
    format!("{TITLE}\n\n{body}\n\nRefs: #{writ}\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::fake_gh;
    use crate::grounds::{Drift, Leavings, Overgrowth, Repo, SlowRoots};
    use crate::vcs::tests::{HOOKS, Setup};

    const README: &str = "<!-- markdownlint-disable MD041 -->\n<div>\n\n# Garden\n\nIt grows.\n";

    fn request() -> Request {
        Request {
            repo: "garden".into(),
            at: "1.0.0".into(),
            reason: "Its ideas live on elsewhere.".into(),
            successor: Some("orchard".into()),
        }
    }

    #[test]
    fn the_note_goes_after_leading_comments_and_comes_out_again() {
        let note = note_text("o", &request(), "v1.0.0", "https://r", "2026-12-20");
        assert_eq!(
            note,
            "<!-- hedgewitch:pressed -->\n\n> **Pressed** (retired on purpose, and archived) on \
             2026-12-20, at [v1.0.0](https://r).\n> Its ideas live on elsewhere.\n> Its \
             successor is [orchard](https://github.com/o/orchard).\n"
        );
        let noted = insert_note(README, &note);
        assert!(
            noted.starts_with("<!-- markdownlint-disable MD041 -->\n<!-- hedgewitch:pressed -->\n")
        );
        assert!(noted.ends_with("> Its successor is [orchard](https://github.com/o/orchard).\n\n<div>\n\n# Garden\n\nIt grows.\n"));
        assert_eq!(remove_note(&noted).as_deref(), Some(README));
        assert_eq!(remove_note(README), None);
        assert_eq!(
            remove_note(&insert_note("# Plain\n", &note)).as_deref(),
            Some("# Plain\n")
        );
    }

    #[test]
    fn a_note_without_the_blank_line_comes_out_too() {
        // Press wrote the note this way before #50, and a repository may hold it so.
        let note = note_text("o", &request(), "v1.0.0", "https://r", "2026-12-20")
            .replacen("-->\n\n>", "-->\n>", 1);
        assert!(note.starts_with("<!-- hedgewitch:pressed -->\n> **Pressed**"));
        assert_eq!(
            remove_note(&insert_note(README, &note)).as_deref(),
            Some(README)
        );
        assert_eq!(
            remove_note(&insert_note("# Plain\n", &note)).as_deref(),
            Some("# Plain\n")
        );
    }

    #[test]
    fn a_marker_with_no_quote_after_it_comes_out_with_its_blank_line() {
        // Only a quote is the note's; the text after the blank line is the README's own.
        let readme = "<!-- hedgewitch:pressed -->\n\n# Title\n";
        assert_eq!(remove_note(readme).as_deref(), Some("# Title\n"));
    }

    #[test]
    fn descriptions_say_pressed_once() {
        assert_eq!(
            pressed_description(Some("🧭 A runtime."), Some("🧭"), "2.0.1").as_deref(),
            Some("🧭 Pressed at 2.0.1. A runtime.")
        );
        assert_eq!(
            pressed_description(Some("A runtime."), None, "2.0.1").as_deref(),
            Some("Pressed at 2.0.1. A runtime.")
        );
        assert_eq!(
            pressed_description(None, Some("🌿"), "1.0").as_deref(),
            Some("🌿 Pressed at 1.0.")
        );
        assert_eq!(
            pressed_description(Some("🧭 Pressed at 2.0.1. A runtime."), Some("🧭"), "2.0.1"),
            None,
            "truenorth-mcp's description is left alone"
        );
    }

    #[test]
    fn long_lists_of_differing_files_are_cut_short() {
        let paths: Vec<String> = (0..12).map(|i| format!("f{i}")).collect();
        assert_eq!(
            some_of(&paths),
            "12 files, such as f0, f1, f2, f3, f4, f5, f6, f7, f8, f9, and 2 more"
        );
        assert_eq!(some_of(&paths[..2]), "2 files: f0, f1");
    }

    #[test]
    fn commit_messages_wrap_at_72_columns() {
        let plan = Plan {
            owner: "o".into(),
            request: Request {
                repo: "a-repository-with-a-rather-long-name".into(),
                ..request()
            },
            default_branch: "main".into(),
            tag: "v10.20.30".into(),
            tag_commit: String::new(),
            tag_exists: true,
            release: None,
            readme: None,
            noted_readme: None,
            note_landed: false,
            status: vec![],
            pressed_agents: None,
            differing: vec![],
            writ: None,
            pull_request: None,
            hook_config: false,
            new_description: None,
            archived: false,
        };
        let message = commit_message(&plan, 1);
        assert!(
            message.lines().all(|line| line.chars().count() <= 72),
            "{message}"
        );
        assert!(message.ends_with("\n\nRefs: #1\n"), "{message}");
    }

    fn grounds() -> Grounds {
        Grounds {
            owner: "o".into(),
            repos: vec![Repo {
                name: "garden".into(),
                glyph: Some("🌿".into()),
            }],
            leavings: Leavings::default(),
            drift: Drift::default(),
            slow_roots: SlowRoots::default(),
            overgrowth: Overgrowth::default(),
        }
    }

    /// An origin at `remotes/o/garden.git` holding `files` and a hook configuration, a cache
    /// cloning it, and a fake gh answering `answers`.
    fn world(
        name: &str,
        files: &[(&str, &str)],
        answers: &[(&str, &str)],
    ) -> (Setup, Cache, Gh, PathBuf) {
        let setup = Setup::new(name, true);
        let mut files = files.to_vec();
        files.push((".pre-commit-config.yaml", HOOKS));
        let (origin, _) = setup.origin_and_checkout(&files);
        let remotes = setup.dir.join("remotes/o");
        std::fs::create_dir_all(&remotes).unwrap();
        std::fs::rename(&origin, remotes.join("garden.git")).unwrap();
        let fake = setup.dir.join("fake");
        std::fs::create_dir_all(&fake).unwrap();
        let gh = Gh::new(
            fake_gh(
                &fake,
                r#"{"description":"🌿 A garden.","default_branch":"main","archived":false}"#,
                "",
                0,
            )
            .to_string_lossy(),
        );
        std::fs::write(fake.join("stderr.release-view"), "release not found\n").unwrap();
        std::fs::write(fake.join("status.release-view"), "1").unwrap();
        std::fs::write(fake.join("stdout.issue-list"), "[]").unwrap();
        for (file, text) in answers {
            std::fs::write(fake.join(file), text).unwrap();
        }
        let cache = Cache::with_remote(
            setup.dir.join("cache"),
            gh.clone(),
            format!("file://{}", setup.dir.join("remotes").display()),
        );
        (setup, cache, gh, fake)
    }

    fn calls(fake: &Path) -> String {
        std::fs::read_to_string(fake.join("calls")).unwrap_or_default()
    }

    fn origin(setup: &Setup) -> PathBuf {
        setup.dir.join("remotes/o/garden.git")
    }

    #[test]
    fn the_first_stage_tags_publishes_and_proposes_the_note() {
        let (setup, cache, gh, fake) = world(
            "press-first",
            &[("README.md", README)],
            &[
                (
                    "stdout.release-create",
                    "https://github.com/o/garden/releases/tag/v1.0.0\n",
                ),
                (
                    "stdout.issue-create",
                    "https://github.com/o/garden/issues/4\n",
                ),
                ("stdout.pr-create", "https://github.com/o/garden/pull/5\n"),
            ],
        );
        let (plan, clone) = plan(&grounds(), &request(), "2026-12-20", &gh, &cache).unwrap();
        assert_eq!(plan.next(), Next::First);
        let text = describe(&plan);
        assert!(
            text.contains("make the signed tag v1.0.0 on main"),
            "{text}"
        );
        assert!(text.contains("publish the GitHub release v1.0.0"), "{text}");
        let mut asked = Vec::new();
        let done = press(&plan, &clone, &gh, &cache, &setup.env, &mut |q| {
            asked.push(q.to_string());
            true
        })
        .unwrap();
        assert_eq!(asked, ["Carry out the first stage?"]);
        let Some(Done::Proposed(done)) = done else {
            panic!("{done:?}");
        };
        assert_eq!((done.writ, done.pull_request), (4, 5));
        assert_eq!(done.branch, "chore/4-press");
        let origin = origin(&setup);
        setup.run(
            &origin,
            "git",
            &["rev-parse", "--verify", "refs/tags/v1.0.0"],
        );
        let readme = setup.run(&origin, "git", &["show", "chore/4-press:README.md"]);
        assert!(readme.contains(MARKER), "{readme}");
        assert!(readme.contains("[v1.0.0](https://github.com/o/garden/releases/tag/v1.0.0)"));
        assert_eq!(remove_note(&readme).as_deref(), Some(README));
        let made = calls(&fake);
        assert!(
            made.contains("release create v1.0.0 --repo o/garden --verify-tag"),
            "{made}"
        );
        assert!(!made.contains("repo archive"), "{made}");
    }

    #[test]
    fn saying_no_changes_nothing() {
        let (setup, cache, gh, fake) = world("press-no", &[("README.md", README)], &[]);
        let (plan, clone) = plan(&grounds(), &request(), "2026-12-20", &gh, &cache).unwrap();
        assert_eq!(
            press(&plan, &clone, &gh, &cache, &setup.env, &mut |_| false).unwrap(),
            None
        );
        let made = calls(&fake);
        assert!(
            !made.contains("create") && !made.contains("archive"),
            "{made}"
        );
        assert!(
            setup
                .run(&origin(&setup), "git", &["tag", "--list"])
                .is_empty(),
            "no tag was pushed"
        );
    }

    #[test]
    fn a_branch_past_its_release_is_refused() {
        let (setup, cache, gh, _) = world("press-past", &[("README.md", README)], &[]);
        // Tag the release, then move main past it.
        let origin = origin(&setup);
        let work = setup.dir.join("work");
        setup.run(&work, "git", &["tag", "v1.0.0"]);
        std::fs::write(work.join("later.rs"), "x\n").unwrap();
        setup.run(&work, "git", &["add", "--all"]);
        setup.run(
            &work,
            "git",
            &["commit", "--quiet", "--no-gpg-sign", "-m", "later"],
        );
        setup.run(
            &work,
            "git",
            &[
                "push",
                "--quiet",
                origin.to_str().unwrap(),
                "main",
                "v1.0.0",
            ],
        );
        let (plan, _) = plan(&grounds(), &request(), "2026-12-20", &gh, &cache).unwrap();
        assert!(plan.tag_exists);
        assert_eq!(plan.differing, ["later.rs"]);
        let Next::Blocked(why) = plan.next() else {
            panic!("{:?}", plan.next());
        };
        assert!(
            why.contains("differs from v1.0.0 in 1 file: later.rs."),
            "{why}"
        );
    }

    #[test]
    fn the_second_stage_describes_and_archives_once_the_note_has_landed() {
        let (setup, cache, gh, fake) = world(
            "press-second",
            &[("README.md", README)],
            &[(
                "stdout.release-view",
                r#"{"url":"https://github.com/o/garden/releases/tag/v1.0.0"}"#,
            )],
        );
        std::fs::remove_file(fake.join("status.release-view")).unwrap();
        std::fs::remove_file(fake.join("stderr.release-view")).unwrap();
        // The release was tagged, then the note landed on main.
        let origin = origin(&setup);
        let work = setup.dir.join("work");
        setup.run(&work, "git", &["tag", "v1.0.0"]);
        let note = note_text("o", &request(), "v1.0.0", "https://r", "2026-12-20");
        std::fs::write(work.join("README.md"), insert_note(README, &note)).unwrap();
        setup.run(
            &work,
            "git",
            &["commit", "--quiet", "--no-gpg-sign", "-am", "note"],
        );
        setup.run(
            &work,
            "git",
            &[
                "push",
                "--quiet",
                origin.to_str().unwrap(),
                "main",
                "v1.0.0",
            ],
        );

        let (plan, clone) = plan(&grounds(), &request(), "2026-12-21", &gh, &cache).unwrap();
        assert_eq!(
            plan.differing,
            Vec::<String>::new(),
            "the note aside, main matches"
        );
        assert_eq!(plan.next(), Next::Archive);
        let text = describe(&plan);
        assert!(
            text.contains("set the description to \"🌿 Pressed at 1.0.0. A garden.\""),
            "{text}"
        );
        let mut asked = Vec::new();
        let done = press(&plan, &clone, &gh, &cache, &setup.env, &mut |q| {
            asked.push(q.to_string());
            true
        })
        .unwrap();
        assert_eq!(done, Some(Done::Archived));
        assert_eq!(asked, ["Archive o/garden?"]);
        let made = calls(&fake);
        assert!(
            made.contains("repo edit o/garden --description 🌿 Pressed at 1.0.0. A garden."),
            "{made}"
        );
        assert!(made.contains("repo archive o/garden --yes"), "{made}");
    }

    #[test]
    fn an_open_note_pull_request_is_waited_for() {
        let issues = format!(r#"[{{"number":4,"body":"x\n{MARKER}\n"}}]"#);
        let (setup, cache, gh, fake) = world(
            "press-waiting",
            &[("README.md", README)],
            &[
                ("stdout.issue-list", &issues),
                ("stdout.pr-list", r#"[{"number":5}]"#),
                ("stdout.release-view", r#"{"url":"https://r"}"#),
            ],
        );
        std::fs::remove_file(fake.join("status.release-view")).unwrap();
        std::fs::remove_file(fake.join("stderr.release-view")).unwrap();
        let work = setup.dir.join("work");
        setup.run(&work, "git", &["tag", "v1.0.0"]);
        setup.run(
            &work,
            "git",
            &[
                "push",
                "--quiet",
                origin(&setup).to_str().unwrap(),
                "v1.0.0",
            ],
        );
        let (plan, _) = plan(&grounds(), &request(), "2026-12-20", &gh, &cache).unwrap();
        assert_eq!(plan.next(), Next::Waiting(5));
        assert!(describe(&plan).contains("waiting for pull request #5"));
    }

    #[test]
    fn bad_requests_are_refused_before_anything_is_read() {
        let gh = Gh::new("/nonexistent/gh");
        let cache = Cache::new(PathBuf::from("/nonexistent"), gh.clone());
        let mut bad = request();
        bad.reason = "two\nlines".into();
        assert_eq!(
            plan(&grounds(), &bad, "d", &gh, &cache).unwrap_err(),
            Error::BadReason
        );
        let mut bad = request();
        bad.successor = Some("../x".into());
        assert!(matches!(
            plan(&grounds(), &bad, "d", &gh, &cache).unwrap_err(),
            Error::BadSuccessor { .. }
        ));
        let mut bad = request();
        bad.repo = "elsewhere".into();
        assert!(matches!(
            plan(&grounds(), &bad, "d", &gh, &cache).unwrap_err(),
            Error::NotInGrounds { .. }
        ));
    }
    const STATUS_README: &str = "# Garden\n\n> **Status: released.** It grew.\n";
    const STATUS_AGENTS: &str = "# Agents\n\n**Current status: released.** v1.2 is the last.\n";

    fn first_stage_world(name: &str, files: &[(&str, &str)]) -> (Setup, Cache, Gh, PathBuf) {
        world(
            name,
            files,
            &[
                (
                    "stdout.release-create",
                    "https://github.com/o/garden/releases/tag/v1.0.0\n",
                ),
                (
                    "stdout.issue-create",
                    "https://github.com/o/garden/issues/4\n",
                ),
                ("stdout.pr-create", "https://github.com/o/garden/pull/5\n"),
            ],
        )
    }

    #[test]
    fn status_lines_are_set_to_pressed() {
        let (setup, cache, gh, fake) = first_stage_world(
            "press-status",
            &[("README.md", STATUS_README), ("AGENTS.md", STATUS_AGENTS)],
        );
        let (plan, clone) = plan(&grounds(), &request(), "2026-12-20", &gh, &cache).unwrap();
        assert_eq!(plan.next(), Next::First);
        press(&plan, &clone, &gh, &cache, &setup.env, &mut |_| true).unwrap();
        let origin = origin(&setup);
        let readme = setup.run(&origin, "git", &["show", "chore/4-press:README.md"]);
        assert!(readme.contains(MARKER), "{readme}");
        assert!(
            readme.ends_with("> **Status: pressed.** It grew.\n"),
            "{readme}"
        );
        let agents = setup.run(&origin, "git", &["show", "chore/4-press:AGENTS.md"]);
        assert_eq!(
            agents,
            "# Agents\n\n**Current status: pressed.** v1.2 is the last.\n"
        );
        let made = calls(&fake);
        assert!(made.contains("README.md and AGENTS.md"), "{made}");
    }

    #[test]
    fn a_file_without_a_status_line_is_left_alone() {
        let agents = "# Agents\n\nNo status here.\n";
        let (setup, cache, gh, _) = first_stage_world(
            "press-no-status",
            &[("README.md", README), ("AGENTS.md", agents)],
        );
        let (plan, clone) = plan(&grounds(), &request(), "2026-12-20", &gh, &cache).unwrap();
        assert_eq!(plan.pressed_agents, None);
        press(&plan, &clone, &gh, &cache, &setup.env, &mut |_| true).unwrap();
        let origin = origin(&setup);
        let readme = setup.run(&origin, "git", &["show", "chore/4-press:README.md"]);
        assert_eq!(remove_note(&readme).as_deref(), Some(README));
        let kept = setup.run(&origin, "git", &["show", "chore/4-press:AGENTS.md"]);
        assert_eq!(kept, agents);
    }

    #[test]
    fn several_status_lines_stop_press() {
        let readme = "> **Status: working.**\n\n> **Status: released.**\n";
        let (_setup, cache, gh, _) = world("press-several", &[("README.md", readme)], &[]);
        let (plan, _) = plan(&grounds(), &request(), "2026-12-20", &gh, &cache).unwrap();
        let Next::Blocked(why) = plan.next() else {
            panic!("{:?}", plan.next());
        };
        assert!(
            why.contains("these are several: README.md:1, README.md:3."),
            "{why}"
        );
        assert!(describe(&plan).contains("can't go on"));
    }

    #[test]
    fn the_plan_names_the_status_lines() {
        let (_setup, cache, gh, _) = world("press-plan", &[("README.md", STATUS_README)], &[]);
        let (plan, _) = plan(&grounds(), &request(), "2026-12-20", &gh, &cache).unwrap();
        let text = describe(&plan);
        assert!(
            text.contains("    set README.md's status level to pressed (was \"released\")\n"),
            "{text}"
        );
        assert!(
            text.contains("    leave AGENTS.md as it is: it is absent\n"),
            "{text}"
        );
        assert_eq!(
            status_step("AGENTS.md", &Found::NoLine),
            "leave AGENTS.md as it is: it has no status line"
        );
    }

    #[test]
    fn pressed_status_lines_may_differ_from_the_tag() {
        let (setup, cache, gh, _) = world(
            "press-pressed-differs",
            &[("README.md", STATUS_README), ("AGENTS.md", STATUS_AGENTS)],
            &[],
        );
        let origin = origin(&setup);
        let work = setup.dir.join("work");
        setup.run(&work, "git", &["tag", "v1.0.0"]);
        let note = note_text("o", &request(), "v1.0.0", "https://r", "2026-12-20");
        let noted = status::set_level(&insert_note(STATUS_README, &note), "README.md", "pressed");
        std::fs::write(work.join("README.md"), noted).unwrap();
        std::fs::write(
            work.join("AGENTS.md"),
            status::set_level(STATUS_AGENTS, "AGENTS.md", "pressed"),
        )
        .unwrap();
        setup.run(
            &work,
            "git",
            &["commit", "--quiet", "--no-gpg-sign", "-am", "note"],
        );
        setup.run(
            &work,
            "git",
            &[
                "push",
                "--quiet",
                origin.to_str().unwrap(),
                "main",
                "v1.0.0",
            ],
        );
        let (pressed, _) = plan(&grounds(), &request(), "2026-12-21", &gh, &cache).unwrap();
        assert_eq!(pressed.differing, Vec::<String>::new());

        // Any other change to a status line still differs.
        std::fs::write(
            work.join("AGENTS.md"),
            "# Agents\n\n**Current status: pressed.** Gone.\n",
        )
        .unwrap();
        setup.run(
            &work,
            "git",
            &["commit", "--quiet", "--no-gpg-sign", "-am", "more"],
        );
        setup.run(
            &work,
            "git",
            &["push", "--quiet", origin.to_str().unwrap(), "main"],
        );
        let (moved, _) = plan(&grounds(), &request(), "2026-12-21", &gh, &cache).unwrap();
        assert_eq!(moved.differing, ["AGENTS.md"]);
    }
}
