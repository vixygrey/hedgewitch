//! JavaScript overgrowth (#35): direct dependencies behind their newest release on the
//! npm registry, and ones no file in their project names (decisions/javascript-overgrowth.md).
//!
//! Each directory with a committed `package.json` and a pnpm or npm lockfile beside it is
//! a project. Locked versions come from pnpm or npm reading the lockfile in a temporary
//! checkout, run from the cache directory, with nothing installed and no script run.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;
use std::process::Command;

use serde::Deserialize;

use crate::cache::{self, Cache};
use crate::report::{DependencyKind, Ecosystem, Finding, UnusedMethod};

/// How many registry requests are made at once.
const CONCURRENT_REQUESTS: usize = 8;
/// Files larger than this aren't read by the name scan: they are data, not configuration
/// or code.
const LARGEST_SCANNED: u64 = 1 << 20;
/// Lockfiles, which the name scan doesn't read.
const LOCKFILES: &[&str] = &[
    "pnpm-lock.yaml",
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
];

/// The package manager a lockfile belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Manager {
    Pnpm,
    Npm,
}

impl Manager {
    fn program(self) -> &'static str {
        match self {
            Manager::Pnpm => "pnpm",
            Manager::Npm => "npm",
        }
    }
}

/// Why a repository's JavaScript projects couldn't be checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// pnpm or npm isn't installed, or isn't on `PATH`.
    NoTool { program: String },
    /// A command failed.
    Failed { command: String, detail: String },
    /// The checkout couldn't be made or read.
    Checkout(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoTool { program } => write!(
                f,
                "Could not run `{program}`: it isn't installed or isn't on PATH, so this \
                 repository's JavaScript projects weren't checked for overgrowth. Install it, \
                 then walk again."
            ),
            Error::Failed { command, detail } => write!(f, "`{command}` failed: {detail}"),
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

/// The projects, as their directories from the repository's root (`""` for the root), and
/// the manager each lockfile belongs to.
fn projects(files: &[String]) -> Vec<(String, Manager)> {
    let set: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let mut found = Vec::new();
    for file in files {
        let (dir, manager) = if let Some(dir) = file.strip_suffix("pnpm-lock.yaml") {
            (dir, Manager::Pnpm)
        } else if let Some(dir) = file
            .strip_suffix("package-lock.json")
            .or_else(|| file.strip_suffix("npm-shrinkwrap.json"))
        {
            (dir, Manager::Npm)
        } else {
            continue;
        };
        if (dir.is_empty() || dir.ends_with('/'))
            && !under_node_modules(dir)
            && set.contains(format!("{dir}package.json").as_str())
            && !found.iter().any(|(d, _)| d == dir)
        {
            found.push((dir.to_string(), manager));
        }
    }
    found
}

fn under_node_modules(path: &str) -> bool {
    path.split('/').any(|part| part == "node_modules")
}

/// A note naming each `package.json` that wasn't checked: neither a project's nor, with
/// pnpm, one of its workspace members', which are in `checked`.
fn unchecked(files: &[String], checked: &BTreeSet<String>) -> Option<String> {
    let unchecked: Vec<&str> = files
        .iter()
        .filter(|path| path.rsplit('/').next() == Some("package.json"))
        .filter(|path| !under_node_modules(path) && !checked.contains(*path))
        .map(String::as_str)
        .collect();
    (!unchecked.is_empty()).then(|| {
        format!(
            "Overgrowth: not checked, with no lockfile that covers them: {}.",
            unchecked.join(", ")
        )
    })
}

/// The overgrowth findings and notes for the JavaScript projects of the clone at `clone`,
/// whose default branch has `files`.
pub fn check(
    cache: &Cache,
    clone: &Path,
    files: &[String],
) -> Result<(Vec<Finding>, Vec<String>), Error> {
    let projects = projects(files);
    let mut findings = Vec::new();
    let mut notes = Vec::new();
    let mut checked = BTreeSet::new();
    if !projects.is_empty() {
        let done = cache.with_checkout(clone, |checkout| -> Result<(), Error> {
            let checkout = checkout
                .canonicalize()
                .map_err(|error| Error::Checkout(error.to_string()))?;
            for (dir, manager) in &projects {
                let project = check_project(cache.root(), &checkout, dir, *manager, files)?;
                findings.extend(project.findings);
                notes.extend(project.notes);
                checked.extend(project.manifests);
            }
            Ok(())
        })?;
        done?;
    }
    notes.splice(0..0, unchecked(files, &checked));
    Ok((findings, notes))
}

/// One package of a project: its directory from the repository's root, its name, and its
/// direct dependencies' locked versions.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Importer {
    dir: String,
    versions: BTreeMap<String, String>,
}

