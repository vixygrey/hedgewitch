//! `walk` (#7): visits every repository in the grounds file and reports its leavings (#4),
//! drift (#6), overgrowth (#5, #35, #36), slow roots (#22), and bare soil (#23), touching nothing
//! (decisions/walk-report.md).

use std::fmt;

use crate::bare_soil;
use crate::branches;
use crate::cache::{self, Cache};
use crate::dates;
use crate::design;
use crate::drift;
use crate::evidence;
use crate::flake_inputs;
use crate::gh::{self, Gh};
use crate::github;
use crate::grounds::{Drift, Grounds, Repo};
use crate::leavings;
use crate::markers;
use crate::npm;
use crate::overgrowth;
use crate::report::{Finding, RepoReport, Report, Settings};
use crate::reviews;
use crate::slow_roots;

/// Why a walk stopped before visiting every repository. A problem with one repository
/// doesn't stop the walk: it goes in that repository's report instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `gh` is missing or has no credentials, so no repository can be read.
    Gh(gh::Error),
    /// `git` is missing, or the cache has nowhere to live.
    Cache(cache::Error),
    /// A leavings pattern in the grounds file isn't valid.
    Leavings(leavings::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Gh(error) => error.fmt(f),
            Error::Cache(error) => error.fmt(f),
            Error::Leavings(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

/// Walks every repository in `grounds`, reading GitHub through `gh` and the files of each
/// default branch from `cache`. With `build`, each Cargo project is compiled to find
/// unused crates, running its build scripts (decisions/cargo-overgrowth.md).
pub fn walk(grounds: &Grounds, gh: &Gh, cache: &Cache, build: bool) -> Result<Report, Error> {
    // A bad pattern is a mistake in the grounds file, so it stops the walk before any
    // repository is read, rather than being reported against each one.
    leavings::matcher(&leavings::patterns(&grounds.leavings)).map_err(Error::Leavings)?;
    let settings = Settings {
        slow_roots: grounds.slow_roots,
        overgrowth: grounds.overgrowth,
    };
    let baseline = read_baseline(cache, &grounds.drift)?;
    let mut report = Report::new(&grounds.owner, settings);
    for repo in &grounds.repos {
        report
            .repos
            .push(walk_repo(grounds, &baseline, repo, gh, cache, build)?);
    }
    Ok(report)
}

/// The baseline's copies of the shared files, read once for every repository: none when
/// the grounds file names no baseline, and the reason when they can't be read, which each
/// repository's report then carries as an error (decisions/shared-files.md).
type BaselineCopies = Result<Vec<drift::BaselineCopy>, String>;

fn read_baseline(cache: &Cache, drift: &Drift) -> Result<BaselineCopies, Error> {
    let Some(baseline) = &drift.baseline else {
        return Ok(Ok(Vec::new()));
    };
    let named = format!("{}/{}", baseline.owner, baseline.repo);
    let clone = match cache.clone_or_fetch(&baseline.owner, &baseline.repo) {
        Ok(clone) => clone,
        Err(error) => {
            let error = stop_on_cache(error)?;
            return Ok(Err(format!(
                "Couldn't read the baseline {named} for shared files: {error}"
            )));
        }
    };
    let mut copies = Vec::new();
    for shared in &drift.shared {
        let at = drift::baseline_path(baseline, &shared.path);
        let bytes = match cache.read_bytes(&clone, "HEAD", &at) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => {
                return Ok(Err(format!(
                    "The baseline {named} has no {at} to compare {} with: fix the grounds \
                     file's `drift`, or add the file to the baseline.",
                    shared.path
                )));
            }
            Err(error) => {
                let error = stop_on_cache(error)?;
                return Ok(Err(format!(
                    "Couldn't read {at} in the baseline {named}: {error}"
                )));
            }
        };
        copies.push(drift::BaselineCopy {
            shared: shared.clone(),
            source: format!("{named}:{at}"),
            bytes,
        });
    }
    Ok(Ok(copies))
}

/// Walks one repository. Errors that would stop every repository's walk are returned;
/// any other is recorded in the repository's report, and the checks that don't depend on
/// what failed still run.
fn walk_repo(
    grounds: &Grounds,
    baseline: &BaselineCopies,
    repo: &Repo,
    gh: &Gh,
    cache: &Cache,
    build: bool,
) -> Result<RepoReport, Error> {
    let owner = &grounds.owner;
    let mut report = RepoReport::new(repo.name.clone());
    // Reading the repository first finds a missing or unreadable one before cloning it.
    let github = match github::repository(gh, owner, &repo.name) {
        Ok(github) => github,
        Err(error) => {
            report.errors.push(stop_on_gh(error)?);
            return Ok(report);
        }
    };
    let (clone, files) = match cache
        .clone_or_fetch(owner, &repo.name)
        .and_then(|clone| cache::files(&clone).map(|files| (clone, files)))
    {
        Ok(found) => found,
        Err(error) => {
            report.errors.push(stop_on_cache(error)?);
            return Ok(report);
        }
    };
    let target = build.then(|| cache.root().join("targets").join(owner).join(&repo.name));
    match overgrowth::check(cache, &clone, &files, target.as_deref()) {
        Ok(found) => {
            report.findings.extend(found.findings);
            report.notes.extend(found.notes);
            report.errors.extend(found.errors);
        }
        Err(error) => report.errors.push(error.to_string()),
    }
    match npm::check(cache, &clone, &files) {
        Ok((findings, notes)) => {
            report.findings.extend(findings);
            report.notes.extend(notes);
        }
        Err(error) => report.errors.push(error.to_string()),
    }
    match flake_inputs::check(cache, &clone, &files, &grounds.overgrowth, dates::now()) {
        Ok((findings, notes)) => {
            report.findings.extend(findings);
            report.notes.extend(notes);
        }
        Err(error) => report.errors.push(stop_on_cache(error)?),
    }
    match leavings::check(&clone, &files, &grounds.leavings) {
        Ok(found) => report.findings.extend(found),
        Err(error) => report.errors.push(error.to_string()),
    }
    match branches::merged(gh, cache, &clone, owner, &repo.name, &github.default_branch) {
        Ok(tips) => report
            .findings
            .extend(tips.iter().map(|tip| Finding::MergedBranch {
                branch: tip.name.clone(),
                last_commit: branches::commit(tip),
            })),
        Err(branches::Error::Gh(error)) => {
            let error = stop_on_gh(error)?;
            report
                .errors
                .push(format!("Couldn't check for merged branches: {error}"));
        }
        Err(branches::Error::Cache(error)) => report.errors.push(stop_on_cache(error)?),
        Err(error) => report.errors.push(error.to_string()),
    }
    report.findings.extend(drift::check(
        repo,
        &grounds.drift,
        github.description.as_deref(),
        &files,
    ));
    match baseline {
        Ok(copies) => {
            for copy in copies {
                let path = &copy.shared.path;
                let room = if files.contains(path) {
                    match cache.read_bytes(&clone, "HEAD", path) {
                        Ok(bytes) => bytes,
                        Err(error) => {
                            let error = stop_on_cache(error)?;
                            report
                                .errors
                                .push(format!("Couldn't read {path} for drift: {error}"));
                            continue;
                        }
                    }
                } else {
                    None
                };
                report
                    .findings
                    .extend(drift::compare(copy, room.as_deref()));
            }
        }
        Err(reason) => report.errors.push(reason.clone()),
    }
    let settings = &grounds.slow_roots;
    match slow_roots::read(gh, owner, &repo.name, &github.default_branch, settings) {
        Ok(workflows) => {
            let (findings, notes) = slow_roots::judge(&workflows, settings, &github.default_branch);
            report.findings.extend(findings);
            report.notes.extend(notes);
        }
        Err(error) => {
            let error = stop_on_gh(error)?;
            report
                .errors
                .push(format!("Couldn't read CI runs for slow roots: {error}"));
        }
    }
    let reporting = match bare_soil::private_reporting(gh, owner, &repo.name) {
        Ok(enabled) => Some(enabled),
        Err(error) => {
            let error = stop_on_gh(error)?;
            report.errors.push(format!(
                "Couldn't check whether private vulnerability reporting is on: {error}"
            ));
            None
        }
    };
    report.findings.extend(bare_soil::check(&files, reporting));
    walk_documents(
        gh,
        cache,
        &clone,
        &files,
        owner,
        &repo.name,
        &dates::today(),
        &mut report,
    )?;
    Ok(report)
}

/// Reports what the default branch's documents show: overdue reviews, stale design markers,
/// and, in an audited repository, releases lacking evidence (decisions/walk-document-reports.md).
/// A file or request that fails goes in the report's errors, as WALK-4 sets out, and stops only
/// its own check.
#[expect(
    clippy::too_many_arguments,
    reason = "the walk's state, passed down as walk_repo has it"
)]
fn walk_documents(
    gh: &Gh,
    cache: &Cache,
    clone: &std::path::Path,
    files: &[String],
    owner: &str,
    repo: &str,
    today: &str,
    report: &mut RepoReport,
) -> Result<(), Error> {
    // Each check's outcome: Ok(Err(message)) when this repository's file or request failed.
    type Checked = Result<Result<(), String>, Error>;
    let read = |path: &str| -> Result<Result<Option<String>, String>, Error> {
        if !files.iter().any(|file| file == path) {
            return Ok(Ok(None));
        }
        match cache.read(clone, "HEAD", path) {
            Ok(text) => Ok(Ok(text)),
            Err(error) => Ok(Err(format!(
                "Couldn't read {path}: {}",
                stop_on_cache(error)?
            ))),
        }
    };
    let reviews = |report: &mut RepoReport| -> Checked {
        for path in reviews::REVIEWED {
            let text = match read(path)? {
                Ok(Some(text)) => text,
                Ok(None) => continue,
                Err(message) => return Ok(Err(message)),
            };
            report
                .overdue_reviews
                .extend(reviews::overdue(path, &text, today));
            if path == reviews::REVIEWED[0] {
                report
                    .overdue_reviews
                    .extend(reviews::accepted(path, &text, today));
            }
        }
        Ok(Ok(()))
    };
    let markers = |report: &mut RepoReport| -> Checked {
        for path in design::design_paths(files) {
            let text = match read(&path)? {
                Ok(Some(text)) => text,
                Ok(None) => continue,
                Err(message) => return Ok(Err(message)),
            };
            let found = markers::stale(&path, &text, owner, repo, |o, r, n| {
                markers::lookup(gh, o, r, n)
            });
            match found {
                Ok(found) => report.stale_markers.extend(found),
                Err(error) => {
                    return Ok(Err(format!(
                        "Couldn't check design markers: {}",
                        stop_on_gh(error)?
                    )));
                }
            }
        }
        Ok(Ok(()))
    };
    let evidence = |report: &mut RepoReport| -> Checked {
        let text = match read(crate::audited::AUDITED)? {
            Ok(Some(text)) => text,
            Ok(None) => return Ok(Ok(())),
            Err(message) => return Ok(Err(message)),
        };
        let Some(Some(since)) = evidence::since(&text) else {
            return Ok(Ok(()));
        };
        let checked = evidence::releases(gh, owner, repo).and_then(|releases| {
            evidence::check(&releases, &since, |digest, predicate| {
                evidence::attested(gh, owner, repo, digest, predicate)
            })
        });
        match checked {
            Ok(found) => report.release_evidence.extend(found),
            Err(error) => {
                return Ok(Err(format!(
                    "Couldn't check release evidence: {}",
                    stop_on_gh(error)?
                )));
            }
        }
        Ok(Ok(()))
    };
    for check in [
        &reviews as &dyn Fn(&mut RepoReport) -> Checked,
        &markers,
        &evidence,
    ] {
        if let Err(message) = check(report)? {
            report.errors.push(message);
        }
    }
    Ok(())
}

