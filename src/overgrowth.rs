//! Overgrowth (#5): Cargo dependencies that are behind their newest releases, or that no
//! Rust file names (decisions/cargo-overgrowth.md).
//!
//! Each directory with a committed `Cargo.lock` and a `Cargo.toml` beside it is a project.
//! Cargo runs in a temporary checkout, from the cache directory with `--manifest-path`, so
//! a repository's toolchain file and Cargo configuration don't apply.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;

use crate::cache::{self, Cache};
use crate::report::{DependencyKind, Ecosystem, Finding};

/// Why a repository's Cargo projects couldn't be checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `cargo` isn't installed, or isn't on `PATH`.
    NoCargo,
    /// A `cargo` command failed.
    Cargo { command: String, detail: String },
    /// The checkout couldn't be made or read.
    Checkout(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoCargo => write!(
                f,
                "Could not run `cargo`: it isn't installed or isn't on PATH, so this \
                 repository's Cargo projects weren't checked for overgrowth. Install Rust \
                 from https://rustup.rs."
            ),
            Error::Cargo { command, detail } => write!(f, "`{command}` failed: {detail}"),
            Error::Checkout(detail) => write!(f, "Couldn't check out the repository: {detail}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<cache::Error> for Error {
    fn from(error: cache::Error) -> Self {
        Error::Checkout(error.to_string())
    }
}

/// What overgrowth found in one repository's Cargo projects.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub findings: Vec<Finding>,
    pub notes: Vec<String>,
    /// Why a project couldn't be built with `--build`; its static scan's findings stand.
    pub errors: Vec<String>,
}

/// The overgrowth findings and notes for the clone at `clone`, whose default branch has
/// `files`. With `build`, a directory for build output, each project is compiled to find
/// unused crates (decisions/cargo-overgrowth.md).
pub fn check(
    cache: &Cache,
    clone: &Path,
    files: &[String],
    build: Option<&Path>,
) -> Result<Found, Error> {
    let mut found = Found {
        notes: unchecked(files),
        ..Found::default()
    };
    let projects = projects(files);
    if projects.is_empty() {
        return Ok(found);
    }
    let checked = cache.with_checkout(clone, |checkout| -> Result<(), Error> {
        let checkout = checkout
            .canonicalize()
            .map_err(|error| Error::Checkout(error.to_string()))?;
        for project in &projects {
            let target =
                build.map(|dir| dir.join(if project.is_empty() { "_root" } else { project }));
            let one = check_project(cache.root(), &checkout, project, files, target.as_deref())?;
            found.findings.extend(one.findings);
            found.notes.extend(one.notes);
            found.errors.extend(one.errors);
        }
        Ok(())
    })?;
    checked?;
    Ok(found)
}

/// The directories, from the repository's root, holding a `Cargo.lock` and a `Cargo.toml`;
/// the root is `""`.
fn projects(files: &[String]) -> Vec<String> {
    let set: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    files
        .iter()
        .filter_map(|path| path.strip_suffix("Cargo.lock"))
        .filter(|dir| dir.is_empty() || dir.ends_with('/'))
        .filter(|dir| set.contains(format!("{dir}Cargo.toml").as_str()))
        .map(|dir| dir.trim_end_matches('/').to_string())
        .collect()
}

