//! The grounds file, `grounds.kdl`: which repositories Hedgewitch tends, and how it judges
//! them (decisions/grounds-file.md).
//!
//! The file is found by [`locate`] and read by [`parse`]. Parsing is strict: anything
//! Hedgewitch doesn't know is an error naming the file, line, column, and the names allowed,
//! so a typo can never quietly switch a check back to its defaults.

use std::fmt;
use std::path::{Path, PathBuf};

use kdl::{KdlDocument, KdlNode, KdlValue};
use serde::Serialize;

use crate::cache;

/// The environment variable that names the grounds file.
pub const ENV_VAR: &str = "HEDGEWITCH_GROUNDS";

/// A minimal grounds file, shown when none is found.
pub const EXAMPLE: &str = r#"grounds owner="your-github-login" {
    repo "your-repository"
}
"#;

/// The estate Hedgewitch tends.
#[derive(Debug, Clone, PartialEq)]
pub struct Grounds {
    /// The GitHub account or organization that owns every repository.
    pub owner: String,
    /// The repositories to tend, in the order the file lists them.
    pub repos: Vec<Repo>,
    /// Which paths count as leavings (#4).
    pub leavings: Leavings,
    /// How drift from the house style is judged (#6).
    pub drift: Drift,
    /// How slow roots are judged (#22).
    pub slow_roots: SlowRoots,
    /// How overgrowth is judged (#5, #36).
    pub overgrowth: Overgrowth,
}

/// One repository on the grounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo {
    pub name: String,
    /// The glyph its GitHub description should start with, when it has one.
    pub glyph: Option<String>,
}

/// The `leavings` patterns the grounds file sets (decisions/walk-report.md).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Leavings {
    /// Patterns in `.gitignore` syntax.
    pub patterns: Vec<String>,
    /// Whether they replace the built-in patterns rather than adding to them.
    pub replace: bool,
}

/// Where the house style is set (decisions/shared-files.md).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Drift {
    /// Where each repository's masthead should be.
    pub masthead: Option<String>,
    /// The repository holding the estate's copies of the shared files.
    pub baseline: Option<Baseline>,
    /// The shared files every repository is compared with the baseline on, in the order
    /// the grounds file lists them.
    pub shared: Vec<Shared>,
}

/// The repository, and the directory in it, that holds the estate's shared files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Baseline {
    pub owner: String,
    pub repo: String,
    /// The directory the files are in, from the repository's root, with no slash at either
    /// end; empty for the root itself.
    pub path: String,
}

/// A shared file, and how a repository's copy is compared with the baseline's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shared {
    /// The file's path in each repository, from its root.
    pub path: String,
    pub compare: Compare,
}

/// How a repository's copy of a shared file is compared with the baseline's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compare {
    /// Byte for byte (`file`).
    Bytes,
    /// Every `##` heading of the baseline's copy appears in the repository's (`sections`).
    Sections,
}

/// How slow roots are judged (decisions/slow-roots.md).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct SlowRoots {
    /// How many of each workflow's latest successful runs to read: 1 to 100.
    pub runs: u32,
    /// How many successful runs a workflow, or a job, needs to be judged: 1 to `runs`.
    pub needed: u32,
    /// How many times its siblings' median a job's median must be to be slow: above 1.
    pub ratio: f64,
    /// The shortest median, in seconds, that can be slow.
    pub floor_seconds: u64,
}

impl Default for SlowRoots {
    fn default() -> Self {
        Self {
            runs: 10,
            needed: 5,
            ratio: 3.0,
            floor_seconds: 120,
        }
    }
}

/// How overgrowth is judged (decisions/stale-flake-inputs.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Overgrowth {
    /// How many days old a flake input's locked revision may be before it is stale.
    pub stale_input_days: u32,
}

impl Default for Overgrowth {
    fn default() -> Self {
        Self {
            stale_input_days: 90,
        }
    }
}

