//! `prune` (#8): turns a repository's leavings into a Writ, a signed commit on its own
//! branch, and a pull request, never touching the default branch (decisions/writing-changes.md, decisions/prune.md).
//!
//! A dry run, the default, reads everything and changes nothing.

use std::fmt;
use std::path::Path;

use crate::cache::{self, Cache};
use crate::change;
use crate::gh::{self, Gh};
use crate::github;
use crate::grounds::Grounds;
use crate::leavings::{self, Match};
use crate::vcs::{self, Edit};

/// Hidden in every Writ and pull request prune writes, so a rerun finds them.
pub const MARKER: &str = "<!-- hedgewitch:prune:leavings -->";
/// The Writ's title.
pub const WRIT_TITLE: &str = "writ: remove leftover files";
/// The commit's and pull request's title.
pub const TITLE: &str = "chore: remove leftover files";

/// Why prune stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The repository isn't in the grounds file, whose leavings patterns prune uses.
    NotInGrounds {
        repo: String,
    },
    Gh(gh::Error),
    Cache(cache::Error),
    Leavings(leavings::Error),
    Vcs(vcs::Error),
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
            Error::Leavings(error) => error.fmt(f),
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

/// What prune would do to one repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub owner: String,
    pub repo: String,
    pub default_branch: String,
    /// The leavings to remove.
    pub cuts: Vec<Match>,
    /// An open Writ from an earlier run, which prune reuses.
    pub writ: Option<u64>,
    /// An open pull request from an earlier run, which prune updates.
    pub pull_request: Option<u64>,
    /// Whether the default branch has a `.pre-commit-config.yaml`, for a git push's scan.
    pub hook_config: bool,
}

impl Plan {
    /// The branch the cut goes on, once the Writ's number is known.
    pub fn branch(writ: u64) -> String {
        format!("chore/{writ}-prune-leavings")
    }
}

/// Reads what prune would do to `repo`, changing nothing. Returns the plan and the cached
/// clone it was read from.
pub fn plan(
    grounds: &Grounds,
    repo: &str,
    gh: &Gh,
    cache: &Cache,
) -> Result<(Plan, std::path::PathBuf), Error> {
    if !grounds.repos.iter().any(|r| r.name == repo) {
        return Err(Error::NotInGrounds { repo: repo.into() });
    }
    let owner = &grounds.owner;
    let matcher =
        leavings::matcher(&leavings::patterns(&grounds.leavings)).map_err(Error::Leavings)?;
    let github = github::repository(gh, owner, repo)?;
    let clone = cache.clone_or_fetch(owner, repo)?;
    let files = cache::files(&clone)?;
    let cuts = leavings::find(&matcher, &files);
    let writ = change::find_writ(gh, owner, repo, MARKER)?;
    let pull_request = match writ {
        Some(writ) => change::find_pull_request(gh, owner, repo, &Plan::branch(writ))?,
        None => None,
    };
    Ok((
        Plan {
            owner: owner.clone(),
            repo: repo.into(),
            default_branch: github.default_branch,
            cuts,
            writ,
            pull_request,
            hook_config: files.iter().any(|f| f == ".pre-commit-config.yaml"),
        },
        clone,
    ))
}

/// One line per cut, as the Writ, pull request, and commit list them.
fn cut_lines(cuts: &[Match]) -> String {
    cuts.iter()
        .map(|m| {
            let files = if m.files == 1 {
                String::new()
            } else {
                format!("{} files, ", m.files)
            };
            format!("- `{}` ({files}matched by `{}`)\n", m.path, m.pattern)
        })
        .collect()
}

/// The Writ's body.
pub fn writ_body(plan: &Plan) -> String {
    format!(
        "### The problem\n\nHedgewitch's walk found files left over from past work on `{}`:\n\n{}\n\
         ### Why it matters\n\nLeftover plans, logs, and scratch files mislead people and \
         agents about what the project is and does.\n\n\
         ### Acceptance criteria\n\n- [ ] The files above are removed from `{}`.\n\n{MARKER}\n",
        plan.default_branch,
        cut_lines(&plan.cuts),
        plan.default_branch,
    )
}