/// A note on Cargo manifests with no lockfile beside or above them, which aren't checked.
fn unchecked(files: &[String]) -> Vec<String> {
    let locked: Vec<&str> = files
        .iter()
        .filter_map(|path| path.strip_suffix("Cargo.lock"))
        .filter(|dir| dir.is_empty() || dir.ends_with('/'))
        .collect();
    let unlocked: Vec<&str> = files
        .iter()
        .filter(|path| file_name(path) == "Cargo.toml")
        .filter(|path| {
            let dir = &path[..path.len() - "Cargo.toml".len()];
            !locked.iter().any(|lock| dir.starts_with(lock))
        })
        .map(String::as_str)
        .collect();
    let mut notes = Vec::new();
    if !unlocked.is_empty() {
        notes.push(format!(
            "Overgrowth: not checked, with no Cargo.lock beside or above them: {}.",
            unlocked.join(", ")
        ));
    }
    notes
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Checks the project in `project` of the checkout at `checkout`, running Cargo from `cwd`,
/// and compiling it into `target` when that is given.
fn check_project(
    cwd: &Path,
    checkout: &Path,
    project: &str,
    files: &[String],
    target: Option<&Path>,
) -> Result<Found, Error> {
    let manifest = checkout.join(project).join("Cargo.toml");
    let shown = if project.is_empty() { "." } else { project };
    let metadata: Metadata = serde_json::from_str(&cargo(
        cwd,
        &["metadata", "--no-deps", "--format-version", "1"],
        &manifest,
        true,
    )?)
    .map_err(|error| Error::Cargo {
        command: "cargo metadata".into(),
        detail: format!("its output wasn't the expected shape: {error}"),
    })?;
    let updates = parse_update(&cargo(
        cwd,
        &["update", "--dry-run", "--verbose"],
        &manifest,
        false,
    )?);

    let direct: BTreeSet<&str> = metadata
        .packages
        .iter()
        .flat_map(|package| &package.dependencies)
        .filter(|dep| {
            dep.source
                .as_deref()
                .is_some_and(|s| s.starts_with("registry+"))
        })
        .map(|dep| dep.name.as_str())
        .collect();
    let mut findings = Vec::new();
    let mut indirect = 0;
    for update in &updates {
        if direct.contains(update.name.as_str()) {
            findings.push(Finding::Outdated {
                ecosystem: Ecosystem::Cargo,
                project: shown.to_string(),
                dependency: update.name.clone(),
                current: update.current.clone(),
                update: update.update.clone(),
                newest: update.newest.clone(),
            });
        } else if update.update.is_some() {
            indirect += 1;
        }
    }
    let mut errors = Vec::new();
    let statically = unused(checkout, &metadata, files, shown)?;
    match target {
        None => findings.extend(statically),
        Some(target) => match compiler_unused(cwd, &manifest, target, shown) {
            Ok(found) => findings.extend(found),
            Err(Error::NoCargo) => return Err(Error::NoCargo),
            Err(error) => {
                errors.push(format!(
                    "{} couldn't be built to find unused crates, so the static scan's findings \
                     stand: {error}",
                    if project.is_empty() {
                        "The project"
                    } else {
                        project
                    }
                ));
                findings.extend(statically);
            }
        },
    }
    let mut notes = Vec::new();
    if indirect > 0 {
        let place = if project.is_empty() {
            String::new()
        } else {
            format!("in {project}, ")
        };
        notes.push(format!(
            "Overgrowth: {place}`cargo update` would also update {indirect} indirect {}.",
            if indirect == 1 {
                "dependency"
            } else {
                "dependencies"
            }
        ));
    }
    Ok(Found {
        findings,
        notes,
        errors,
    })
}

/// Runs `cargo <args> --manifest-path <manifest>` from `cwd`, returning stdout when
/// `stdout` is set and stderr otherwise, where Cargo writes its progress.
fn cargo(cwd: &Path, args: &[&str], manifest: &Path, stdout: bool) -> Result<String, Error> {
    cargo_with(cwd, args, manifest, stdout, &[])
}

/// [`cargo`], with `env` added.
fn cargo_with(
    cwd: &Path,
    args: &[&str],
    manifest: &Path,
    stdout: bool,
    env: &[(&str, &str)],
) -> Result<String, Error> {
    cargo_both(cwd, args, manifest, env).map(|(out, err)| if stdout { out } else { err })
}

/// Runs `cargo <args> --manifest-path <manifest>` from `cwd` with `env` added, returning
/// what it printed on stdout and on stderr.
fn cargo_both(
    cwd: &Path,
    args: &[&str],
    manifest: &Path,
    env: &[(&str, &str)],
) -> Result<(String, String), Error> {
    let command = format!("cargo {}", args.join(" "));
    let output = Command::new("cargo")
        .current_dir(cwd)
        .envs(env.iter().copied())
        .args(args)
        .args(["--color", "never", "--manifest-path"])
        .arg(manifest)
        .output()
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => Error::NoCargo,
            _ => Error::Cargo {
                command: command.clone(),
                detail: error.to_string(),
            },
        })?;
    if !output.status.success() {
        // Cargo's `error:` lines say what went wrong; its other lines are progress.
        let stderr = String::from_utf8_lossy(&output.stderr);
        let errors: Vec<&str> = stderr
            .lines()
            .filter(|line| line.starts_with("error"))
            .collect();
        let detail = if errors.is_empty() {
            stderr.trim().to_string()
        } else {
            errors.join(" ")
        };
        return Err(Error::Cargo { command, detail });
    }
    Ok((
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    ))
}