/// The message for a `gh` error about one repository, or the error itself when it would
/// stop every repository's walk.
fn stop_on_gh(error: gh::Error) -> Result<String, Error> {
    match error {
        gh::Error::NotInstalled { .. } | gh::Error::NotAuthenticated { .. } => {
            Err(Error::Gh(error))
        }
        other => Ok(other.to_string()),
    }
}

/// The message for a cache error about one repository, or the error itself when it would
/// stop every repository's walk.
fn stop_on_cache(error: cache::Error) -> Result<String, Error> {
    match error {
        cache::Error::NoGit | cache::Error::NoCacheDir => Err(Error::Cache(error)),
        other => Ok(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::{fake_gh, temp_dir};
    use crate::grounds::{Baseline, Compare, Leavings, Overgrowth, Shared, SlowRoots};
    use crate::report::{DriftKind, Finding, Missing, SharedState};
    use std::path::Path;
    use std::process::Command;

    fn git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    /// A remote for `owner/repo` under `remotes`, with `paths` committed.
    fn remote(remotes: &Path, owner: &str, repo: &str, paths: &[&str]) {
        let files: Vec<(&str, &str)> = paths.iter().map(|path| (*path, "x")).collect();
        remote_with(remotes, owner, repo, &files);
    }

    /// A remote for `owner/repo` under `remotes`, with each `(path, contents)` committed.
    fn remote_with(remotes: &Path, owner: &str, repo: &str, files: &[(&str, &str)]) {
        let work = remotes.join("work").join(repo);
        std::fs::create_dir_all(&work).unwrap();
        git(&work, &["init", "--quiet", "--initial-branch=main"]);
        for (path, contents) in files {
            let file = work.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, contents).unwrap();
        }
        git(&work, &["add", "--all"]);
        git(&work, &["commit", "--quiet", "-m", "chore: plant"]);
        let bare = remotes.join(owner).join(format!("{repo}.git"));
        std::fs::create_dir_all(bare.parent().unwrap()).unwrap();
        let status = Command::new("git")
            .args(["clone", "--quiet", "--bare"])
            .arg(&work)
            .arg(&bare)
            .status()
            .unwrap();
        assert!(status.success());
    }

    fn grounds(repos: &[(&str, Option<&str>)]) -> Grounds {
        Grounds {
            owner: "o".into(),
            repos: repos
                .iter()
                .map(|(name, glyph)| Repo {
                    name: (*name).into(),
                    glyph: glyph.map(str::to_string),
                })
                .collect(),
            leavings: Leavings::default(),
            drift: Drift::default(),
            slow_roots: SlowRoots::default(),
            overgrowth: Overgrowth::default(),
        }
    }

    #[test]
    fn a_walk_reports_every_kind_of_finding() {
        let dir = temp_dir("walk-findings");
        remote(
            &dir.join("remotes"),
            "o",
            "garden",
            &["README.md", ".agent/plan.md", "src/main.rs"],
        );
        // The fake answers every request alike: the description, then reporting.
        let gh = Gh::new(
            fake_gh(&dir, r#"{"description":"A garden","default_branch":"main","archived":false,"enabled":false,"workflows":[]}"#, "", 0).to_string_lossy(),
        );
        let cache = Cache::with_remote(
            dir.join("cache"),
            gh.clone(),
            format!("file://{}", dir.join("remotes").display()),
        );
        let report = walk(&grounds(&[("garden", Some("🌿"))]), &gh, &cache, false).unwrap();
        assert_eq!(report.exit_status(), 0);
        let [garden] = report.repos.as_slice() else {
            panic!("one repository: {report:?}");
        };
        assert_eq!(garden.errors, Vec::<String>::new());
        let summary: Vec<String> = garden
            .findings
            .iter()
            .map(|finding| match finding {
                Finding::Leaving { path, .. } => format!("leaving {path}"),
                Finding::Drift { drift, .. } => format!("drift {drift:?}"),
                Finding::BareSoil { missing, .. } => format!("bare soil {missing:?}"),
                Finding::SlowRoot { job, .. } => format!("slow root {job}"),
                Finding::Outdated { dependency, .. } => format!("outdated {dependency}"),
                Finding::PossiblyUnused { dependency, .. } => format!("unused {dependency}"),
                Finding::StaleInput { input, .. } => format!("stale {input}"),
                Finding::SharedFile { path, .. } => format!("shared file {path}"),
                Finding::MergedBranch { branch, .. } => format!("merged {branch}"),
            })
            .collect();
        assert_eq!(
            summary,
            [
                "leaving .agent",
                "drift Glyph",
                "drift Masthead",
                &format!("bare soil {:?}", Missing::Licence),
                &format!("bare soil {:?}", Missing::SecurityPolicy),
                &format!("bare soil {:?}", Missing::PrivateVulnerabilityReporting),
            ]
        );
        assert!(matches!(
            garden.findings[1],
            Finding::Drift {
                drift: DriftKind::Glyph,
                ..
            }
        ));
    }

    /// A walk of `garden`, with `drift` comparing its shared files with `o/base`.
    fn walk_shared(name: &str, drift: Drift) -> Report {
        let dir = temp_dir(name);
        let remotes = dir.join("remotes");
        remote_with(
            &remotes,
            "o",
            "garden",
            &[
                ("README.md", "x"),
                (".editorconfig", "root = false\n"),
                ("AGENTS.md", "# AGENTS.md\n\n## One\n\n## Ours\n"),
            ],
        );
        remote_with(
            &remotes,
            "o",
            "base",
            &[
                ("templates/dot-editorconfig", "root = true\n"),
                ("templates/AGENTS.md", "# AGENTS.md\n\n## One\n\n## Two\n"),
                ("templates/dot-gitattributes", "* text=auto\n"),
            ],
        );
        let gh = Gh::new(
            fake_gh(&dir, r#"{"description":"A garden","default_branch":"main","archived":false,"enabled":true,"workflows":[]}"#, "", 0).to_string_lossy(),
        );
        let cache = Cache::with_remote(
            dir.join("cache"),
            gh.clone(),
            format!("file://{}", remotes.display()),
        );
        let mut grounds = grounds(&[("garden", None)]);
        grounds.drift = drift;
        walk(&grounds, &gh, &cache, false).unwrap()
    }

    fn shared(path: &str, compare: Compare) -> Shared {
        Shared {
            path: path.into(),
            compare,
        }
    }

    fn base() -> Option<Baseline> {
        Some(Baseline {
            owner: "o".into(),
            repo: "base".into(),
            path: "templates".into(),
        })
    }

    #[test]
    fn a_walk_compares_shared_files_with_the_baseline() {
        let report = walk_shared(
            "walk-shared",
            Drift {
                baseline: base(),
                shared: vec![
                    shared(".editorconfig", Compare::Bytes),
                    shared("AGENTS.md", Compare::Sections),
                    shared(".gitattributes", Compare::Bytes),
                ],
                ..Drift::default()
            },
        );
        let [garden] = report.repos.as_slice() else {
            panic!("one repository: {report:?}");
        };
        assert_eq!(garden.errors, Vec::<String>::new());
        let shared: Vec<(&str, &str, SharedState, &[String])> = garden
            .findings
            .iter()
            .filter_map(|finding| match finding {
                Finding::SharedFile {
                    path,
                    baseline,
                    state,
                    sections,
                    ..
                } => Some((
                    path.as_str(),
                    baseline.as_str(),
                    *state,
                    sections.as_slice(),
                )),
                _ => None,
            })
            .collect();
        assert_eq!(
            shared,
            [
                (
                    ".editorconfig",
                    "o/base:templates/dot-editorconfig",
                    SharedState::Differs,
                    &[][..]
                ),
                (
                    "AGENTS.md",
                    "o/base:templates/AGENTS.md",
                    SharedState::MissingSections,
                    &["Two".to_string()][..]
                ),
                (
                    ".gitattributes",
                    "o/base:templates/dot-gitattributes",
                    SharedState::Missing,
                    &[][..]
                ),
            ]
        );
    }

    #[test]
    fn a_shared_file_the_baseline_lacks_is_an_error_in_every_report() {
        let report = walk_shared(
            "walk-shared-missing",
            Drift {
                baseline: base(),
                shared: vec![shared(".gitignore", Compare::Bytes)],
                ..Drift::default()
            },
        );
        let [garden] = report.repos.as_slice() else {
            panic!("one repository: {report:?}");
        };
        assert_eq!(
            garden.errors,
            [
                "The baseline o/base has no templates/dot-gitignore to compare .gitignore with: \
              fix the grounds file's `drift`, or add the file to the baseline."
            ]
        );
        assert_eq!(report.exit_status(), 1);
    }

    #[test]
    fn a_walk_reports_merged_branches() {
        let dir = temp_dir("walk-merged");
        let remotes = dir.join("remotes");
        remote(
            &remotes,
            "o",
            "garden",
            &["README.md", "LICENSE", "SECURITY.md"],
        );
        let work = remotes.join("work/garden");
        git(&work, &["switch", "--quiet", "-c", "chore/9-landed"]);
        git(
            &work,
            &["commit", "--quiet", "--allow-empty", "-m", "chore: landed"],
        );
        git(&work, &["switch", "--quiet", "main"]);
        git(
            &work,
            &[
                "merge",
                "--quiet",
                "--no-ff",
                "-m",
                "Merge",
                "chore/9-landed",
            ],
        );
        let bare = remotes.join("o/garden.git");
        git(
            &bare,
            &[
                "fetch",
                "--quiet",
                "../../work/garden",
                "+refs/heads/*:refs/heads/*",
            ],
        );
        let fake = dir.join("fake");
        std::fs::create_dir_all(&fake).unwrap();
        let gh = Gh::new(
            fake_gh(&fake, r#"{"description":"A garden","default_branch":"main","archived":false,"enabled":true,"workflows":[]}"#, "", 0).to_string_lossy(),
        );
        std::fs::write(fake.join("stdout.api---paginate"), "main\n").unwrap();
        std::fs::write(fake.join("stdout.pr-list"), "[]").unwrap();
        let cache = Cache::with_remote(
            dir.join("cache"),
            gh.clone(),
            format!("file://{}", remotes.display()),
        );
        let report = walk(&grounds(&[("garden", None)]), &gh, &cache, false).unwrap();
        let [garden] = report.repos.as_slice() else {
            panic!("one repository: {report:?}");
        };
        assert_eq!(garden.errors, Vec::<String>::new());
        let merged: Vec<(&str, &str)> = garden
            .findings
            .iter()
            .filter_map(|finding| match finding {
                Finding::MergedBranch {
                    branch,
                    last_commit,
                } => Some((branch.as_str(), last_commit.subject.as_str())),
                _ => None,
            })
            .collect();
        assert_eq!(merged, [("chore/9-landed", "chore: landed")]);
    }

    #[test]
    fn a_repository_that_cant_be_read_is_an_error_and_the_walk_goes_on() {
        let dir = temp_dir("walk-missing");
        let gh = Gh::new(fake_gh(&dir, "", "gh: Not Found (HTTP 404)", 1).to_string_lossy());
        let cache = Cache::new(dir.join("cache"), gh.clone());
        let report = walk(
            &grounds(&[("gone", None), ("also-gone", None)]),
            &gh,
            &cache,
            false,
        )
        .unwrap();
        assert_eq!(report.repos.len(), 2);
        for repo in &report.repos {
            assert_eq!(repo.findings, []);
            assert_eq!(repo.errors.len(), 1, "{repo:?}");
            assert!(repo.errors[0].contains("found nothing"), "{repo:?}");
        }
        assert_eq!(report.exit_status(), 1);
    }

    #[test]
    fn missing_credentials_stop_the_walk() {
        let dir = temp_dir("walk-unauthenticated");
        let gh = Gh::new(
            fake_gh(
                &dir,
                "",
                "To get started with GitHub CLI, please run:  gh auth login",
                4,
            )
            .to_string_lossy(),
        );
        let cache = Cache::new(dir.join("cache"), gh.clone());
        assert!(matches!(
            walk(&grounds(&[("garden", None)]), &gh, &cache, false),
            Err(Error::Gh(gh::Error::NotAuthenticated { .. }))
        ));
    }

    #[test]
    fn a_bad_leavings_pattern_stops_the_walk_before_any_repository_is_read() {
        let dir = temp_dir("walk-bad-pattern");
        // A gh that can't run proves nothing was read.
        let gh = Gh::new(dir.join("no-gh").to_string_lossy());
        let cache = Cache::new(dir.join("cache"), gh.clone());
        let mut grounds = grounds(&[("garden", None)]);
        grounds.leavings.patterns.push("[z-a]".into());
        assert!(matches!(
            walk(&grounds, &gh, &cache, false),
            Err(Error::Leavings(leavings::Error::BadPattern { .. }))
        ));
    }

    #[test]
    fn documents_are_read_from_the_default_branch() {
        let dir = temp_dir("walk-documents");
        let remotes = dir.join("remotes");
        let model = "---\nreviewed: 2020-01-01\n---\n\n# Threat model\n";
        let design = "---\nstatus: planned\ndecisions: []\nspecs: []\n---\n\n# Sync\n\n> **Target design, not built:** #5.\n";
        remote_with(
            &remotes,
            "o",
            "garden",
            &[("docs/threat-model.md", model), ("docs/design.md", design)],
        );
        // Another branch, which the walk doesn't read, reviews the model later.
        let work = remotes.join("work").join("garden");
        git(&work, &["switch", "--quiet", "-c", "later"]);
        std::fs::write(
            work.join("docs/threat-model.md"),
            model.replace("2020-01-01", "2099-01-01"),
        )
        .unwrap();
        git(&work, &["commit", "--quiet", "-am", "docs: review"]);
        git(
            &work,
            &[
                "push",
                "--quiet",
                remotes.join("o/garden.git").to_str().unwrap(),
                "later",
            ],
        );
        // The fake answers every request alike: the issue is closed.
        let gh = Gh::new(
            fake_gh(&dir, r#"{"description":"A garden","default_branch":"main","archived":false,"enabled":true,"workflows":[],"state":"closed"}"#, "", 0).to_string_lossy(),
        );
        let cache = Cache::with_remote(
            dir.join("cache"),
            gh.clone(),
            format!("file://{}", remotes.display()),
        );
        let report = walk(&grounds(&[("garden", None)]), &gh, &cache, false).unwrap();
        let [garden] = report.repos.as_slice() else {
            panic!("one repository: {report:?}");
        };
        assert_eq!(garden.errors, Vec::<String>::new());
        assert_eq!(
            garden.overdue_reviews,
            [crate::report::OverdueReview {
                path: "docs/threat-model.md".into(),
                threat: None,
                date: "2020-01-01".into()
            }]
        );
        assert_eq!(
            garden.stale_markers,
            [crate::report::StaleMarker {
                path: "docs/design.md".into(),
                line: 9,
                issue: "o/garden#5".into(),
                state: crate::report::MarkerState::Closed
            }]
        );
        assert_eq!(garden.release_evidence, []);
        assert_eq!(report.exit_status(), 0);
    }
}