/// The pull request's body.
pub fn pull_request_body(plan: &Plan, writ: u64) -> String {
    format!(
        "Closes #{writ}\n\n## What changed and why\n\nRemoves files left over from past work, \
         which Hedgewitch's walk found on `{}`:\n\n{}\n## Verification\n\nThe commit removes \
         only these paths. Hedgewitch made it with `hedgewitch prune --cut`, signed with the \
         committer's own key.\n\n{MARKER}\n",
        plan.default_branch,
        cut_lines(&plan.cuts),
    )
}

/// The commit's message.
pub fn commit_message(plan: &Plan, writ: u64) -> String {
    let paths: String = plan
        .cuts
        .iter()
        .map(|m| format!("- {}\n", m.path))
        .collect();
    format!(
        "{TITLE}\n\nRemove files left over from past work that Hedgewitch's walk found:\n\n\
         {paths}\nRefs: #{writ}\n"
    )
}

/// What a dry run of `plan` would do, in plain words.
pub fn describe(plan: &Plan) -> String {
    let full = format!("{}/{}", plan.owner, plan.repo);
    if plan.cuts.is_empty() {
        return match plan.writ {
            Some(writ) => format!(
                "{full} has no leftover files to remove. Issue #{writ}, filed by an earlier \
                 prune, is still open: close it if the files are gone.\n"
            ),
            None => format!("{full} has no leftover files to remove.\n"),
        };
    }
    let mut text = format!(
        "Prune {full}: remove leftover files from `{}`.\n",
        plan.default_branch
    );
    for m in &plan.cuts {
        let files = if m.files == 1 {
            String::new()
        } else {
            format!("{} files, ", m.files)
        };
        text.push_str(&format!(
            "  remove {} ({files}matched by `{}`)\n",
            m.path, m.pattern
        ));
    }
    let branch = match plan.writ {
        Some(writ) => {
            text.push_str(&format!(
                "  update issue #{writ}, the Writ an earlier prune filed\n"
            ));
            Plan::branch(writ)
        }
        None => {
            text.push_str(&format!(
                "  file an issue (a Writ, the estate's planned-work issue) titled \"{WRIT_TITLE}\"\n"
            ));
            "chore/<writ>-prune-leavings".to_string()
        }
    };
    text.push_str(&format!(
        "  push one signed commit, \"{TITLE}\", to the branch {branch}\n"
    ));
    match plan.pull_request {
        Some(pr) => text.push_str(&format!("  update pull request #{pr}\n")),
        None => text.push_str(&format!(
            "  open a pull request into {} titled \"{TITLE}\"\n",
            plan.default_branch
        )),
    }
    text
}

/// What a cut did.
pub type Done = change::Done;