/// The direct dependencies no unit of their package uses, by the compiler's
/// `unused_crate_dependencies` lint, building into `target` (decisions/cargo-overgrowth.md).
fn compiler_unused(
    cwd: &Path,
    manifest: &Path,
    target: &Path,
    project: &str,
) -> Result<Vec<Finding>, Error> {
    let target = target.to_string_lossy();
    let (messages, warnings) = cargo_both(
        cwd,
        &[
            "check",
            "--workspace",
            "--all-targets",
            "--locked",
            "--message-format=json",
            "--target-dir",
            &target,
        ],
        manifest,
        &[("CARGO_ENCODED_RUSTFLAGS", "-Wunused-crate-dependencies")],
    )?;
    // The full metadata resolves every platform's dependencies, so it may download crates
    // the build didn't need, such as another platform's; it runs nothing.
    let resolved: Resolved = serde_json::from_str(&cargo(
        cwd,
        &["metadata", "--format-version", "1", "--locked"],
        manifest,
        true,
    )?)
    .map_err(|error| Error::Cargo {
        command: "cargo metadata".into(),
        detail: format!("its output wasn't the expected shape: {error}"),
    })?;
    // Each Cargo gives one of the two: rustc's per-unit reports, or its own lint.
    let mut findings = judge(&messages, &resolved, project);
    for finding in cargo_lint(&warnings, &resolved, project)? {
        if !findings.contains(&finding) {
            findings.push(finding);
        }
    }
    Ok(findings)
}