/// What checking one project found, and which manifests it covered.
struct Checked {
    findings: Vec<Finding>,
    notes: Vec<String>,
    manifests: Vec<String>,
}

fn check_project(
    cwd: &Path,
    checkout: &Path,
    dir: &str,
    manager: Manager,
    files: &[String],
) -> Result<Checked, Error> {
    let project = checkout.join(dir);
    let importers = match manager {
        Manager::Pnpm => pnpm_importers(&run(
            cwd,
            "pnpm",
            &[
                "list",
                "--lockfile-only",
                "--json",
                "--depth",
                "0",
                "--recursive",
                "--ignore-pnpmfile",
                "--config.manage-package-manager-versions=false",
                "--dir",
                &project.to_string_lossy(),
            ],
        )?)?,
        Manager::Npm => npm_importer(
            &run(
                cwd,
                "npm",
                &[
                    "ls",
                    "--package-lock-only",
                    "--json",
                    "--depth=0",
                    "--prefix",
                    &project.to_string_lossy(),
                ],
            )?,
            &project,
        )?,
    };
    let mut findings = Vec::new();
    let mut notes = Vec::new();
    let mut manifests = Vec::new();
    // Dependencies whose names their project's files don't mention, with those files' text,
    // until the registry says which commands they install.
    let mut unnamed: Vec<(String, Finding)> = Vec::new();
    // Each dependency with a registry version: its project, package, name, and version.
    let mut wanted: Vec<(String, String, String, String)> = Vec::new();
    for importer in &importers {
        // An importer's path from the repository's root.
        let path = Path::new(&importer.dir)
            .strip_prefix(checkout)
            .map(|p| p.to_string_lossy().into_owned())
            .map_err(|_| {
                Error::Checkout(format!(
                    "{} listed a package at {}, outside the checkout",
                    manager.program(),
                    importer.dir
                ))
            })?;
        let manifest_path = if path.is_empty() {
            "package.json".to_string()
        } else {
            format!("{path}/package.json")
        };
        let manifest = read_manifest(&checkout.join(&manifest_path))?;
        manifests.push(manifest_path.clone());
        let shown = if path.is_empty() { "." } else { path.as_str() };
        for (dep, kind) in &manifest.kinds {
            if let Some(version) = importer.versions.get(dep).and_then(|v| registry_version(v)) {
                wanted.push((
                    shown.to_string(),
                    manifest.name.clone(),
                    dep.clone(),
                    version,
                ));
            }
            let text = corpus(checkout, &path, files, &manifest.stripped)?;
            if !named(&text, dep) {
                unnamed.push((
                    text,
                    Finding::PossiblyUnused {
                        ecosystem: Ecosystem::Npm,
                        project: shown.to_string(),
                        package: manifest.name.clone(),
                        dependency: dep.clone(),
                        dependency_kind: *kind,
                        method: UnusedMethod::NameScan,
                    },
                ));
            }
        }
    }
    let names: BTreeSet<&str> = wanted.iter().map(|(_, _, dep, _)| dep.as_str()).collect();
    let registry = registry(cwd, &names.into_iter().collect::<Vec<_>>())?;
    // A package used only through a command it installs, such as typescript's `tsc`, is
    // used when that command is named.
    for (text, finding) in unnamed {
        let Finding::PossiblyUnused { dependency, .. } = &finding else {
            continue;
        };
        let commands = registry
            .get(dependency.as_str())
            .and_then(Option::as_ref)
            .map_or(&[][..], |known| known.commands.as_slice());
        if !commands
            .iter()
            .any(|command| text.contains(command.as_str()))
        {
            findings.push(finding);
        }
    }
    let mut missing = BTreeSet::new();
    for (shown, _, dep, current) in &wanted {
        match registry.get(dep.as_str()) {
            Some(Some(known)) if newer(&known.version, current) => {
                findings.push(Finding::Outdated {
                    ecosystem: Ecosystem::Npm,
                    project: shown.clone(),
                    dependency: dep.clone(),
                    current: current.clone(),
                    update: None,
                    newest: Some(known.version.clone()),
                });
            }
            Some(None) => {
                missing.insert(dep.clone());
            }
            _ => {}
        }
    }
    if !missing.is_empty() {
        let place = if dir.is_empty() {
            String::new()
        } else {
            format!("in {}, ", dir.trim_end_matches('/'))
        };
        notes.push(format!(
            "Overgrowth: {place}the npm registry doesn't have {}, so newer releases weren't \
             looked for.",
            missing.into_iter().collect::<Vec<_>>().join(", ")
        ));
    }
    // A possibly unused finding names the package once even when several importers list it.
    findings.dedup();
    Ok(Checked {
        findings,
        notes,
        manifests,
    })
}