/// Why the grounds file couldn't be found or read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No grounds file at any of the places Hedgewitch looks.
    NotFound { searched: Vec<PathBuf> },
    /// Neither `XDG_CONFIG_HOME` nor `HOME` is set, so there is no default location.
    NoConfigDir,
    /// The file exists but couldn't be read.
    Unreadable { path: PathBuf, reason: String },
    /// The file is not valid KDL, or doesn't describe grounds.
    Invalid {
        path: PathBuf,
        line: usize,
        column: usize,
        problem: String,
        help: Option<String>,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotFound { searched } => {
                writeln!(f, "No grounds file found. Hedgewitch looked in:")?;
                for path in searched {
                    writeln!(f, "  {}", path.display())?;
                }
                write!(
                    f,
                    "Create one at the last of those paths, or name one with {ENV_VAR}, \
                     listing the repositories to tend, for example:\n\n{EXAMPLE}"
                )
            }
            Error::NoConfigDir => write!(
                f,
                "Neither XDG_CONFIG_HOME nor HOME is set, so Hedgewitch can't find the grounds \
                 file. Set {ENV_VAR} to its path."
            ),
            Error::Unreadable { path, reason } => write!(
                f,
                "Could not read the grounds file {}: {reason}. Check that it exists and is \
                 readable.",
                path.display()
            ),
            Error::Invalid {
                path,
                line,
                column,
                problem,
                help,
            } => {
                write!(f, "{}:{line}:{column}: {problem}", path.display())?;
                if let Some(help) = help {
                    write!(f, "\n  {help}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for Error {}

/// Where the grounds file is: `explicit` (from `--grounds`), then [`ENV_VAR`], then
/// `$XDG_CONFIG_HOME/hedgewitch/grounds.kdl` when that is absolute, then
/// `~/.config/hedgewitch/grounds.kdl`. `env` reads the environment, so tests can supply
/// their own.
pub fn locate(
    explicit: Option<&Path>,
    env: impl Fn(&str) -> Option<String>,
) -> Result<PathBuf, Error> {
    if let Some(path) = explicit {
        return Ok(path.to_path_buf());
    }
    if let Some(path) = env(ENV_VAR).filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(path));
    }
    let in_dir = |dir: PathBuf| dir.join("hedgewitch").join("grounds.kdl");
    if let Some(xdg) = env("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        return Ok(in_dir(xdg));
    }
    env("HOME")
        .filter(|home| !home.is_empty())
        .map(|home| in_dir(PathBuf::from(home).join(".config")))
        .ok_or(Error::NoConfigDir)
}

/// Reads and parses the grounds file at `path`.
pub fn load(path: &Path) -> Result<Grounds, Error> {
    match std::fs::read_to_string(path) {
        Ok(text) => parse(path, &text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(Error::NotFound {
            searched: vec![path.to_path_buf()],
        }),
        Err(error) => Err(Error::Unreadable {
            path: path.to_path_buf(),
            reason: error.to_string(),
        }),
    }
}

/// Parses `text`, the contents of the grounds file at `path`.
pub fn parse(path: &Path, text: &str) -> Result<Grounds, Error> {
    let reader = Reader { path, text };
    let document: KdlDocument = text.parse().map_err(|error: kdl::KdlError| {
        let diagnostic = error.diagnostics.first();
        let offset = diagnostic.map_or(0, |d| d.span.offset());
        let problem = diagnostic
            .and_then(|d| d.message.clone().or_else(|| d.label.clone()))
            .unwrap_or_else(|| "this is not valid KDL".to_string());
        reader.invalid(
            offset,
            format!("not valid KDL 2.0: {problem}"),
            diagnostic.and_then(|d| d.help.clone()),
        )
    })?;
    reader.grounds(&document)
}

/// Reads a parsed document, turning byte offsets into lines and columns for its errors.
struct Reader<'a> {
    path: &'a Path,
    text: &'a str,
}

impl Reader<'_> {
    fn invalid(&self, offset: usize, problem: String, help: Option<String>) -> Error {
        let before = &self.text[..offset.min(self.text.len())];
        let line = before.matches('\n').count() + 1;
        let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
        Error::Invalid {
            path: self.path.to_path_buf(),
            line,
            column,
            problem,
            help,
        }
    }

    fn at(&self, node: &KdlNode, problem: String, help: Option<String>) -> Error {
        self.invalid(node.span().offset(), problem, help)
    }

    fn grounds(&self, document: &KdlDocument) -> Result<Grounds, Error> {
        let mut grounds: Option<(&KdlNode, Grounds)> = None;
        let mut leavings: Option<Leavings> = None;
        let mut drift: Option<Drift> = None;
        let mut slow_roots: Option<SlowRoots> = None;
        let mut overgrowth: Option<Overgrowth> = None;
        for node in document.nodes() {
            match node.name().value() {
                "grounds" => {
                    if grounds.is_some() {
                        return Err(self.at(node, "`grounds` appears twice".into(), None));
                    }
                    grounds = Some((node, self.grounds_node(node)?));
                }
                "leavings" => {
                    if leavings.is_some() {
                        return Err(self.at(node, "`leavings` appears twice".into(), None));
                    }
                    leavings = Some(self.leavings(node)?);
                }
                "drift" => {
                    if drift.is_some() {
                        return Err(self.at(node, "`drift` appears twice".into(), None));
                    }
                    drift = Some(self.drift(node)?);
                }
                "slow-roots" => {
                    if slow_roots.is_some() {
                        return Err(self.at(node, "`slow-roots` appears twice".into(), None));
                    }
                    slow_roots = Some(self.slow_roots(node)?);
                }
                "overgrowth" => {
                    if overgrowth.is_some() {
                        return Err(self.at(node, "`overgrowth` appears twice".into(), None));
                    }
                    overgrowth = Some(self.overgrowth(node)?);
                }
                other => {
                    return Err(self.unknown(
                        node,
                        other,
                        &["grounds", "leavings", "drift", "slow-roots", "overgrowth"],
                    ));
                }
            }
        }
        let Some((_, mut grounds)) = grounds else {
            return Err(self.invalid(
                0,
                "the file has no `grounds` node".into(),
                Some(format!("start it with:\n\n{EXAMPLE}")),
            ));
        };
        grounds.leavings = leavings.unwrap_or_default();
        grounds.drift = drift.unwrap_or_default();
        grounds.slow_roots = slow_roots.unwrap_or_default();
        grounds.overgrowth = overgrowth.unwrap_or_default();
        Ok(grounds)
    }

    fn grounds_node(&self, node: &KdlNode) -> Result<Grounds, Error> {
        self.no_arguments(node)?;
        let mut owner = None;
        for entry in node.entries() {
            let Some(name) = entry.name() else { continue };
            match name.value() {
                "owner" => owner = Some(self.string(node, "owner", entry.value())?),
                other => return Err(self.unknown_property(node, other, &["owner"])),
            }
        }
        let owner = owner.ok_or_else(|| {
            self.at(
                node,
                "`grounds` has no `owner`".into(),
                Some(
                    "name the GitHub account that owns the repositories: grounds owner=\"login\""
                        .into(),
                ),
            )
        })?;
        let mut repos: Vec<Repo> = Vec::new();
        for child in self.children(node) {
            match child.name().value() {
                "repo" => {
                    let repo = self.repo(child)?;
                    if repos.iter().any(|r| r.name == repo.name) {
                        return Err(self.at(
                            child,
                            format!("repository `{}` is listed twice", repo.name),
                            None,
                        ));
                    }
                    repos.push(repo);
                }
                other => return Err(self.unknown(child, other, &["repo"])),
            }
        }
        if repos.is_empty() {
            return Err(self.at(
                node,
                "`grounds` lists no repositories".into(),
                Some("add one per line inside it: repo \"name\"".into()),
            ));
        }
        Ok(Grounds {
            owner,
            repos,
            leavings: Leavings::default(),
            drift: Drift::default(),
            slow_roots: SlowRoots::default(),
            overgrowth: Overgrowth::default(),
        })
    }

    fn repo(&self, node: &KdlNode) -> Result<Repo, Error> {
        self.no_children(node)?;
        let name = self.one_argument(node)?;
        let mut glyph = None;
        for entry in node.entries() {
            let Some(property) = entry.name() else {
                continue;
            };
            match property.value() {
                "glyph" => glyph = Some(self.string(node, "glyph", entry.value())?),
                other => return Err(self.unknown_property(node, other, &["glyph"])),
            }
        }
        Ok(Repo { name, glyph })
    }

    fn leavings(&self, node: &KdlNode) -> Result<Leavings, Error> {
        self.no_arguments(node)?;
        let mut replace = false;
        for entry in node.entries() {
            let Some(property) = entry.name() else {
                continue;
            };
            match (property.value(), entry.value()) {
                ("replace", KdlValue::Bool(value)) => replace = *value,
                ("replace", other) => {
                    return Err(self.at(
                        node,
                        format!("`replace` must be #true or #false, not `{other}`"),
                        None,
                    ));
                }
                (other, _) => return Err(self.unknown_property(node, other, &["replace"])),
            }
        }
        let mut paths = Vec::new();
        for child in self.children(node) {
            match child.name().value() {
                "path" => {
                    self.no_children(child)?;
                    self.no_properties(child)?;
                    paths.push(self.one_argument(child)?);
                }
                other => return Err(self.unknown(child, other, &["path"])),
            }
        }
        Ok(Leavings {
            patterns: paths,
            replace,
        })
    }

    fn drift(&self, node: &KdlNode) -> Result<Drift, Error> {
        self.no_arguments(node)?;
        self.no_properties(node)?;
        let mut drift = Drift::default();
        // The first `file` or `sections`, to point at if there's no baseline to compare with.
        let mut first_shared: Option<&KdlNode> = None;
        for child in self.children(node) {
            let name = child.name().value();
            let twice = || self.at(child, format!("`{name}` appears twice in `drift`"), None);
            self.no_children(child)?;
            match name {
                "masthead" => {
                    if drift.masthead.is_some() {
                        return Err(twice());
                    }
                    self.no_properties(child)?;
                    drift.masthead = Some(self.one_argument(child)?);
                }
                "baseline" => {
                    if drift.baseline.is_some() {
                        return Err(twice());
                    }
                    drift.baseline = Some(self.baseline(child)?);
                }
                "file" | "sections" => {
                    self.no_properties(child)?;
                    let path = self.one_argument(child)?;
                    self.relative_path(child, name, &path, false)?;
                    if drift.shared.iter().any(|shared| shared.path == path) {
                        return Err(self.at(
                            child,
                            format!("`{path}` is listed twice in `drift`"),
                            Some("list each shared file once, with `file` or `sections`".into()),
                        ));
                    }
                    let compare = if name == "file" {
                        Compare::Bytes
                    } else {
                        Compare::Sections
                    };
                    drift.shared.push(Shared { path, compare });
                    first_shared.get_or_insert(child);
                }
                other => {
                    return Err(self.unknown(
                        child,
                        other,
                        &["masthead", "baseline", "file", "sections"],
                    ));
                }
            }
        }
        if let Some(child) = first_shared
            && drift.baseline.is_none()
        {
            return Err(self.at(
                child,
                format!(
                    "`{}` needs a `baseline` in `drift` to compare with",
                    child.name().value()
                ),
                Some("add one: baseline \"owner/repository\" path=\"directory\"".into()),
            ));
        }
        Ok(drift)
    }

    /// `baseline "owner/repository" path="directory"`, where `path` is optional.
    fn baseline(&self, node: &KdlNode) -> Result<Baseline, Error> {
        let named = self.one_argument(node)?;
        let (owner, repo) = named
            .split_once('/')
            .filter(|(owner, repo)| cache::valid_name(owner) && cache::valid_name(repo))
            .ok_or_else(|| {
                self.at(
                    node,
                    format!("`baseline` must be `owner/repository`, not `{named}`"),
                    None,
                )
            })?;
        let mut path = String::new();
        for entry in node.entries() {
            let Some(property) = entry.name() else {
                continue;
            };
            match property.value() {
                "path" => {
                    let value = self.string(node, "path", entry.value())?;
                    path = value.trim_end_matches('/').to_string();
                    self.relative_path(node, "path", &path, true)?;
                }
                other => return Err(self.unknown_property(node, other, &["path"])),
            }
        }
        Ok(Baseline {
            owner: owner.into(),
            repo: repo.into(),
            path,
        })
    }

    /// Checks that `path`, the value of `what`, is relative and stays inside the
    /// repository. With `directory`, a path that is now empty, the root, is allowed.
    fn relative_path(
        &self,
        node: &KdlNode,
        what: &str,
        path: &str,
        directory: bool,
    ) -> Result<(), Error> {
        if directory && path.is_empty() {
            return Ok(());
        }
        let outside = path.starts_with('/')
            || path
                .split('/')
                .any(|part| part.is_empty() || part == "." || part == "..");
        if outside {
            return Err(self.at(
                node,
                format!("`{what}` must be a path inside the repository, not `{path}`"),
                Some("write it from the repository's root, with no `/` at the start and no `.` or `..`".into()),
            ));
        }
        Ok(())
    }

    fn slow_roots(&self, node: &KdlNode) -> Result<SlowRoots, Error> {
        self.no_arguments(node)?;
        self.no_properties(node)?;
        let mut settings = SlowRoots::default();
        let mut seen: Vec<&str> = Vec::new();
        for child in self.children(node) {
            let name = child.name().value();
            if seen.contains(&name) {
                return Err(self.at(
                    child,
                    format!("`{name}` appears twice in `slow-roots`"),
                    None,
                ));
            }
            self.no_children(child)?;
            self.no_properties(child)?;
            let value = self.one_value(child)?;
            match name {
                "runs" => settings.runs = self.whole(child, value, 1, 100)?,
                "needed" => settings.needed = self.whole(child, value, 1, 100)?,
                "floor-seconds" => {
                    settings.floor_seconds = self.whole(child, value, 0, u64::MAX)?
                }
                "ratio" => {
                    settings.ratio = match value {
                        KdlValue::Integer(n) => *n as f64,
                        KdlValue::Float(x) => *x,
                        other => {
                            return Err(self.at(
                                child,
                                format!("`ratio` must be a number, not `{other}`"),
                                None,
                            ));
                        }
                    };
                    if !(settings.ratio.is_finite() && settings.ratio > 1.0) {
                        return Err(self.at(
                            child,
                            format!("`ratio` must be above 1, not {value}"),
                            Some("a job is slow at `ratio` times its siblings' median".into()),
                        ));
                    }
                }
                other => {
                    return Err(self.unknown(
                        child,
                        other,
                        &["runs", "needed", "ratio", "floor-seconds"],
                    ));
                }
            }
            seen.push(name);
        }
        if settings.needed > settings.runs {
            return Err(self.at(
                node,
                format!(
                    "`needed` is {}, more than the {} `runs` read",
                    settings.needed, settings.runs
                ),
                Some("`needed` must be at most `runs`".into()),
            ));
        }
        Ok(settings)
    }

    fn overgrowth(&self, node: &KdlNode) -> Result<Overgrowth, Error> {
        self.no_arguments(node)?;
        self.no_properties(node)?;
        let mut settings = Overgrowth::default();
        let mut seen = false;
        for child in self.children(node) {
            match child.name().value() {
                "stale-input-days" => {
                    if seen {
                        return Err(self.at(
                            child,
                            "`stale-input-days` appears twice in `overgrowth`".into(),
                            None,
                        ));
                    }
                    seen = true;
                    self.no_children(child)?;
                    self.no_properties(child)?;
                    let value = self.one_value(child)?;
                    settings.stale_input_days = self.whole(child, value, 1, 3_650)?;
                }
                other => return Err(self.unknown(child, other, &["stale-input-days"])),
            }
        }
        Ok(settings)
    }

    /// A whole number from `min` to `max`.
    fn whole<T: TryFrom<i128> + fmt::Display + Copy + Into<u64>>(
        &self,
        node: &KdlNode,
        value: &KdlValue,
        min: T,
        max: T,
    ) -> Result<T, Error> {
        let name = node.name().value();
        let KdlValue::Integer(n) = value else {
            return Err(self.at(
                node,
                format!("`{name}` must be a whole number, not `{value}`"),
                None,
            ));
        };
        T::try_from(*n)
            .ok()
            .filter(|v| (min.into()..=max.into()).contains(&(*v).into()))
            .ok_or_else(|| {
                self.at(
                    node,
                    format!("`{name}` must be from {min} to {max}, not {n}"),
                    None,
                )
            })
    }

    fn children<'n>(&self, node: &'n KdlNode) -> &'n [KdlNode] {
        node.children().map_or(&[], KdlDocument::nodes)
    }

    fn one_argument(&self, node: &KdlNode) -> Result<String, Error> {
        let name = node.name().value();
        self.string(node, name, self.one_value(node)?)
    }

    fn one_value<'n>(&self, node: &'n KdlNode) -> Result<&'n KdlValue, Error> {
        let name = node.name().value();
        let arguments: Vec<&KdlValue> = node
            .entries()
            .iter()
            .filter(|entry| entry.name().is_none())
            .map(|entry| entry.value())
            .collect();
        match arguments.as_slice() {
            [value] => Ok(value),
            [] => Err(self.at(node, format!("`{name}` needs a value"), None)),
            _ => Err(self.at(
                node,
                format!("`{name}` takes one value, not {}", arguments.len()),
                None,
            )),
        }
    }

    fn no_arguments(&self, node: &KdlNode) -> Result<(), Error> {
        if node.entries().iter().any(|entry| entry.name().is_none()) {
            let name = node.name().value();
            return Err(self.at(node, format!("`{name}` takes no values"), None));
        }
        Ok(())
    }

    fn no_properties(&self, node: &KdlNode) -> Result<(), Error> {
        match node.entries().iter().find_map(|entry| entry.name()) {
            Some(property) => Err(self.unknown_property(node, property.value(), &[])),
            None => Ok(()),
        }
    }

    fn no_children(&self, node: &KdlNode) -> Result<(), Error> {
        if node.children().is_some() {
            let name = node.name().value();
            return Err(self.at(node, format!("`{name}` takes no block"), None));
        }
        Ok(())
    }

    fn string(&self, node: &KdlNode, what: &str, value: &KdlValue) -> Result<String, Error> {
        match value {
            KdlValue::String(text) if !text.is_empty() => Ok(text.clone()),
            KdlValue::String(_) => Err(self.at(node, format!("`{what}` is empty"), None)),
            other => Err(self.at(
                node,
                format!("`{what}` must be a string, not `{other}`"),
                Some("put the value in quotes".into()),
            )),
        }
    }

    fn unknown(&self, node: &KdlNode, name: &str, allowed: &[&str]) -> Error {
        self.at(
            node,
            format!("unknown node `{name}`"),
            Some(format!("allowed here: {}", quoted(allowed))),
        )
    }

    fn unknown_property(&self, node: &KdlNode, name: &str, allowed: &[&str]) -> Error {
        let node_name = node.name().value();
        self.at(
            node,
            format!("unknown property `{name}` on `{node_name}`"),
            Some(if allowed.is_empty() {
                format!("`{node_name}` takes no properties")
            } else {
                format!("allowed on `{node_name}`: {}", quoted(allowed))
            }),
        )
    }
}

