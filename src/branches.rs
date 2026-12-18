//! Merged branches (#48): branches whose work is already on the default branch, which
//! `walk` reports and `prune --only branches` deletes, directly after its dry run and with
//! no Writ or pull request, since deleting a branch has no commit to review
//! (decisions/merged-branches.md).

use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::cache::{self, BranchTip, Cache, Deletion};
use crate::change;
use crate::gh::{self, Gh};
use crate::github;
use crate::grounds::Grounds;
use crate::report::Commit;

/// The most open pull requests read for a repository. One with this many can't be judged,
/// since a branch with an open pull request past the limit could be deleted.
const PULL_REQUEST_LIMIT: usize = 1000;

/// Why merged branches couldn't be found or deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The repository isn't in the grounds file.
    NotInGrounds {
        repo: String,
    },
    Gh(gh::Error),
    Cache(cache::Error),
    /// Too many open pull requests to be sure which branches they come from.
    TooManyPullRequests {
        repo: String,
    },
    /// A deletion failed, after the branches named were deleted.
    Cut {
        deleted: Vec<String>,
        error: cache::Error,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotInGrounds { repo } => write!(
                f,
                "`{repo}` isn't in the grounds file, so prune doesn't know it. Add it as \
                 `repo \"{repo}\"`, then prune again."
            ),
            Error::Gh(error) => error.fmt(f),
            Error::Cache(error) => error.fmt(f),
            Error::TooManyPullRequests { repo } => write!(
                f,
                "{repo} has {PULL_REQUEST_LIMIT} or more open pull requests, too many to be \
                 sure none comes from a merged branch, so no branch is judged merged. Close \
                 the ones that are done, then try again."
            ),
            Error::Cut { deleted, error } if deleted.is_empty() => {
                write!(f, "Couldn't delete a branch, so none was deleted: {error}")
            }
            Error::Cut { deleted, error } => write!(
                f,
                "Deleted {} before a deletion failed: {error}",
                deleted.join(", ")
            ),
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

/// The branches of `owner/repo`, cloned at `clone`, whose work is on `default`, leaving
/// out protected branches and branches with an open pull request. GitHub is asked only
/// when some branch is merged.
pub fn merged(
    gh: &Gh,
    cache: &Cache,
    clone: &Path,
    owner: &str,
    repo: &str,
    default: &str,
) -> Result<Vec<BranchTip>, Error> {
    let tips = cache.merged_branches(clone, default)?;
    if tips.is_empty() {
        return Ok(tips);
    }
    let protected = protected(gh, owner, repo)?;
    let open = open_pull_request_branches(gh, owner, repo)?;
    Ok(tips
        .into_iter()
        .filter(|tip| !protected.contains(&tip.name) && !open.contains(&tip.name))
        .collect())
}

/// The names of `owner/repo`'s branches that branch protection or a ruleset protects.
fn protected(gh: &Gh, owner: &str, repo: &str) -> Result<Vec<String>, gh::Error> {
    let text = gh.api(&[
        "--paginate",
        "--jq",
        ".[].name",
        &format!("repos/{owner}/{repo}/branches?protected=true&per_page=100"),
    ])?;
    Ok(text
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect())
}

/// The branches of `owner/repo` itself that open pull requests come from.
fn open_pull_request_branches(gh: &Gh, owner: &str, repo: &str) -> Result<Vec<String>, Error> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct PullRequest {
        head_ref_name: String,
        is_cross_repository: bool,
    }
    let full = format!("{owner}/{repo}");
    let limit = PULL_REQUEST_LIMIT.to_string();
    let text = gh.run(&[
        "pr",
        "list",
        "--repo",
        &full,
        "--state",
        "open",
        "--json",
        "headRefName,isCrossRepository",
        "--limit",
        &limit,
    ])?;
    let found: Vec<PullRequest> = change::parse(&text, "gh pr list")?;
    if found.len() >= PULL_REQUEST_LIMIT {
        return Err(Error::TooManyPullRequests { repo: full });
    }
    Ok(found
        .into_iter()
        .filter(|pr| !pr.is_cross_repository)
        .map(|pr| pr.head_ref_name)
        .collect())
}

/// The tip of `tip`'s branch, as the report cites commits.
pub fn commit(tip: &BranchTip) -> Commit {
    Commit {
        sha: tip.sha.clone(),
        date: tip.date.clone(),
        subject: tip.subject.clone(),
    }
}

/// The merged branches prune would delete from one repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub owner: String,
    pub repo: String,
    pub default_branch: String,
    pub branches: Vec<BranchTip>,
}