/// Runs `program` from `cwd`, a directory no repository controls, with nothing it could
/// run from a project allowed to, and returns what it printed.
fn run(cwd: &Path, program: &str, args: &[&str]) -> Result<String, Error> {
    let command = format!("{program} {}", args.join(" "));
    let output = Command::new(program)
        .current_dir(cwd)
        .args(args)
        .env("npm_config_ignore_scripts", "true")
        .env("npm_config_manage_package_manager_versions", "false")
        .env("COREPACK_ENABLE_STRICT", "0")
        .output()
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => Error::NoTool {
                program: program.into(),
            },
            _ => Error::Failed {
                command: command.clone(),
                detail: error.to_string(),
            },
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr
            .lines()
            .find(|line| line.contains("ERR") || line.contains("error"))
            .unwrap_or(stderr.trim())
            .trim()
            .to_string();
        return Err(Error::Failed { command, detail });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[derive(Deserialize)]
struct Listed {
    version: String,
}

/// The importers `pnpm list --json --recursive` printed.
fn pnpm_importers(text: &str) -> Result<Vec<Importer>, Error> {
    #[derive(Deserialize)]
    struct Entry {
        path: String,
        #[serde(default)]
        dependencies: BTreeMap<String, Listed>,
        #[serde(default, rename = "devDependencies")]
        dev: BTreeMap<String, Listed>,
        #[serde(default, rename = "optionalDependencies")]
        optional: BTreeMap<String, Listed>,
    }
    let entries: Vec<Entry> = serde_json::from_str(text).map_err(|error| Error::Failed {
        command: "pnpm list".into(),
        detail: format!("its output wasn't the expected shape: {error}"),
    })?;
    Ok(entries
        .into_iter()
        .map(|entry| Importer {
            dir: entry.path,
            versions: entry
                .dependencies
                .into_iter()
                .chain(entry.dev)
                .chain(entry.optional)
                .map(|(name, listed)| (name, listed.version))
                .collect(),
        })
        .collect())
}

/// The one importer `npm ls --json` printed: the project at `project` itself.
fn npm_importer(text: &str, project: &Path) -> Result<Vec<Importer>, Error> {
    #[derive(Deserialize)]
    struct Tree {
        #[serde(default)]
        dependencies: BTreeMap<String, Listed>,
    }
    let tree: Tree = serde_json::from_str(text).map_err(|error| Error::Failed {
        command: "npm ls".into(),
        detail: format!("its output wasn't the expected shape: {error}"),
    })?;
    Ok(vec![Importer {
        dir: project.to_string_lossy().into_owned(),
        versions: tree
            .dependencies
            .into_iter()
            .map(|(name, listed)| (name, listed.version))
            .collect(),
    }])
}

/// A locked version as the registry knows it, or `None` for a link, a file, a workspace
/// package, or a git source. pnpm appends peer dependencies in parentheses.
fn registry_version(version: &str) -> Option<String> {
    let version = version.split('(').next().unwrap_or(version).trim();
    version
        .starts_with(|c: char| c.is_ascii_digit())
        .then(|| version.to_string())
}

/// A package.json, as the checks need it.
struct Manifest {
    name: String,
    /// Each direct dependency and the list it is in.
    kinds: BTreeMap<String, DependencyKind>,
    /// The manifest without its dependency lists, for the name scan.
    stripped: String,
}

fn read_manifest(path: &Path) -> Result<Manifest, Error> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| Error::Checkout(format!("reading {}: {error}", path.display())))?;
    let mut value: serde_json::Value = serde_json::from_str(&text).map_err(|error| {
        Error::Checkout(format!("{} isn't valid JSON: {error}", path.display()))
    })?;
    let mut kinds = BTreeMap::new();
    for (list, kind) in [
        ("dependencies", DependencyKind::Normal),
        ("devDependencies", DependencyKind::Dev),
        ("optionalDependencies", DependencyKind::Optional),
    ] {
        if let Some(deps) = value.get(list).and_then(serde_json::Value::as_object) {
            for name in deps.keys() {
                kinds.insert(name.clone(), kind);
            }
        }
    }
    let name = value
        .get("name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("(unnamed)")
        .to_string();
    if let Some(object) = value.as_object_mut() {
        for list in [
            "dependencies",
            "devDependencies",
            "optionalDependencies",
            "peerDependencies",
        ] {
            object.remove(list);
        }
    }
    Ok(Manifest {
        name,
        kinds,
        stripped: value.to_string(),
    })
}

