//! Overgrowth (#5): Cargo dependencies that are behind their newest releases, or that no
//! Rust file names (ADR-0005, ADR-0011).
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
use crate::report::{DependencyKind, Finding};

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

/// The overgrowth findings and notes for the clone at `clone`, whose default branch has
/// `files`.
pub fn check(
    cache: &Cache,
    clone: &Path,
    files: &[String],
) -> Result<(Vec<Finding>, Vec<String>), Error> {
    let mut notes = unchecked(files);
    let projects = projects(files);
    if projects.is_empty() {
        return Ok((Vec::new(), notes));
    }
    let mut findings = Vec::new();
    let checked = cache.with_checkout(clone, |checkout| -> Result<(), Error> {
        let checkout = checkout
            .canonicalize()
            .map_err(|error| Error::Checkout(error.to_string()))?;
        for project in &projects {
            let (found, noted) = check_project(cache.root(), &checkout, project, files)?;
            findings.extend(found);
            notes.extend(noted);
        }
        Ok(())
    })?;
    checked?;
    Ok((findings, notes))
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

/// Notes on what isn't checked: manifests with no lockfile beside or above them, and other
/// ecosystems' dependencies.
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
    let has = |name: &str| {
        files
            .iter()
            .any(|path| file_name(path) == name && !path.split('/').any(|p| p == "node_modules"))
    };
    let others: Vec<&str> = [
        ("package.json", "npm dependencies (package.json)"),
        ("flake.lock", "Nix flake inputs (flake.lock)"),
    ]
    .into_iter()
    .filter(|(file, _)| has(file))
    .map(|(_, what)| what)
    .collect();
    if !others.is_empty() {
        notes.push(format!(
            "Overgrowth: {} aren't checked yet; only Cargo's are.",
            others.join(" and ")
        ));
    }
    notes
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Checks the project in `project` of the checkout at `checkout`, running Cargo from `cwd`.
fn check_project(
    cwd: &Path,
    checkout: &Path,
    project: &str,
    files: &[String],
) -> Result<(Vec<Finding>, Vec<String>), Error> {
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
    findings.extend(unused(checkout, &metadata, files, shown)?);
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
    Ok((findings, notes))
}

/// Runs `cargo <args> --manifest-path <manifest>` from `cwd`, returning stdout when
/// `stdout` is set and stderr otherwise, where Cargo writes its progress.
fn cargo(cwd: &Path, args: &[&str], manifest: &Path, stdout: bool) -> Result<String, Error> {
    let command = format!("cargo {}", args.join(" "));
    let output = Command::new("cargo")
        .current_dir(cwd)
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
    Ok(String::from_utf8_lossy(if stdout {
        &output.stdout
    } else {
        &output.stderr
    })
    .into_owned())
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
    fn unlocked_manifests_and_other_ecosystems_are_noted() {
        let files = strings(&[
            "Cargo.toml",
            "Cargo.lock",
            "crates/a/Cargo.toml",
            "templates/rust/Cargo.toml",
            "templates/web/package.json",
            "web/node_modules/x/package.json",
        ]);
        let files_without_root_lock: Vec<String> = files
            .iter()
            .filter(|f| *f != "Cargo.lock")
            .cloned()
            .collect();
        assert_eq!(
            unchecked(&files),
            [
                "Overgrowth: npm dependencies (package.json) aren't checked yet; only Cargo's \
                 are."
            ],
            "the root lockfile covers every manifest below it"
        );
        assert_eq!(
            unchecked(&files_without_root_lock)[0],
            "Overgrowth: not checked, with no Cargo.lock beside or above them: Cargo.toml, \
             crates/a/Cargo.toml, templates/rust/Cargo.toml."
        );
        assert_eq!(
            unchecked(&strings(&["flake.lock", "package.json"])),
            [
                "Overgrowth: npm dependencies (package.json) and Nix flake inputs (flake.lock) \
              aren't checked yet; only Cargo's are."
            ]
        );
        assert_eq!(
            unchecked(&strings(&["node_modules/a/package.json"])),
            Vec::<String>::new(),
            "installed packages aren't the repository's own"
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
             [dependencies]\ninner = { path = \"inner\" }\n\n[workspace]\nmembers = [\"inner\"]\n",
        );
        write("src/main.rs", "fn main() {}\n");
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
        // (ADR-0011), or every command here fails.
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
        let (findings, notes) = check(&cache, &clone, &files).unwrap();
        assert_eq!(
            findings,
            [Finding::PossiblyUnused {
                project: ".".into(),
                package: "outer".into(),
                dependency: "inner".into(),
                dependency_kind: DependencyKind::Normal,
                method: crate::report::UnusedMethod::StaticScan,
            }]
        );
        assert_eq!(
            notes,
            ["Overgrowth: npm dependencies (package.json) aren't checked yet; only Cargo's are."]
        );
    }
}