/// Reads which branches prune would delete from `repo`, changing nothing. Returns the plan
/// and the cached clone it was read from.
pub fn plan(
    grounds: &Grounds,
    repo: &str,
    gh: &Gh,
    cache: &Cache,
) -> Result<(Plan, PathBuf), Error> {
    if !grounds.repos.iter().any(|r| r.name == repo) {
        return Err(Error::NotInGrounds { repo: repo.into() });
    }
    let owner = &grounds.owner;
    let github = github::repository(gh, owner, repo)?;
    let clone = cache.clone_or_fetch(owner, repo)?;
    let branches = merged(gh, cache, &clone, owner, repo, &github.default_branch)?;
    Ok((
        Plan {
            owner: owner.clone(),
            repo: repo.into(),
            default_branch: github.default_branch,
            branches,
        },
        clone,
    ))
}

/// What a dry run of `plan` would do, in plain words.
pub fn describe(plan: &Plan) -> String {
    let full = format!("{}/{}", plan.owner, plan.repo);
    if plan.branches.is_empty() {
        return format!("{full} has no merged branches to delete.\n");
    }
    let mut text = format!(
        "Prune {full}: delete branches whose work is on `{}`.\n",
        plan.default_branch
    );
    for tip in &plan.branches {
        let short: String = tip.sha.chars().take(7).collect();
        let day: String = tip.date.chars().take(10).collect();
        text.push_str(&format!(
            "  delete {} (at {short} from {day}: {})\n",
            tip.name, tip.subject
        ));
    }
    text.push_str("Each is deleted only if it still points where it does now.\n");
    text
}

/// Deletes each branch in `plan`, from the clone at `clone`, while it still points where
/// the plan saw it, and says what became of each.
pub fn cut(plan: &Plan, clone: &Path, cache: &Cache) -> Result<Vec<(String, Deletion)>, Error> {
    let mut outcomes: Vec<(String, Deletion)> = Vec::new();
    for tip in &plan.branches {
        match cache.delete_branch(clone, &tip.name, &tip.sha) {
            Ok(deletion) => outcomes.push((tip.name.clone(), deletion)),
            Err(error) => {
                return Err(Error::Cut {
                    deleted: outcomes
                        .into_iter()
                        .filter(|(_, deletion)| *deletion == Deletion::Deleted)
                        .map(|(name, _)| name)
                        .collect(),
                    error,
                });
            }
        }
    }
    Ok(outcomes)
}