/// Everything the name scan reads for the package in `dir`: the paths and text of its
/// files, other than lockfiles, installed packages, and large or binary files, and its
/// manifest without the dependency lists.
fn corpus(checkout: &Path, dir: &str, files: &[String], manifest: &str) -> Result<String, Error> {
    let prefix = if dir.is_empty() {
        String::new()
    } else {
        format!("{dir}/")
    };
    let own_manifest = format!("{prefix}package.json");
    let mut text = String::from(manifest);
    for file in files.iter().filter(|f| f.starts_with(&prefix)) {
        let name = file.rsplit('/').next().unwrap_or(file);
        if *file == own_manifest || LOCKFILES.contains(&name) || under_node_modules(file) {
            continue;
        }
        text.push('\n');
        text.push_str(file);
        let full = checkout.join(file);
        let size = std::fs::metadata(&full)
            .map_err(|error| Error::Checkout(format!("reading {file}: {error}")))?
            .len();
        if size > LARGEST_SCANNED {
            continue;
        }
        let bytes = std::fs::read(&full)
            .map_err(|error| Error::Checkout(format!("reading {file}: {error}")))?;
        if bytes.contains(&0) {
            continue;
        }
        text.push('\n');
        text.push_str(&String::from_utf8_lossy(&bytes));
    }
    Ok(text)
}

/// Whether `corpus` names `package`, or, for a `@types/` package, the package it types.
fn named(corpus: &str, package: &str) -> bool {
    if corpus.contains(package) {
        return true;
    }
    match package.strip_prefix("@types/") {
        // `@types/scope__name` types `@scope/name`.
        Some(typed) => match typed.split_once("__") {
            Some((scope, name)) => corpus.contains(&format!("@{scope}/{name}")),
            None => corpus.contains(typed),
        },
        None => false,
    }
}

/// What the npm registry says of a package's newest release.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Known {
    version: String,
    /// The commands it installs.
    commands: Vec<String>,
}

/// The newest release of each of `names` on the npm registry, or `None` for a name the
/// registry doesn't have, asked a few at a time.
fn registry(cwd: &Path, names: &[&str]) -> Result<BTreeMap<String, Option<Known>>, Error> {
    let mut known = BTreeMap::new();
    for batch in names.chunks(CONCURRENT_REQUESTS) {
        let answers: Vec<(String, Result<Option<Known>, Error>)> = std::thread::scope(|scope| {
            let askers: Vec<_> = batch
                .iter()
                .map(|name| {
                    (
                        name.to_string(),
                        scope.spawn(move || ask_registry(cwd, name)),
                    )
                })
                .collect();
            askers
                .into_iter()
                .map(|(name, asker)| match asker.join() {
                    Ok(answer) => (name, answer),
                    // An asker only panics on a bug here; carry its panic on.
                    Err(panic) => std::panic::resume_unwind(panic),
                })
                .collect()
        });
        for (name, answer) in answers {
            known.insert(name, answer?);
        }
    }
    Ok(known)
}

fn ask_registry(cwd: &Path, name: &str) -> Result<Option<Known>, Error> {
    match run(
        cwd,
        "npm",
        &["view", "--json", "--", name, "version", "bin"],
    ) {
        Ok(text) => parse_view(name, &text).map(Some),
        Err(Error::Failed { detail, .. }) if detail.contains("E404") => Ok(None),
        Err(error) => Err(error),
    }
}