/// The unused dependencies Cargo's own `unused_dependencies` lint reported in `warnings`,
/// its stderr: `warning: unused dependency `<key>`` and then ` --> <manifest>:<line>:<col>`,
/// the manifest's path from the workspace's root.
fn cargo_lint(warnings: &str, resolved: &Resolved, project: &str) -> Result<Vec<Finding>, Error> {
    let mut findings = Vec::new();
    let mut lines = warnings.lines();
    while let Some(line) = lines.next() {
        let Some(key) = line
            .strip_prefix("warning: unused dependency `")
            .and_then(|rest| rest.strip_suffix('`'))
        else {
            continue;
        };
        let Some(location) = lines.next().and_then(|l| l.trim().strip_prefix("--> ")) else {
            continue;
        };
        let mut parts = location.rsplitn(3, ':');
        let (Some(_column), Some(line_number), Some(path)) =
            (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let Ok(line_number) = line_number.parse::<usize>() else {
            continue;
        };
        let manifest = resolved.workspace_root.join(path);
        let Some(member) = resolved
            .packages
            .iter()
            .find(|p| resolved.workspace_members.contains(&p.id) && p.manifest_path == manifest)
        else {
            continue;
        };
        let text = std::fs::read_to_string(&manifest)
            .map_err(|error| Error::Checkout(format!("reading {}: {error}", manifest.display())))?;
        findings.push(Finding::PossiblyUnused {
            ecosystem: Ecosystem::Cargo,
            project: project.to_string(),
            package: member.name.clone(),
            dependency: key.to_string(),
            dependency_kind: table_kind(&text, line_number),
            method: crate::report::UnusedMethod::Compiler,
        });
    }
    Ok(findings)
}

/// The kind of dependency table that line `line` (from 1) of the manifest `text` is in.
fn table_kind(text: &str, line: usize) -> DependencyKind {
    let header = text
        .lines()
        .take(line.saturating_sub(1))
        .filter(|l| l.trim_start().starts_with('['))
        .last()
        .unwrap_or_default();
    if header.contains("dev-dependencies") {
        DependencyKind::Dev
    } else if header.contains("build-dependencies") {
        DependencyKind::Build
    } else {
        DependencyKind::Normal
    }
}

/// `cargo metadata` with the dependency graph resolved.
#[derive(Deserialize)]
struct Resolved {
    packages: Vec<ResolvedPackage>,
    workspace_members: Vec<String>,
    workspace_root: PathBuf,
    resolve: Resolve,
}

#[derive(Deserialize)]
struct ResolvedPackage {
    id: String,
    name: String,
    manifest_path: PathBuf,
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
struct Resolve {
    nodes: Vec<Node>,
}

#[derive(Deserialize)]
struct Node {
    id: String,
    deps: Vec<NodeDep>,
}

#[derive(Deserialize)]
struct NodeDep {
    /// The crate's name as rustc sees it: its library name, after any rename.
    name: String,
    pkg: String,
    dep_kinds: Vec<DepKind>,
}

#[derive(Deserialize)]
struct DepKind {
    kind: Option<String>,
}

/// One target of a package, as Cargo's messages name it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Target {
    package: String,
    name: String,
    kind: String,
}

/// The unused direct dependencies of the workspace's packages, from `cargo check`'s JSON
/// `messages`: a dependency is unused when every unit of its package that receives it
/// flags it, and isn't judged when no unit received it.
fn judge(messages: &str, resolved: &Resolved, project: &str) -> Vec<Finding> {
    #[derive(Deserialize)]
    struct Message {
        reason: String,
        package_id: Option<String>,
        target: Option<MessageTarget>,
        profile: Option<Profile>,
        message: Option<Diagnostic>,
    }
    #[derive(Deserialize)]
    struct MessageTarget {
        name: String,
        kind: Vec<String>,
    }
    #[derive(Deserialize)]
    struct Profile {
        test: bool,
    }
    #[derive(Deserialize)]
    struct Diagnostic {
        message: String,
        code: Option<Code>,
    }
    #[derive(Deserialize)]
    struct Code {
        code: String,
    }

    // Each target's compiled units, as whether each is a test build.
    let mut units: BTreeMap<Target, Vec<bool>> = BTreeMap::new();
    // How many units of each target flagged each crate.
    let mut flagged: BTreeMap<(Target, String), usize> = BTreeMap::new();
    for line in messages.lines() {
        let Ok(message) = serde_json::from_str::<Message>(line) else {
            continue;
        };
        let (Some(package), Some(target)) = (message.package_id, message.target) else {
            continue;
        };
        let target = Target {
            package,
            name: target.name,
            kind: target.kind.first().cloned().unwrap_or_default(),
        };
        match message.reason.as_str() {
            "compiler-artifact" => units
                .entry(target)
                .or_default()
                .push(message.profile.is_some_and(|p| p.test)),
            "compiler-message" => {
                let Some(diagnostic) = message.message else {
                    continue;
                };
                if diagnostic
                    .code
                    .is_some_and(|c| c.code == "unused_crate_dependencies")
                    && let Some(name) = diagnostic.message.split('`').nth(1)
                {
                    *flagged.entry((target, name.to_string())).or_default() += 1;
                }
            }
            _ => {}
        }
    }

    let packages: BTreeMap<&str, &ResolvedPackage> = resolved
        .packages
        .iter()
        .map(|p| (p.id.as_str(), p))
        .collect();
    let mut findings = Vec::new();
    for node in &resolved.resolve.nodes {
        if !resolved.workspace_members.contains(&node.id) {
            continue;
        }
        let Some(member) = packages.get(node.id.as_str()) else {
            continue;
        };
        for dep in &node.deps {
            let kinds: Vec<Option<&str>> =
                dep.dep_kinds.iter().map(|k| k.kind.as_deref()).collect();
            let kind = if kinds.contains(&None) {
                DependencyKind::Normal
            } else if kinds.contains(&Some("dev")) {
                DependencyKind::Dev
            } else {
                DependencyKind::Build
            };
            let mut received = 0;
            let mut unused_everywhere = true;
            for (target, tests) in units.iter().filter(|(t, _)| t.package == node.id) {
                let build_script = target.kind == "custom-build";
                let in_scope = match kind {
                    DependencyKind::Normal | DependencyKind::Optional => {
                        if build_script {
                            0
                        } else {
                            tests.len()
                        }
                    }
                    DependencyKind::Dev if build_script => 0,
                    DependencyKind::Dev
                        if matches!(target.kind.as_str(), "test" | "bench" | "example") =>
                    {
                        tests.len()
                    }
                    DependencyKind::Dev => tests.iter().filter(|t| **t).count(),
                    DependencyKind::Build => {
                        if build_script {
                            tests.len()
                        } else {
                            0
                        }
                    }
                };
                if in_scope == 0 {
                    continue;
                }
                received += in_scope;
                let times = flagged
                    .get(&(target.clone(), dep.name.clone()))
                    .copied()
                    .unwrap_or(0);
                if times < in_scope {
                    unused_everywhere = false;
                }
            }
            if received == 0 || !unused_everywhere {
                continue;
            }
            // Name it as the member's Cargo.toml does: its rename, or its package's name.
            let package_name = packages
                .get(dep.pkg.as_str())
                .map_or(dep.name.as_str(), |p| p.name.as_str());
            let written = member
                .dependencies
                .iter()
                .find(|d| d.rename.as_deref() == Some(dep.name.as_str()))
                .and_then(|d| d.rename.clone())
                .unwrap_or_else(|| package_name.to_string());
            findings.push(Finding::PossiblyUnused {
                ecosystem: Ecosystem::Cargo,
                project: project.to_string(),
                package: member.name.clone(),
                dependency: written,
                dependency_kind: kind,
                method: crate::report::UnusedMethod::Compiler,
            });
        }
    }
    findings
}

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    manifest_path: PathBuf,
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
struct Dependency {
    name: String,
    rename: Option<String>,
    kind: Option<String>,
    source: Option<String>,
}

/// One line of `cargo update --dry-run --verbose` about a crate that is behind.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Update {
    name: String,
    current: String,
    /// The version `cargo update` would move it to.
    update: Option<String>,
    /// The newest release, when newer than `update` would reach.
    newest: Option<String>,
}