fn quoted(names: &[&str]) -> String {
    names
        .iter()
        .map(|n| format!("`{n}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_text(text: &str) -> Result<Grounds, Error> {
        parse(Path::new("grounds.kdl"), text)
    }

    /// The problem, line, and column of an invalid file, and its help.
    fn invalid(text: &str) -> (String, usize, usize, Option<String>) {
        match parse_text(text) {
            Err(Error::Invalid {
                problem,
                line,
                column,
                help,
                ..
            }) => (problem, line, column, help),
            other => panic!("expected an invalid file, got {other:?}"),
        }
    }

    #[test]
    fn the_readme_example_parses() {
        let readme = include_str!("../README.md");
        let start = readme
            .find("```kdl\n")
            .expect("the README has a kdl example")
            + 7;
        let end = start + readme[start..].find("```").expect("the example ends");
        let grounds = parse_text(&readme[start..end]).unwrap();
        assert_eq!(grounds.owner, "vixygrey");
        assert_eq!(grounds.repos.len(), 5);
        assert_eq!(
            grounds.repos[0],
            Repo {
                name: "malefica-mcp".into(),
                glyph: Some("⚖️".into())
            }
        );
        assert_eq!(grounds.repos[2].glyph, None);
        assert_eq!(grounds.leavings.patterns, [".agent/", "PLAN*.md"]);
        assert!(!grounds.leavings.replace);
        assert_eq!(
            grounds.drift.baseline,
            Some(Baseline {
                owner: "vixygrey".into(),
                repo: "quickening".into(),
                path: "templates/base".into(),
            })
        );
        assert_eq!(
            grounds.drift.shared.last(),
            Some(&Shared {
                path: "AGENTS.md".into(),
                compare: Compare::Sections,
            })
        );
    }

    #[test]
    fn shared_files_are_read_in_order_with_their_baseline() {
        let grounds = parse_text(&format!(
            "{REPO}drift {{\n    file \".github/dependabot.yml\"\n    sections \"CONTRIBUTING.md\"\n    baseline \"o/base\"\n}}\n"
        ))
        .unwrap();
        assert_eq!(
            grounds.drift.baseline,
            Some(Baseline {
                owner: "o".into(),
                repo: "base".into(),
                path: String::new(),
            })
        );
        assert_eq!(
            grounds.drift.shared,
            [
                Shared {
                    path: ".github/dependabot.yml".into(),
                    compare: Compare::Bytes,
                },
                Shared {
                    path: "CONTRIBUTING.md".into(),
                    compare: Compare::Sections,
                },
            ]
        );
        let trailing = parse_text(&format!(
            "{REPO}drift {{\n    baseline \"o/base\" path=\"templates/base/\"\n}}\n"
        ))
        .unwrap();
        assert_eq!(trailing.drift.baseline.unwrap().path, "templates/base");
    }

    #[test]
    fn shared_file_mistakes_are_errors() {
        let drift = |body: &str| invalid(&format!("{REPO}drift {{\n{body}}}\n")).0;
        assert_eq!(
            drift("    file \".editorconfig\"\n"),
            "`file` needs a `baseline` in `drift` to compare with"
        );
        assert_eq!(
            drift("    baseline \"o/b\"\n    file \"a\"\n    sections \"a\"\n"),
            "`a` is listed twice in `drift`"
        );
        assert_eq!(
            drift("    baseline \"quickening\"\n"),
            "`baseline` must be `owner/repository`, not `quickening`"
        );
        assert_eq!(
            drift("    baseline \"o/b/c\"\n"),
            "`baseline` must be `owner/repository`, not `o/b/c`"
        );
        assert_eq!(
            drift("    baseline \"o/b\" root=\"x\"\n"),
            "unknown property `root` on `baseline`"
        );
        for path in ["/etc/passwd", "../x", "a//b", "./a"] {
            assert_eq!(
                drift(&format!("    baseline \"o/b\"\n    file \"{path}\"\n")),
                format!("`file` must be a path inside the repository, not `{path}`")
            );
        }
        assert_eq!(
            drift("    baseline \"o/b\" path=\"../templates\"\n"),
            "`path` must be a path inside the repository, not `../templates`"
        );
        assert_eq!(
            drift("    brand \"vixygrey/muniment/.assets/BRAND.md\"\n"),
            "unknown node `brand`"
        );
    }

    #[test]
    fn leavings_drift_and_slow_roots_are_optional() {
        let grounds = parse_text("grounds owner=\"o\" {\n    repo \"r\"\n}\n").unwrap();
        assert_eq!(grounds.leavings, Leavings::default());
        assert_eq!(grounds.drift, Drift::default());
        assert_eq!(grounds.slow_roots, SlowRoots::default());
        assert_eq!(grounds.overgrowth, Overgrowth::default());
    }

    #[test]
    fn overgrowth_settings_are_read_and_checked() {
        let grounds = parse_text(&format!(
            "{REPO}overgrowth {{\n    stale-input-days 30\n}}\n"
        ))
        .unwrap();
        assert_eq!(grounds.overgrowth.stale_input_days, 30);
        let problem = |body: &str| invalid(&format!("{REPO}overgrowth {{\n    {body}\n}}\n")).0;
        assert_eq!(
            problem("stale-input-days 0"),
            "`stale-input-days` must be from 1 to 3650, not 0"
        );
        assert_eq!(problem("age 5"), "unknown node `age`");
    }

    const REPO: &str = "grounds owner=\"o\" {\n    repo \"r\"\n}\n";

    #[test]
    fn slow_roots_settings_are_read() {
        let grounds = parse_text(&format!(
            "{REPO}slow-roots {{\n    runs 20\n    needed 8\n    ratio 2.5\n    floor-seconds 0\n}}\n"
        ))
        .unwrap();
        assert_eq!(
            grounds.slow_roots,
            SlowRoots {
                runs: 20,
                needed: 8,
                ratio: 2.5,
                floor_seconds: 0
            }
        );
        let partial = parse_text(&format!("{REPO}slow-roots {{\n    ratio 4\n}}\n")).unwrap();
        assert_eq!(partial.slow_roots.ratio, 4.0);
        assert_eq!(
            partial.slow_roots.runs, 10,
            "unset settings keep their defaults"
        );
    }

    #[test]
    fn slow_roots_settings_out_of_range_are_errors() {
        let problem = |body: &str| invalid(&format!("{REPO}slow-roots {{\n    {body}\n}}\n")).0;
        assert_eq!(problem("runs 0"), "`runs` must be from 1 to 100, not 0");
        assert_eq!(problem("runs 101"), "`runs` must be from 1 to 100, not 101");
        assert_eq!(
            problem("runs 2.5"),
            "`runs` must be a whole number, not `2.5`"
        );
        assert_eq!(problem("ratio 1"), "`ratio` must be above 1, not 1");
        assert_eq!(
            problem("ratio \"3\""),
            "`ratio` must be a number, not `\"3\"`"
        );
        assert_eq!(
            problem("floor-seconds -1"),
            "`floor-seconds` must be from 0 to 18446744073709551615, not -1"
        );
        assert_eq!(
            problem("runs 4\n    needed 5"),
            "`needed` is 5, more than the 4 `runs` read"
        );
        assert_eq!(
            problem("runs 4\n    runs 5"),
            "`runs` appears twice in `slow-roots`"
        );
        assert_eq!(problem("speed 5"), "unknown node `speed`");
    }

    #[test]
    fn a_typo_is_an_error_at_its_line_and_column_naming_what_is_allowed() {
        let (problem, line, column, help) =
            invalid("grounds owner=\"o\" {\n    repo \"r\" glpyh=\"🌿\"\n}\n");
        assert_eq!(problem, "unknown property `glpyh` on `repo`");
        assert_eq!((line, column), (2, 5));
        assert_eq!(help.as_deref(), Some("allowed on `repo`: `glyph`"));
    }

    #[test]
    fn unknown_nodes_are_errors() {
        let (problem, line, _, help) =
            invalid("grounds owner=\"o\" {\n    repo \"r\"\n}\nweeds {\n}\n");
        assert_eq!(problem, "unknown node `weeds`");
        assert_eq!(line, 4);
        assert_eq!(
            help.as_deref(),
            Some("allowed here: `grounds`, `leavings`, `drift`, `slow-roots`, `overgrowth`")
        );
        let (problem, ..) = invalid("grounds owner=\"o\" {\n    repository \"r\"\n}\n");
        assert_eq!(problem, "unknown node `repository`");
    }

    #[test]
    fn missing_and_mistyped_values_are_errors() {
        assert_eq!(
            invalid("grounds {\n    repo \"r\"\n}\n").0,
            "`grounds` has no `owner`"
        );
        assert_eq!(
            invalid("grounds owner=\"o\" {\n    repo\n}\n").0,
            "`repo` needs a value"
        );
        assert_eq!(
            invalid("grounds owner=\"o\" {\n    repo \"a\" \"b\"\n}\n").0,
            "`repo` takes one value, not 2"
        );
        assert_eq!(
            invalid("grounds owner=\"o\" {\n    repo 7\n}\n").0,
            "`repo` must be a string, not `7`"
        );
        assert_eq!(
            invalid("grounds owner=\"\" {\n    repo \"r\"\n}\n").0,
            "`owner` is empty"
        );
        assert_eq!(
            invalid("grounds owner=\"o\" {\n}\n").0,
            "`grounds` lists no repositories"
        );
        assert_eq!(
            invalid("leavings {\n    path \".agent/\"\n}\n").0,
            "the file has no `grounds` node"
        );
    }

    #[test]
    fn leavings_can_replace_the_built_in_patterns() {
        let text = "grounds owner=\"o\" {\n    repo \"r\"\n}\nleavings replace=#true {\n    path \"tmp/\"\n}\n";
        let grounds = parse_text(text).unwrap();
        assert_eq!(
            grounds.leavings,
            Leavings {
                patterns: vec!["tmp/".into()],
                replace: true
            }
        );
        let (problem, ..) = invalid(&text.replace("#true", "\"yes\""));
        assert_eq!(problem, "`replace` must be #true or #false, not `yes`");
        let (problem, ..) = invalid(&text.replace("replace=#true", "replcae=#true"));
        assert_eq!(problem, "unknown property `replcae` on `leavings`");
    }

    #[test]
    fn repeats_are_errors() {
        let (problem, line, ..) =
            invalid("grounds owner=\"o\" {\n    repo \"r\"\n    repo \"r\"\n}\n");
        assert_eq!(problem, "repository `r` is listed twice");
        assert_eq!(line, 3);
        assert_eq!(
            invalid("grounds owner=\"o\" {\n    repo \"r\"\n}\ngrounds owner=\"p\" {\n    repo \"s\"\n}\n").0,
            "`grounds` appears twice"
        );
        assert_eq!(
            invalid("grounds owner=\"o\" {\n    repo \"r\"\n}\ndrift {\n    masthead \"a\"\n    masthead \"b\"\n}\n").0,
            "`masthead` appears twice in `drift`"
        );
    }

    #[test]
    fn invalid_kdl_names_its_line() {
        let (problem, line, ..) = invalid("grounds owner=\"o\" {\n    repo \"r\n}\n");
        assert!(problem.starts_with("not valid KDL 2.0"), "{problem}");
        assert!(line >= 2, "{line}");
    }

    #[test]
    fn errors_print_the_file_line_column_and_help() {
        let error =
            parse_text("grounds owner=\"o\" {\n    repo \"r\" glpyh=\"🌿\"\n}\n").unwrap_err();
        assert_eq!(
            error.to_string(),
            "grounds.kdl:2:5: unknown property `glpyh` on `repo`\n  allowed on `repo`: `glyph`"
        );
    }

    fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_string())
        }
    }

    #[test]
    fn the_grounds_file_is_found_in_order() {
        let all = [
            (ENV_VAR, "/env/grounds.kdl"),
            ("XDG_CONFIG_HOME", "/xdg"),
            ("HOME", "/home/me"),
        ];
        assert_eq!(
            locate(Some(Path::new("/flag.kdl")), env(&all)).unwrap(),
            PathBuf::from("/flag.kdl")
        );
        assert_eq!(
            locate(None, env(&all)).unwrap(),
            PathBuf::from("/env/grounds.kdl")
        );
        assert_eq!(
            locate(None, env(&all[1..])).unwrap(),
            PathBuf::from("/xdg/hedgewitch/grounds.kdl")
        );
        assert_eq!(
            locate(None, env(&all[2..])).unwrap(),
            PathBuf::from("/home/me/.config/hedgewitch/grounds.kdl")
        );
        // A relative XDG_CONFIG_HOME is ignored, as the XDG specification says.
        assert_eq!(
            locate(
                None,
                env(&[("XDG_CONFIG_HOME", "rel"), ("HOME", "/home/me")])
            )
            .unwrap(),
            PathBuf::from("/home/me/.config/hedgewitch/grounds.kdl")
        );
        assert_eq!(locate(None, env(&[])), Err(Error::NoConfigDir));
        assert_eq!(locate(None, env(&[(ENV_VAR, "")])), Err(Error::NoConfigDir));
    }

    #[test]
    fn a_missing_file_says_where_to_put_one_and_what_to_write() {
        let path =
            std::env::temp_dir().join(format!("hedgewitch-missing-{}.kdl", std::process::id()));
        let error = load(&path).unwrap_err();
        assert_eq!(
            error,
            Error::NotFound {
                searched: vec![path.clone()]
            }
        );
        let message = error.to_string();
        assert!(message.contains(&path.display().to_string()), "{message}");
        assert!(message.contains(ENV_VAR), "{message}");
        assert!(message.contains(EXAMPLE), "{message}");
        // The example it shows is itself a valid grounds file.
        assert!(parse_text(EXAMPLE).is_ok());
    }
}