/// What `npm view --json <name> version bin` printed: an object with both, or only the
/// version as a string when the package installs no commands.
fn parse_view(name: &str, text: &str) -> Result<Known, Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum View {
        Fields {
            version: String,
            #[serde(default)]
            bin: Option<Bin>,
        },
        Version(String),
    }
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Bin {
        Named(BTreeMap<String, String>),
        // A single command, named after the package without its scope; the path it runs
        // isn't needed.
        Single(serde::de::IgnoredAny),
    }
    let view: View = serde_json::from_str(text.trim()).map_err(|error| Error::Failed {
        command: format!("npm view {name} version bin"),
        detail: format!("its output wasn't the expected shape: {error}"),
    })?;
    Ok(match view {
        View::Version(version) => Known {
            version,
            commands: Vec::new(),
        },
        View::Fields { version, bin } => Known {
            version,
            commands: match bin {
                Some(Bin::Named(commands)) => commands.into_keys().collect(),
                Some(Bin::Single(_)) => vec![name.rsplit('/').next().unwrap_or(name).to_string()],
                None => Vec::new(),
            },
        },
    })
}

/// Whether the version `a` is newer than `b`, by semantic versioning's order: numbers
/// first, and a release after its pre-releases. Versions that aren't semantic compare as
/// not newer.
fn newer(a: &str, b: &str) -> bool {
    /// A version's numbers and its pre-release part, if any.
    type Parsed<'a> = ((u64, u64, u64), Option<&'a str>);
    fn parse(v: &str) -> Option<Parsed<'_>> {
        let v = v.split('+').next().unwrap_or(v);
        let (core, pre) = match v.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (v, None),
        };
        let mut parts = core.split('.').map(|p| p.parse::<u64>().ok());
        let triple = (parts.next()??, parts.next()??, parts.next()??);
        parts.next().is_none().then_some((triple, pre))
    }
    fn pre_cmp(a: &str, b: &str) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        let mut left = a.split('.');
        let mut right = b.split('.');
        loop {
            match (left.next(), right.next()) {
                (None, None) => return Ordering::Equal,
                (None, Some(_)) => return Ordering::Less,
                (Some(_), None) => return Ordering::Greater,
                (Some(x), Some(y)) => {
                    let order = match (x.parse::<u64>(), y.parse::<u64>()) {
                        (Ok(x), Ok(y)) => x.cmp(&y),
                        (Ok(_), Err(_)) => Ordering::Less,
                        (Err(_), Ok(_)) => Ordering::Greater,
                        (Err(_), Err(_)) => x.cmp(y),
                    };
                    if order != Ordering::Equal {
                        return order;
                    }
                }
            }
        }
    }
    let (Some((a_core, a_pre)), Some((b_core, b_pre))) = (parse(a), parse(b)) else {
        return false;
    };
    match a_core.cmp(&b_core) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => match (a_pre, b_pre) {
            (None, Some(_)) => true,
            (Some(x), Some(y)) => pre_cmp(x, y).is_gt(),
            _ => false,
        },
    }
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
            "package.json",
            "pnpm-lock.yaml",
            "cdk/package.json",
            "cdk/package-lock.json",
            "orphan/pnpm-lock.yaml",
            "node_modules/x/package.json",
            "node_modules/x/package-lock.json",
        ]);
        assert_eq!(
            projects(&files),
            [
                ("".to_string(), Manager::Pnpm),
                ("cdk/".to_string(), Manager::Npm)
            ]
        );
    }

    #[test]
    fn manifests_no_lockfile_covers_are_noted() {
        let files = strings(&[
            "package.json",
            "package-lock.json",
            "npm/package.json",
            "packages/a/package.json",
            "node_modules/x/package.json",
        ]);
        // The root is a project, and a pnpm listing named packages/a a member.
        let checked: BTreeSet<String> = ["package.json", "packages/a/package.json"]
            .iter()
            .map(|p| (*p).to_string())
            .collect();
        assert_eq!(
            unchecked(&files, &checked),
            Some(
                "Overgrowth: not checked, with no lockfile that covers them: npm/package.json."
                    .to_string()
            )
        );
        assert_eq!(unchecked(&strings(&["README.md"]), &BTreeSet::new()), None);
    }

    #[test]
    fn listings_are_read() {
        let pnpm = r#"[{"name":"site","path":"/c/site","devDependencies":{"prettier":{"version":"3.10.2"}},"dependencies":{"local":{"version":"link:../local"},"react-dom":{"version":"18.2.0(react@18.2.0)"}}}]"#;
        let importers = pnpm_importers(pnpm).unwrap();
        assert_eq!(importers[0].dir, "/c/site");
        assert_eq!(importers[0].versions.len(), 3);
        assert_eq!(
            registry_version(&importers[0].versions["react-dom"]).as_deref(),
            Some("18.2.0")
        );
        assert_eq!(registry_version("link:../local"), None);
        assert_eq!(registry_version("workspace:*"), None);
        let npm =
            r#"{"name":"t","dependencies":{"prettier":{"version":"3.10.1","overridden":false}}}"#;
        let importer = &npm_importer(npm, Path::new("/c/cdk")).unwrap()[0];
        assert_eq!(
            (
                importer.dir.as_str(),
                importer.versions["prettier"].as_str()
            ),
            ("/c/cdk", "3.10.1")
        );
        assert!(pnpm_importers("{}").is_err());
    }

    #[test]
    fn versions_order_as_semver_does() {
        assert!(newer("3.10.2", "3.10.1"));
        assert!(newer("10.0.0", "9.99.99"));
        assert!(newer("1.0.0", "1.0.0-rc.1"));
        assert!(newer("1.0.0-rc.10", "1.0.0-rc.9"));
        assert!(newer("1.0.0-beta", "1.0.0-alpha.1"));
        assert!(!newer("1.0.0", "1.0.0"));
        assert!(!newer("1.0.0-rc.1", "1.0.0"));
        assert!(!newer("2.0", "1.0.0"), "not semantic");
    }

    #[test]
    fn registry_answers_are_read_with_their_commands() {
        let typescript = parse_view(
            "typescript",
            r#"{"version":"7.0.2","bin":{"tsc":"bin/tsc"}}"#,
        )
        .unwrap();
        assert_eq!(
            (typescript.version.as_str(), typescript.commands.as_slice()),
            ("7.0.2", &["tsc".to_string()][..])
        );
        let plain = parse_view("left-pad", "\"1.3.0\"\n").unwrap();
        assert_eq!((plain.version.as_str(), plain.commands.len()), ("1.3.0", 0));
        let single = parse_view("@scope/tool", r#"{"version":"1.0.0","bin":"cli.js"}"#).unwrap();
        assert_eq!(single.commands, ["tool"]);
        assert!(parse_view("x", "[]").is_err());
    }

    #[test]
    fn names_count_wherever_they_appear() {
        let corpus = "{\"scripts\":{\"fmt\":\"prettier --check .\"}}\n.stylelintrc.json\nimport x from '@scope/name';\n\"types\": [\"node\"]";
        assert!(named(corpus, "prettier"));
        assert!(named(corpus, "@scope/name"));
        assert!(named(corpus, "@types/node"));
        assert!(named(corpus, "@types/scope__name"));
        assert!(!named(corpus, "left-pad"));
        assert!(!named(corpus, "@types/react"));
    }

    #[test]
    fn a_pnpm_project_is_checked_in_a_temporary_checkout() {
        let dir = crate::gh::tests::temp_dir("npm-project");
        let work = dir.join("work");
        std::fs::create_dir_all(&work).unwrap();
        let write = |path: &str, text: &str| std::fs::write(work.join(path), text).unwrap();
        // A project with no dependencies: listing needs no registry, and nothing is
        // installed.
        write("package.json", "{\"name\":\"site\",\"private\":true}\n");
        write(
            "pnpm-lock.yaml",
            "lockfileVersion: '9.0'\n\nsettings:\n  autoInstallPeers: true\n  excludeLinksFromLockfile: false\n\nimporters:\n\n  .: {}\n",
        );
        // pnpm 12's `list` doesn't load a pnpmfile; `--ignore-pnpmfile` makes sure no
        // version does. A pnpmfile that throws would fail the check if one did.
        write(".pnpmfile.cjs", "throw new Error('the pnpmfile ran');\n");
        let git = |args: &[&str]| {
            let status = std::process::Command::new("git")
                .current_dir(&work)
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
            assert!(status.success());
        };
        git(&["init", "--quiet", "--initial-branch=main"]);
        git(&["add", "--all"]);
        git(&["commit", "--quiet", "-m", "plant"]);
        let origin = dir.join("remotes/o/site.git");
        let status = std::process::Command::new("git")
            .args(["clone", "--quiet", "--bare"])
            .arg(&work)
            .arg(&origin)
            .status()
            .unwrap();
        assert!(status.success());
        let cache = Cache::with_remote(
            dir.join("cache"),
            crate::gh::Gh::default(),
            format!("file://{}", dir.join("remotes").display()),
        );
        let clone = cache.clone_or_fetch("o", "site").unwrap();
        let files = cache::files(&clone).unwrap();
        let (findings, notes) = check(&cache, &clone, &files).unwrap();
        assert_eq!(findings, []);
        assert_eq!(notes, Vec::<String>::new());
    }
}