/// The crates `cargo update --dry-run --verbose` says are behind, from lines such as
/// `Updating serde v1.0.1 -> v1.0.2 (available: v2.0.0)` and
/// `Unchanged sha2 v0.10.9 (available: v0.11.3)`.
fn parse_update(text: &str) -> Vec<Update> {
    let version = |word: &str| word.strip_prefix('v').unwrap_or(word).to_string();
    let available = |rest: &[&str]| -> Option<String> {
        match rest {
            ["(available:", newest] => newest.strip_suffix(')').map(version),
            _ => None,
        }
    };
    text.lines()
        .filter_map(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            match words.as_slice() {
                ["Updating", name, old, "->", new, rest @ ..] if old.starts_with('v') => {
                    Some(Update {
                        name: (*name).to_string(),
                        current: version(old),
                        update: Some(version(new)),
                        newest: available(rest),
                    })
                }
                ["Unchanged", name, current, rest @ ..] => available(rest).map(|newest| Update {
                    name: (*name).to_string(),
                    current: version(current),
                    update: None,
                    newest: Some(newest),
                }),
                _ => None,
            }
        })
        .collect()
}

/// The possibly unused direct dependencies of each package: those whose name, as Rust
/// writes it, appears as a whole word in none of the package's `.rs` files.
fn unused(
    checkout: &Path,
    metadata: &Metadata,
    files: &[String],
    project: &str,
) -> Result<Vec<Finding>, Error> {
    // Each package's directory, from the repository's root, with a trailing `/`.
    let dirs: Vec<(String, &Package)> = metadata
        .packages
        .iter()
        .filter_map(|package| {
            let dir = package
                .manifest_path
                .parent()?
                .strip_prefix(checkout)
                .ok()?;
            let dir = dir.to_string_lossy();
            Some((
                if dir.is_empty() {
                    String::new()
                } else {
                    format!("{dir}/")
                },
                package,
            ))
        })
        .collect();
    // Each `.rs` file belongs to the deepest package directory holding it.
    let mut sources: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for file in files.iter().filter(|f| f.ends_with(".rs")) {
        if let Some((dir, _)) = dirs
            .iter()
            .filter(|(dir, _)| file.starts_with(dir.as_str()))
            .max_by_key(|(dir, _)| dir.len())
        {
            sources.entry(dir.as_str()).or_default().push(file);
        }
    }
    let mut findings = Vec::new();
    for (dir, package) in &dirs {
        let mut text = String::new();
        for file in sources.get(dir.as_str()).into_iter().flatten() {
            let bytes = std::fs::read(checkout.join(file))
                .map_err(|error| Error::Checkout(format!("reading {file}: {error}")))?;
            text.push_str(&String::from_utf8_lossy(&bytes));
            text.push('\n');
        }
        for dep in &package.dependencies {
            let written = dep.rename.as_deref().unwrap_or(&dep.name);
            let ident = written.replace('-', "_");
            if !names(&text, &ident) {
                findings.push(Finding::PossiblyUnused {
                    ecosystem: Ecosystem::Cargo,
                    project: project.to_string(),
                    package: package.name.clone(),
                    dependency: written.to_string(),
                    dependency_kind: match dep.kind.as_deref() {
                        Some("dev") => DependencyKind::Dev,
                        Some("build") => DependencyKind::Build,
                        _ => DependencyKind::Normal,
                    },
                    method: crate::report::UnusedMethod::StaticScan,
                });
            }
        }
    }
    Ok(findings)
}