/// Carries out `plan`, whose clone is at `clone`: files or updates the Writ, makes and
/// pushes the signed commit, and opens or updates the pull request. `env` is added to
/// every git and pre-commit command, after the cache's own.
pub fn cut(
    plan: &Plan,
    clone: &Path,
    gh: &Gh,
    cache: &Cache,
    env: &[(String, String)],
) -> Result<Option<Done>, Error> {
    if plan.cuts.is_empty() {
        return Ok(None);
    }
    let edits: Vec<Edit> = plan
        .cuts
        .iter()
        .map(|m| Edit::Remove(m.path.clone()))
        .collect();
    let request = change::Request {
        owner: &plan.owner,
        repo: &plan.repo,
        default_branch: &plan.default_branch,
        writ: plan.writ,
        pull_request: plan.pull_request,
        writ_title: WRIT_TITLE,
        writ_body: &writ_body(plan),
        title: TITLE,
        branch: &Plan::branch,
        message: &|writ| commit_message(plan, writ),
        pull_request_body: &|writ| pull_request_body(plan, writ),
        edits: &edits,
        hook_config: plan.hook_config,
    };
    Ok(Some(change::submit(&request, clone, gh, cache, env)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::fake_gh;
    use crate::grounds::{Drift, Leavings, Overgrowth, Repo, SlowRoots};
    use crate::vcs::tests::{HOOKS, Setup};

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

    const PLANTED: &[(&str, &str)] = &[
        ("README.md", "r\n"),
        (".agent/plan.md", "p\n"),
        (".agent/notes.md", "n\n"),
        ("build.log", "l\n"),
    ];

    /// A world whose repository holds `PLANTED` and a hook configuration.
    fn world(name: &str, answers: &[(&str, &str)]) -> (Setup, Cache, Gh, std::path::PathBuf) {
        let mut files = PLANTED.to_vec();
        files.push((".pre-commit-config.yaml", HOOKS));
        world_of(name, &files, answers)
    }

    /// A Setup whose origin holds `files` and is served at `remotes/o/garden.git`, a cache
    /// that clones from it, and a fake gh answering `answers` (file name, text).
    fn world_of(
        name: &str,
        files: &[(&str, &str)],
        answers: &[(&str, &str)],
    ) -> (Setup, Cache, Gh, std::path::PathBuf) {
        let setup = Setup::new(name, true);
        let (origin, _) = setup.origin_and_checkout(files);
        let remotes = setup.dir.join("remotes/o");
        std::fs::create_dir_all(&remotes).unwrap();
        std::fs::rename(&origin, remotes.join("garden.git")).unwrap();
        let fake = setup.dir.join("fake");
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

    #[test]
    fn a_dry_run_reads_and_changes_nothing() {
        let (_setup, cache, gh, fake) = world("prune-dry", &[("stdout.issue-list", "[]")]);
        let (plan, _) = plan(&grounds(), "garden", &gh, &cache).unwrap();
        assert_eq!(
            describe(&plan),
            "Prune o/garden: remove leftover files from `main`.
  remove .agent (2 files, matched by `.agent/`)
  remove build.log (matched by `*.log`)
  file an issue (a Writ, the estate's planned-work issue) titled \"writ: remove leftover files\"
  push one signed commit, \"chore: remove leftover files\", to the branch chore/<writ>-prune-leavings
  open a pull request into main titled \"chore: remove leftover files\"
"
        );
        let made = calls(&fake);
        assert!(!made.contains("create") && !made.contains("edit"), "{made}");
    }

    #[test]
    fn a_cut_files_a_writ_pushes_a_signed_commit_and_opens_a_pull_request() {
        let (setup, cache, gh, fake) = world(
            "prune-cut",
            &[
                ("stdout.issue-list", "[]"),
                (
                    "stdout.issue-create",
                    "https://github.com/o/garden/issues/7\n",
                ),
                ("stdout.pr-create", "https://github.com/o/garden/pull/8\n"),
            ],
        );
        let (plan, clone) = plan(&grounds(), "garden", &gh, &cache).unwrap();
        let done = cut(&plan, &clone, &gh, &cache, &setup.env)
            .unwrap()
            .unwrap();
        assert_eq!(
            done,
            Done {
                writ: 7,
                branch: "chore/7-prune-leavings".into(),
                pull_request: 8,
            }
        );
        let origin = setup.dir.join("remotes/o/garden.git");
        assert_eq!(
            setup.run(
                &origin,
                "git",
                &["ls-tree", "-r", "--name-only", "chore/7-prune-leavings"]
            ),
            ".pre-commit-config.yaml\nREADME.md\n"
        );
        let message = setup.run(
            &origin,
            "git",
            &["log", "-1", "--format=%B", "chore/7-prune-leavings"],
        );
        assert!(
            message.starts_with("chore: remove leftover files\n"),
            "{message}"
        );
        assert!(message.contains("Refs: #7"), "{message}");
        assert_eq!(
            setup
                .run(&origin, "git", &["ls-tree", "-r", "--name-only", "main"])
                .lines()
                .count(),
            5,
            "main is untouched"
        );
        let made = calls(&fake);
        assert!(
            made.contains("issue create --repo o/garden --title writ: remove leftover files"),
            "{made}"
        );
        assert!(
            made.contains("pr create --repo o/garden --base main --head chore/7-prune-leavings"),
            "{made}"
        );
    }

    #[test]
    fn a_rerun_reuses_the_open_writ_and_pull_request() {
        let issues = format!(
            r#"[{{"number":3,"body":"unrelated"}},{{"number":7,"body":"earlier\n{MARKER}\n"}}]"#
        );
        let (setup, cache, gh, fake) = world(
            "prune-rerun",
            &[
                ("stdout.issue-list", &issues),
                ("stdout.pr-list", r#"[{"number":8}]"#),
            ],
        );
        let (plan, clone) = plan(&grounds(), "garden", &gh, &cache).unwrap();
        assert_eq!((plan.writ, plan.pull_request), (Some(7), Some(8)));
        assert!(describe(&plan).contains("update issue #7"));
        assert!(describe(&plan).contains("update pull request #8"));
        let done = cut(&plan, &clone, &gh, &cache, &setup.env)
            .unwrap()
            .unwrap();
        assert_eq!((done.writ, done.pull_request), (7, 8));
        let made = calls(&fake);
        assert!(made.contains("issue edit 7 --repo o/garden"), "{made}");
        assert!(made.contains("pr edit 8 --repo o/garden"), "{made}");
        assert!(!made.contains("create"), "{made}");
    }

    #[test]
    fn nothing_to_cut_changes_nothing() {
        let (setup, cache, gh, fake) = world("prune-nothing", &[("stdout.issue-list", "[]")]);
        let mut grounds = grounds();
        grounds.leavings = Leavings {
            patterns: vec!["nothing-matches/".into()],
            replace: true,
        };
        let (plan, clone) = plan(&grounds, "garden", &gh, &cache).unwrap();
        assert_eq!(
            describe(&plan),
            "o/garden has no leftover files to remove.\n"
        );
        assert_eq!(cut(&plan, &clone, &gh, &cache, &setup.env).unwrap(), None);
        assert!(!calls(&fake).contains("create"));
    }

    #[test]
    fn without_a_scanned_push_nothing_is_filed() {
        // The repository has no .pre-commit-config.yaml, so nothing would scan the push.
        let (setup, cache, gh, fake) =
            world_of("prune-no-scan", PLANTED, &[("stdout.issue-list", "[]")]);
        let (plan, clone) = plan(&grounds(), "garden", &gh, &cache).unwrap();
        let error = cut(&plan, &clone, &gh, &cache, &setup.env).unwrap_err();
        assert!(
            matches!(error, Error::Vcs(vcs::Error::NoScannedPush { .. })),
            "{error:?}"
        );
        assert!(!calls(&fake).contains("create"), "no Writ was filed");
    }

    #[test]
    fn a_repository_outside_the_grounds_is_refused() {
        let (_setup, cache, gh, _) = world("prune-unknown", &[]);
        assert_eq!(
            plan(&grounds(), "elsewhere", &gh, &cache).unwrap_err(),
            Error::NotInGrounds {
                repo: "elsewhere".into()
            }
        );
    }

    #[test]
    fn texts_list_every_cut_and_carry_the_marker() {
        let plan = Plan {
            owner: "o".into(),
            repo: "r".into(),
            default_branch: "trunk".into(),
            cuts: vec![Match {
                path: "scratch".into(),
                pattern: "scratch/".into(),
                files: 2,
            }],
            writ: None,
            pull_request: None,
            hook_config: false,
        };
        assert!(writ_body(&plan).contains("- `scratch` (2 files, matched by `scratch/`)"));
        assert!(writ_body(&plan).ends_with(&format!("{MARKER}\n")));
        assert!(pull_request_body(&plan, 4).starts_with("Closes #4\n"));
        assert!(pull_request_body(&plan, 4).contains(MARKER));
        assert_eq!(
            commit_message(&plan, 4),
            "chore: remove leftover files\n\nRemove files left over from past work that \
             Hedgewitch's walk found:\n\n- scratch\n\nRefs: #4\n"
        );
    }
}
