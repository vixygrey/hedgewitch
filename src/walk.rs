//! `walk` (#7): visits every repository in the grounds file and reports its leavings (#4),
//! drift (#6), overgrowth (#5, #35, #36), slow roots (#22), and bare soil (#23), touching nothing
//! (decisions/walk-report.md).

use std::fmt;

use crate::bare_soil;
use crate::cache::{self, Cache};
use crate::dates;
use crate::drift;
use crate::flake_inputs;
use crate::gh::{self, Gh};
use crate::github;
use crate::grounds::{Grounds, Repo};
use crate::leavings;
use crate::npm;
use crate::overgrowth;
use crate::report::{RepoReport, Report, Settings};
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
    let mut report = Report::new(&grounds.owner, settings);
    for repo in &grounds.repos {
        report
            .repos
            .push(walk_repo(grounds, repo, gh, cache, build)?);
    }
    Ok(report)
}

/// Walks one repository. Errors that would stop every repository's walk are returned;
/// any other is recorded in the repository's report, and the checks that don't depend on
/// what failed still run.
fn walk_repo(
    grounds: &Grounds,
    repo: &Repo,
    gh: &Gh,
    cache: &Cache,
    build: bool,
) -> Result<RepoReport, Error> {
    let owner = &grounds.owner;
    let mut report = RepoReport {
        name: repo.name.clone(),
        findings: Vec::new(),
        errors: Vec::new(),
        notes: Vec::new(),
    };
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
    report.findings.extend(drift::check(
        repo,
        &grounds.drift,
        github.description.as_deref(),
        &files,
    ));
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
    Ok(report)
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
    use crate::grounds::{Drift, Leavings, Overgrowth, SlowRoots};
    use crate::report::{DriftKind, Finding, Missing};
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
        let work = remotes.join("work").join(repo);
        std::fs::create_dir_all(&work).unwrap();
        git(&work, &["init", "--quiet", "--initial-branch=main"]);
        for path in paths {
            let file = work.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "x").unwrap();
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
}