/// Whether `ident` appears in `text` as a whole word.
fn names(text: &str, ident: &str) -> bool {
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(ident).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + ident.len()..].chars().next();
        !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|p| (*p).to_string()).collect()
    }

    #[test]
    fn each_lockfile_with_a_manifest_is_a_project() {
        let files = strings(&[
            "Cargo.toml",
            "Cargo.lock",
            "crates/a/Cargo.toml",
            "runtime/Cargo.toml",
            "runtime/Cargo.lock",
            "orphan/Cargo.lock",
            "notCargo.lock",
        ]);
        assert_eq!(projects(&files), ["", "runtime"]);
    }

    #[test]
    fn manifests_without_a_lockfile_are_noted() {
        let files = strings(&[
            "Cargo.toml",
            "Cargo.lock",
            "crates/a/Cargo.toml",
            "templates/rust/Cargo.toml",
            "templates/web/package.json",
        ]);
        assert_eq!(
            unchecked(&files),
            Vec::<String>::new(),
            "the root lockfile covers every manifest below it, and package.json is npm's"
        );
        let without_root_lock: Vec<String> = files
            .iter()
            .filter(|f| *f != "Cargo.lock")
            .cloned()
            .collect();
        assert_eq!(
            unchecked(&without_root_lock),
            [
                "Overgrowth: not checked, with no Cargo.lock beside or above them: Cargo.toml, \
              crates/a/Cargo.toml, templates/rust/Cargo.toml."
            ]
        );
    }

    #[test]
    fn cargo_update_lines_are_read() {
        let text = "    Updating crates.io index
     Locking 11 packages to latest Rust 1.88 compatible versions
   Unchanged argon2 v0.5.3 (available: v0.6.0)
    Updating autocfg v1.5.1 -> v1.5.2
    Updating rand v0.9.5 -> v0.10.5 (available: v0.11.0)
      Adding chacha20 v0.10.2
    Removing getrandom v0.3.4
   Unchanged serde v1.0.228
note: to see how you depend on a package, run `cargo tree --invert <dep>@<ver>`
";
        assert_eq!(
            parse_update(text),
            [
                Update {
                    name: "argon2".into(),
                    current: "0.5.3".into(),
                    update: None,
                    newest: Some("0.6.0".into())
                },
                Update {
                    name: "autocfg".into(),
                    current: "1.5.1".into(),
                    update: Some("1.5.2".into()),
                    newest: None
                },
                Update {
                    name: "rand".into(),
                    current: "0.9.5".into(),
                    update: Some("0.10.5".into()),
                    newest: Some("0.11.0".into())
                },
            ]
        );
    }

    /// The workspace both Cargo tests describe: `outer`, with a binary and an integration
    /// test, depending on `inner` (unused), `used` (used by the binary), and, for its
    /// tests, `tested` (used by the integration test) and `extra` (unused).
    fn resolved() -> Resolved {
        let id = |name: &str| format!("path+file:///w/{name}#0.1.0");
        let dep = |name: &str, kind: Option<&str>| NodeDep {
            name: name.into(),
            pkg: id(name),
            dep_kinds: vec![DepKind {
                kind: kind.map(str::to_string),
            }],
        };
        let package = |name: &str| ResolvedPackage {
            id: id(name),
            name: name.into(),
            manifest_path: PathBuf::from(format!("/w/{name}/Cargo.toml")),
            dependencies: vec![],
        };
        Resolved {
            packages: ["outer", "inner", "used", "tested", "extra"]
                .map(package)
                .into(),
            workspace_members: vec![id("outer")],
            workspace_root: PathBuf::from("/w"),
            resolve: Resolve {
                nodes: vec![Node {
                    id: id("outer"),
                    deps: vec![
                        dep("inner", None),
                        dep("used", None),
                        dep("tested", Some("dev")),
                        dep("extra", Some("dev")),
                    ],
                }],
            },
        }
    }

    #[test]
    fn rustcs_reports_count_a_crate_unused_only_where_every_unit_that_receives_it_agrees() {
        // What cargo 1.97 printed for that workspace, one line per message, trimmed.
        let artifact = |target: &str, kind: &str, test: bool| {
            format!(
                r#"{{"reason":"compiler-artifact","package_id":"path+file:///w/outer#0.1.0","target":{{"name":"{target}","kind":["{kind}"]}},"profile":{{"test":{test}}}}}"#
            )
        };
        let unused = |target: &str, kind: &str, krate: &str| {
            format!(
                r#"{{"reason":"compiler-message","package_id":"path+file:///w/outer#0.1.0","target":{{"name":"{target}","kind":["{kind}"]}},"message":{{"message":"extern crate `{krate}` is unused in crate `{target}`","code":{{"code":"unused_crate_dependencies"}}}}}}"#
            )
        };
        let messages = [
            unused("outer", "bin", "inner"),
            unused("outer", "bin", "inner"),
            unused("outer", "bin", "tested"),
            unused("outer", "bin", "extra"),
            artifact("outer", "bin", false),
            artifact("outer", "bin", true),
            unused("t", "test", "inner"),
            unused("t", "test", "used"),
            unused("t", "test", "extra"),
            artifact("t", "test", true),
        ]
        .join("\n");
        let found: Vec<(String, DependencyKind)> = judge(&messages, &resolved(), ".")
            .into_iter()
            .map(|f| match f {
                Finding::PossiblyUnused {
                    dependency,
                    dependency_kind,
                    ..
                } => (dependency, dependency_kind),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            found,
            [
                ("inner".to_string(), DependencyKind::Normal),
                ("extra".to_string(), DependencyKind::Dev),
            ],
            "used is used by the binary, and tested by the integration test"
        );
    }

    #[test]
    fn cargos_own_lint_is_read_from_its_warnings() {
        let dir = crate::gh::tests::temp_dir("overgrowth-cargo-lint");
        std::fs::create_dir_all(dir.join("tested")).unwrap();
        std::fs::write(
            dir.join("tested/Cargo.toml"),
            "[package]\nname = \"tested\"\n\n[dependencies]\nserde = \"1\"\n\n[build-dependencies]\nusedtoo = { package = \"used\", path = \"../used\" }\n",
        )
        .unwrap();
        let mut resolved = resolved();
        resolved.workspace_root = dir.clone();
        let tested = resolved
            .packages
            .iter_mut()
            .find(|p| p.name == "tested")
            .unwrap();
        tested.manifest_path = dir.join("tested/Cargo.toml");
        let tested_id = tested.id.clone();
        resolved.workspace_members.push(tested_id);
        // What cargo 1.100.1 printed on stderr, with its progress lines.
        let warnings = "    Checking tested v0.1.0 (/w/tested)\n\
            warning: unused dependency `usedtoo`\n \
            --> tested/Cargo.toml:8:1\n  |\n\
            8 | usedtoo = { package = \"used\", path = \"../used\" }\n  |\n\
            warning: `tested` (manifest) generated 1 warning\n\
            warning: unused dependency `ghost`\n --> elsewhere/Cargo.toml:3:1\n";
        assert_eq!(
            cargo_lint(warnings, &resolved, "."),
            Ok(vec![Finding::PossiblyUnused {
                ecosystem: Ecosystem::Cargo,
                project: ".".into(),
                package: "tested".into(),
                dependency: "usedtoo".into(),
                dependency_kind: DependencyKind::Build,
                method: crate::report::UnusedMethod::Compiler,
            }]),
            "a manifest outside the workspace isn't judged"
        );
        assert_eq!(
            table_kind("[dependencies]\na = 1\n", 2),
            DependencyKind::Normal
        );
        assert_eq!(
            table_kind("[target.'cfg(unix)'.dev-dependencies]\na = 1\n", 2),
            DependencyKind::Dev
        );
    }

    #[test]
    fn names_are_matched_as_whole_words() {
        assert!(names("use serde::Serialize;", "serde"));
        assert!(names("#[tokio::main]", "tokio"));
        assert!(names("extern crate libc;", "libc"));
        assert!(!names("use serde_json::Value;", "serde"));
        assert!(!names("let my_serde = 1;", "serde"));
        assert!(!names("", "serde"));
        assert!(names("serde", "serde"));
    }

    #[test]
    fn unused_dependencies_are_found_in_each_package() {
        let dir = crate::gh::tests::temp_dir("overgrowth-unused");
        let checkout = dir.canonicalize().unwrap();
        let write = |path: &str, text: &str| {
            let file = checkout.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        };
        write(
            "src/main.rs",
            "use clap::Parser;\nfn main() { inner::go(); }\n",
        );
        write(
            "inner/src/lib.rs",
            "pub fn go() { let _ = serde_json::json!(1); }\n",
        );
        let files = strings(&["src/main.rs", "inner/src/lib.rs", "README.md"]);
        let dep = |name: &str, rename: Option<&str>, kind: Option<&str>| Dependency {
            name: name.into(),
            rename: rename.map(str::to_string),
            kind: kind.map(str::to_string),
            source: Some("registry+https://github.com/rust-lang/crates.io-index".into()),
        };
        let metadata = Metadata {
            packages: vec![
                Package {
                    name: "outer".into(),
                    manifest_path: checkout.join("Cargo.toml"),
                    dependencies: vec![
                        dep("clap", None, None),
                        // Named only in the inner package's files, so unused here.
                        dep("serde_json", None, None),
                        dep("inner", None, None),
                        dep("tempfile", None, Some("dev")),
                    ],
                },
                Package {
                    name: "inner".into(),
                    manifest_path: checkout.join("inner/Cargo.toml"),
                    dependencies: vec![dep("serde-json-renamed", Some("serde-json"), None)],
                },
            ],
        };
        let found: Vec<(String, String, DependencyKind)> =
            unused(&checkout, &metadata, &files, ".")
                .unwrap()
                .into_iter()
                .map(|finding| match finding {
                    Finding::PossiblyUnused {
                        package,
                        dependency,
                        dependency_kind,
                        ..
                    } => (package, dependency, dependency_kind),
                    other => panic!("{other:?}"),
                })
                .collect();
        assert_eq!(
            found,
            [
                ("outer".into(), "serde_json".into(), DependencyKind::Normal),
                ("outer".into(), "tempfile".into(), DependencyKind::Dev),
            ],
            "a renamed dependency is looked for by its new name, with `-` as `_`"
        );
    }

    #[test]
    fn a_cargo_project_is_checked_in_a_temporary_checkout() {
        use crate::gh::Gh;
        let dir = crate::gh::tests::temp_dir("overgrowth-project");
        let work = dir.join("work");
        let write = |path: &str, text: &str| {
            let file = work.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        };
        write(
            "Cargo.toml",
            "[package]\nname = \"outer\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
             [dependencies]\ninner = { path = \"inner\" }\nused = { path = \"used\" }\n\n\
             [dev-dependencies]\ntested = { path = \"tested\" }\n\n\
             [workspace]\nmembers = [\"inner\", \"used\", \"tested\"]\n",
        );
        write("src/main.rs", "fn main() {\n    used::go();\n}\n");
        write("tests/t.rs", "#[test]\nfn t() {\n    tested::go();\n}\n");
        for name in ["used", "tested"] {
            write(
                &format!("{name}/Cargo.toml"),
                &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
            );
            write(&format!("{name}/src/lib.rs"), "pub fn go() {}\n");
        }
        write(
            "inner/Cargo.toml",
            "[package]\nname = \"inner\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        );
        write("inner/src/lib.rs", "pub fn go() {}\n");
        write("package.json", "{}\n");
        let run = |program: &str, args: &[&str]| {
            let status = Command::new(program)
                .current_dir(&work)
                .args(args)
                .status()
                .unwrap();
            assert!(status.success(), "{program} {args:?}");
        };
        run("cargo", &["generate-lockfile", "--offline"]);
        // Configuration Cargo can't parse: Cargo must not read the repository's own
        // (decisions/cargo-overgrowth.md), or every command here fails.
        write(".cargo/config.toml", "this is not toml [[[\n");
        run("git", &["init", "--quiet", "--initial-branch=main"]);
        run("git", &["add", "--all"]);
        run(
            "git",
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.com",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "--quiet",
                "-m",
                "plant",
            ],
        );
        let origin = dir.join("remotes/o/garden.git");
        let status = Command::new("git")
            .args(["clone", "--quiet", "--bare"])
            .arg(&work)
            .arg(&origin)
            .status()
            .unwrap();
        assert!(status.success());

        let cache = Cache::with_remote(
            dir.join("cache"),
            Gh::default(),
            format!("file://{}", dir.join("remotes").display()),
        );
        let clone = cache.clone_or_fetch("o", "garden").unwrap();
        let files = cache::files(&clone).unwrap();
        let found = check(&cache, &clone, &files, None).unwrap();
        let unused = |method| Finding::PossiblyUnused {
            ecosystem: Ecosystem::Cargo,
            project: ".".into(),
            package: "outer".into(),
            dependency: "inner".into(),
            dependency_kind: DependencyKind::Normal,
            method,
        };
        assert_eq!(
            found.findings,
            [unused(crate::report::UnusedMethod::StaticScan)]
        );
        assert_eq!(
            found.notes,
            Vec::<String>::new(),
            "package.json is npm's to note"
        );
        assert_eq!(found.errors, Vec::<String>::new());

        // With --build, the compiler agrees: `used` is used by the binary, and the
        // dev-dependency `tested` by the integration test, though the binary's own units
        // don't use it.
        let target = dir.join("target");
        let built = check(&cache, &clone, &files, Some(&target)).unwrap();
        assert_eq!(
            built.findings,
            [unused(crate::report::UnusedMethod::Compiler)]
        );
        assert_eq!(built.errors, Vec::<String>::new());
        assert!(
            target.join("_root").is_dir(),
            "build output is kept for the next walk"
        );
    }
}