/// What `cut`'s outcomes mean, one line each.
pub fn describe_outcomes(outcomes: &[(String, Deletion)]) -> String {
    outcomes
        .iter()
        .map(|(name, deletion)| match deletion {
            Deletion::Deleted => format!("Deleted {name}.\n"),
            Deletion::Moved => format!(
                "Left {name} alone: it has moved since it was read. Prune again to judge it anew.\n"
            ),
            Deletion::Gone => format!("{name} was already gone.\n"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::{fake_gh, temp_dir};
    use crate::grounds::{Drift, Leavings, Overgrowth, Repo, SlowRoots};
    use std::process::Command;

    fn git(dir: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn commit(work: &Path, message: &str) {
        git(work, &["commit", "--quiet", "--allow-empty", "-m", message]);
    }

    /// Lands `branch`, cut from `main` with one commit of its own, by a merge commit.
    fn landed(work: &Path, branch: &str) {
        git(work, &["switch", "--quiet", "-c", branch, "main"]);
        commit(work, &format!("feat: {branch}"));
        git(work, &["switch", "--quiet", "main"]);
        git(
            work,
            &[
                "merge",
                "--quiet",
                "--no-ff",
                "-m",
                &format!("Merge {branch}"),
                branch,
            ],
        );
    }

    fn grounds() -> Grounds {
        Grounds {
            owner: "o".into(),
            repos: vec![Repo {
                name: "garden".into(),
                glyph: None,
            }],
            leavings: Leavings::default(),
            drift: Drift::default(),
            slow_roots: SlowRoots::default(),
            overgrowth: Overgrowth::default(),
        }
    }

    /// A remote `o/garden` holding a landed branch, one that is protected, one with an
    /// open pull request, one with no commits of its own, and one not landed; a cache
    /// cloning from it; a fake gh; and the bare remote's path.
    fn world(name: &str, branches: bool) -> (Cache, Gh, PathBuf, PathBuf) {
        let dir = temp_dir(name);
        let work = dir.join("work");
        std::fs::create_dir_all(&work).unwrap();
        git(&work, &["init", "--quiet", "--initial-branch=main"]);
        commit(&work, "chore: plant");
        if branches {
            landed(&work, "feat/1-landed");
            landed(&work, "release");
            landed(&work, "feat/2-open");
            git(&work, &["branch", "fresh", "main"]);
            git(&work, &["switch", "--quiet", "-c", "feat/3-wip", "main"]);
            commit(&work, "feat: unfinished");
            git(&work, &["switch", "--quiet", "main"]);
        }
        let remote = dir.join("remotes/o/garden.git");
        let status = Command::new("git")
            .args(["clone", "--quiet", "--bare"])
            .arg(&work)
            .arg(&remote)
            .status()
            .unwrap();
        assert!(status.success());
        let fake = dir.join("fake");
        std::fs::create_dir_all(&fake).unwrap();
        let gh = Gh::new(
            fake_gh(
                &fake,
                r#"{"description":null,"default_branch":"main","archived":false}"#,
                "",
                0,
            )
            .to_string_lossy(),
        );
        std::fs::write(fake.join("stdout.api---paginate"), "main\nrelease\n").unwrap();
        std::fs::write(
            fake.join("stdout.pr-list"),
            r#"[{"headRefName":"feat/2-open","isCrossRepository":false},{"headRefName":"feat/1-landed","isCrossRepository":true}]"#,
        )
        .unwrap();
        let cache = Cache::with_remote(
            dir.join("cache"),
            gh.clone(),
            format!("file://{}", dir.join("remotes").display()),
        );
        (cache, gh, remote, fake)
    }

    fn names(plan: &Plan) -> Vec<&str> {
        plan.branches.iter().map(|tip| tip.name.as_str()).collect()
    }

    #[test]
    fn only_landed_unprotected_branches_without_an_open_pull_request_are_merged() {
        let (cache, gh, _, _) = world("branches-merged", true);
        let (plan, _) = plan(&grounds(), "garden", &gh, &cache).unwrap();
        assert_eq!(names(&plan), ["feat/1-landed"]);
        let tip = &plan.branches[0];
        assert_eq!(tip.subject, "feat: feat/1-landed");
        let described = describe(&plan);
        assert!(
            described.starts_with(
                "Prune o/garden: delete branches whose work is on `main`.\n  delete feat/1-landed (at "
            ),
            "{described}"
        );
        assert!(
            described.ends_with(
                ": feat: feat/1-landed)\nEach is deleted only if it still points where it does now.\n"
            ),
            "{described}"
        );
    }

    #[test]
    fn github_is_asked_only_when_a_branch_is_merged() {
        let (cache, gh, _, fake) = world("branches-none", false);
        let (plan, _) = plan(&grounds(), "garden", &gh, &cache).unwrap();
        assert_eq!(
            describe(&plan),
            "o/garden has no merged branches to delete.\n"
        );
        let calls = std::fs::read_to_string(fake.join("calls")).unwrap();
        assert!(
            !calls.contains("pr list") && !calls.contains("--paginate"),
            "{calls}"
        );
    }

    #[test]
    fn a_cut_deletes_only_branches_still_where_they_were_read() {
        let (cache, gh, remote, _) = world("branches-cut", true);
        let (mut plan, clone) = plan(&grounds(), "garden", &gh, &cache).unwrap();
        let wip = git(&remote, &["rev-parse", "refs/heads/feat/3-wip"]);
        // Two more branches that look merged: one moves after it is read, and one is
        // deleted by someone else first.
        let mut moved = plan.branches[0].clone();
        moved.name = "moved".into();
        git(&remote, &["branch", "moved", &moved.sha]);
        git(&remote, &["update-ref", "refs/heads/moved", wip.trim()]);
        let mut gone = plan.branches[0].clone();
        gone.name = "gone".into();
        plan.branches.push(moved);
        plan.branches.push(gone);
        let outcomes = cut(&plan, &clone, &cache).unwrap();
        assert_eq!(
            outcomes,
            [
                ("feat/1-landed".to_string(), Deletion::Deleted),
                ("moved".to_string(), Deletion::Moved),
                ("gone".to_string(), Deletion::Gone),
            ]
        );
        assert_eq!(
            describe_outcomes(&outcomes),
            "Deleted feat/1-landed.\nLeft moved alone: it has moved since it was read. Prune \
             again to judge it anew.\ngone was already gone.\n"
        );
        let left = git(&remote, &["for-each-ref", "--format=%(refname:strip=2)"]);
        assert_eq!(
            left,
            "feat/2-open\nfeat/3-wip\nfresh\nmain\nmoved\nrelease\n"
        );
    }

    #[test]
    fn too_many_open_pull_requests_to_judge_is_an_error() {
        let (cache, gh, _, fake) = world("branches-too-many", true);
        let many: Vec<String> = (0..PULL_REQUEST_LIMIT)
            .map(|n| format!(r#"{{"headRefName":"b{n}","isCrossRepository":false}}"#))
            .collect();
        std::fs::write(fake.join("stdout.pr-list"), format!("[{}]", many.join(","))).unwrap();
        assert_eq!(
            plan(&grounds(), "garden", &gh, &cache).unwrap_err(),
            Error::TooManyPullRequests {
                repo: "o/garden".into()
            }
        );
    }

    #[test]
    fn a_repository_outside_the_grounds_file_is_refused() {
        let (cache, gh, _, _) = world("branches-unknown", false);
        assert_eq!(
            plan(&grounds(), "elsewhere", &gh, &cache).unwrap_err(),
            Error::NotInGrounds {
                repo: "elsewhere".into()
            }
        );
    }
}
