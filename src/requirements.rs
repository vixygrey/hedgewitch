//! Specs, as `tend` checks them (decisions/tend.md, decisions/spec-checks.md).
//!
//! The format is the one Muniment's `specs.md` sets: an optional file per spec in
//! `docs/specs/`, with frontmatter naming the spec, the code paths it governs, and whether
//! it is anchored; four sections and an optional History, whose lines retire IDs; and at
//! most 800 words outside the History. An anchored spec is also checked against the
//! repository's test list and, given a base commit, against git's diff and the change's
//! `Spec-unchanged:` trailers. Until v0.7.0, `docs/requirements/` and `area` are read
//! with a warning.

use std::collections::{BTreeSet, HashSet};
use std::path::Path;

use pulldown_cmark::HeadingLevel;

use crate::matrix::Row;

use crate::tend::{
    Block, Error, Kind, Problem, blocks, count_sentences, count_words, git, is_date, is_topic_name,
    list_item_text, only_list, read, run_git, split_frontmatter,
};

/// Where specs live, from the repository's root.
pub const SPECS: &str = "docs/specs";
/// Where specs lived before v0.6.0, read with a warning until v0.7.0 (AREAS-17).
pub const LEGACY_SPECS: &str = "docs/requirements";
/// Both places a spec may be, the current one first.
pub const SPEC_DIRS: [&str; 2] = [SPECS, LEGACY_SPECS];
/// The template a new area is copied from, which isn't an area.
const TEMPLATE: &str = "_template.md";
/// The most words an area may have, without frontmatter.
pub const WORD_LIMIT: usize = 800;
/// How many requirements an area has before tend warns: "about 15".
pub const REQUIREMENT_GUIDE: usize = 15;
/// The most sentences one requirement may have.
pub const REQUIREMENT_SENTENCES: usize = 2;
/// An area's sections, in order.
const SECTIONS: [&str; 4] = ["Purpose", "Requirements", "Non-goals", "Related decisions"];
/// The optional section after them, which records retired IDs (requirement-ids).
const HISTORY: &str = "History";
/// Words that say nothing measurable unless a number is nearby.
const VAGUE: [&str; 14] = [
    "fast",
    "slow",
    "secure",
    "robust",
    "appropriate",
    "efficient",
    "reasonable",
    "scalable",
    "quickly",
    "promptly",
    "bounded",
    "limited",
    "minimal",
    "timely",
];
/// The types a requirement may have (Muniment's requirement-metadata).
pub const TYPES: [&str; 6] = [
    "functional",
    "security",
    "privacy",
    "safety",
    "regulatory",
    "performance",
];
/// The methods a `Check:` may start with; a `Test:` is the test method.
pub const CHECK_METHODS: [&str; 3] = ["inspection", "analysis", "demonstration"];

/// A repository's own vague words, one word or phrase a line, beside its specs.
const OWN_VAGUE_WORDS: &str = "vague-words.txt";
/// How many words an area has before tend says to split it, short of the limit.
pub const WORD_WARNING: usize = 700;

/// A vague word or phrase: as written, for messages, and as the lowercase words it matches.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Vague {
    written: String,
    words: Vec<String>,
}

impl Vague {
    fn new(written: &str) -> Option<Self> {
        let words = plain_words(written);
        (!words.is_empty()).then(|| Self {
            written: written.trim().to_string(),
            words,
        })
    }
}

/// The lowercase words of `text` outside code spans, split at anything not a letter or digit,
/// so a hyphen separates words (AREAS-14).
fn plain_words(text: &str) -> Vec<String> {
    text.split('`')
        .step_by(2)
        .flat_map(|outside| outside.split(|c: char| !c.is_alphanumeric()))
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// The built-in vague words, then the repository's own, when it has a file of them beside
/// its specs in `dir` (AREAS-13, AREAS-16).
fn vague_words(root: &Path, dir: &str) -> Result<Vec<Vague>, Error> {
    let mut found: Vec<Vague> = VAGUE.iter().filter_map(|word| Vague::new(word)).collect();
    let own = format!("{dir}/{OWN_VAGUE_WORDS}");
    if root.join(&own).exists() {
        found.extend(read(root, &own)?.lines().filter_map(Vague::new));
    }
    Ok(found)
}

/// Where the specs in `paths` are read from: `docs/requirements/` only when `docs/specs/`
/// holds none of them (AREAS-17).
pub fn specs_dir(paths: &[String]) -> &'static str {
    let in_dir = |dir: &str| paths.iter().any(|path| in_spec_dir(path, dir));
    if !in_dir(SPECS) && in_dir(LEGACY_SPECS) {
        LEGACY_SPECS
    } else {
        SPECS
    }
}

/// The problem or warning with where the specs in `paths` are: both directories fail
/// (AREAS-18), and the old one alone warns until v0.7.0 (AREAS-17).
fn directory_problems(paths: &[String], problems: &mut Vec<Problem>, warnings: &mut Vec<Problem>) {
    let first = |dir: &str| paths.iter().find(|path| in_spec_dir(path, dir));
    match (first(SPECS), first(LEGACY_SPECS)) {
        (Some(_), Some(old)) => problems.push(Problem {
            path: old.clone(),
            line: 1,
            message: format!(
                "specs are in both {SPECS}/ and {LEGACY_SPECS}/; move every spec into {SPECS}/."
            ),
        }),
        (None, Some(old)) => warnings.push(Problem {
            path: old.clone(),
            line: 1,
            message: crate::tend::staged(format!(
                "specs live in {SPECS}/ now; move {LEGACY_SPECS}/ there, as \
                 `git mv {LEGACY_SPECS} {SPECS}` does."
            )),
        }),
        _ => {}
    }
}

/// The names the repository's test-listing command printed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TestList {
    names: HashSet<String>,
}

impl TestList {
    /// Reads a test-listing command's output: each line is a name exactly as printed, except
    /// that the `: test` or `: bench` Rust's test harness prints after each name is dropped.
    pub fn parse(text: &str) -> Self {
        let names = text
            .lines()
            .map(|line| line.trim_end_matches('\r'))
            .map(|line| {
                line.strip_suffix(": test")
                    .or_else(|| line.strip_suffix(": bench"))
                    .unwrap_or(line)
            })
            .filter(|name| !name.trim().is_empty())
            .map(str::to_string)
            .collect();
        Self { names }
    }

    pub fn contains(&self, name: &str) -> bool {
        self.names.contains(name)
    }
}

/// What the anchored checks are given.
#[derive(Debug, Clone, Default)]
pub struct Inputs {
    /// The repository's test list, which every `Test:` in an anchored spec must be in.
    pub tests: Option<TestList>,
    /// The commit a change starts from; the change is `<base>...HEAD`.
    pub base: Option<String>,
}

/// Whether `path` is a spec: a Markdown file directly in `docs/specs/`, or in
/// `docs/requirements/` until v0.7.0, other than a README and the template (AREAS-1,
/// AREAS-17).
pub fn is_area_path(path: &str) -> bool {
    SPEC_DIRS.iter().any(|dir| in_spec_dir(path, dir))
}

/// Whether `path` is a spec directly in `dir`.
fn in_spec_dir(path: &str, dir: &str) -> bool {
    path.strip_prefix(dir)
        .and_then(|rest| rest.strip_prefix('/'))
        .is_some_and(|name| {
            !name.contains('/') && name.ends_with(".md") && name != "README.md" && name != TEMPLATE
        })
}

/// One area, as far as the anchored checks and the base's IDs need it.
struct Area {
    path: String,
    paths: Vec<String>,
    anchored: bool,
    /// Each test name a `Test:` line gives, and its line.
    tests: Vec<(usize, String)>,
    /// Each requirement's line, ID, and the test names its `Test:` line gives.
    cited: Vec<crate::touched::Cited>,
    /// The IDs under `Requirements`.
    ids: BTreeSet<String>,
    /// The IDs its History retires.
    retired: BTreeSet<String>,
    /// The line of its `## Requirements` heading, where problems with its IDs as a whole go.
    requirements_line: usize,
}

/// Checks every area in `paths`, adding problems and warnings. Fails only when git or a
/// file can't be read.
#[expect(
    clippy::too_many_arguments,
    reason = "each output is a list tend::check keeps apart"
)]
pub(crate) fn check(
    root: &Path,
    paths: &[String],
    inputs: &Inputs,
    problems: &mut Vec<Problem>,
    warnings: &mut Vec<Problem>,
    rows: &mut Vec<Row>,
    notes: &mut Vec<Problem>,
    profile: &crate::audited::Profile,
) -> Result<Vec<crate::threats::KnownArea>, Error> {
    directory_problems(paths, problems, warnings);
    let vague = vague_words(root, specs_dir(paths))?;
    let mut areas = Vec::new();
    for path in paths {
        let text = read(root, path)?;
        if let Some(area) = parse_area(path, &text, &vague, problems, warnings, rows, profile) {
            areas.push(area);
        }
    }
    let trailers = match &inputs.base {
        Some(base) => unchanged_trailers(root, base)?,
        None => Vec::new(),
    };
    let names: BTreeSet<&str> = paths.iter().map(|path| spec_name(path)).collect();
    let (accepted, refused): (Vec<&Trailer>, Vec<&Trailer>) = trailers
        .iter()
        .partition(|trailer| trailer.problem(&names).is_none());
    for trailer in refused {
        problems.extend(trailer.problem(&names));
    }
    for area in areas.iter().filter(|area| area.anchored) {
        anchored_problems(area, inputs.tests.as_ref(), problems);
        let excused = accepted
            .iter()
            .any(|trailer| trailer.spec == spec_name(&area.path));
        if let Some(base) = &inputs.base
            && !excused
        {
            problems.extend(change_problem(root, area, base)?);
        }
    }
    if let Some(base) = &inputs.base {
        git(
            root,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("{base}^{{commit}}"),
            ],
        )?;
        for area in &areas {
            problems.extend(removed_since(root, area, base)?);
        }
        let cited: Vec<(&str, &[crate::touched::Cited])> = areas
            .iter()
            .map(|area| (area.path.as_str(), area.cited.as_slice()))
            .collect();
        notes.extend(crate::touched::notes(root, base, &cited)?);
        notes.extend(accepted.iter().map(|trailer| Problem {
            path: trailer.commit.clone(),
            line: 0,
            message: format!("Spec-unchanged: {}, {}", trailer.spec, trailer.reason),
        }));
    }
    Ok(areas
        .into_iter()
        .map(|area| crate::threats::KnownArea {
            path: area.path,
            ids: area.ids,
            retired: area.retired,
        })
        .collect())
}

/// A problem for each ID the area held at `base` that is now neither a requirement nor
/// retired. An area with no file at `base` is new, and has nothing to compare.
fn removed_since(root: &Path, area: &Area, base: &str) -> Result<Vec<Problem>, Error> {
    let object = format!("{base}:{}", area.path);
    if !run_git(root, &["cat-file", "-e", &object])?
        .status
        .success()
    {
        return Ok(Vec::new());
    }
    let before = git(root, &["show", &object])?;
    Ok(requirement_ids(&before)
        .into_iter()
        .filter(|id| !area.ids.contains(id) && !area.retired.contains(id))
        .map(|id| Problem {
            path: area.path.clone(),
            line: area.requirements_line,
            message: format!(
                "{id} was in the spec at {base}, and is now neither a requirement nor retired. \
                 Retire it with a History line, `YYYY-MM-DD: retired {id}, <why> (#N)`."
            ),
        })
        .collect())
}

/// The IDs under an area's `## Requirements`, read leniently: an item that isn't a
/// requirement is skipped, since the checks on that version of the area aren't this one's.
fn requirement_ids(text: &str) -> BTreeSet<String> {
    let body = split_frontmatter(text).map_or(text, |(_, body, _)| body);
    let blocks = blocks(body);
    let is_h2 = |block: &Block| matches!(block.kind, Kind::Heading(HeadingLevel::H2, _));
    let Some(start) = blocks.iter().position(
        |block| matches!(&block.kind, Kind::Heading(HeadingLevel::H2, text) if text == "Requirements"),
    ) else {
        return BTreeSet::new();
    };
    let end = blocks[start + 1..]
        .iter()
        .position(is_h2)
        .map_or(blocks.len(), |offset| start + 1 + offset);
    blocks[start + 1..end]
        .iter()
        .filter_map(|block| match &block.kind {
            Kind::List(items) => Some(items),
            _ => None,
        })
        .flatten()
        .filter_map(|item| requirement(list_item_text(&body[item.0..item.1]), &[]).ok())
        .map(|found| found.id)
        .collect()
}

/// What is wrong with an anchored spec's tests.
fn anchored_problems(area: &Area, tests: Option<&TestList>, problems: &mut Vec<Problem>) {
    let Some(tests) = tests else {
        if let Some((line, _)) = area.tests.first() {
            problems.push(Problem {
                path: area.path.clone(),
                line: *line,
                message: "the spec is anchored and names tests, but tend was given no test list. \
                          Pipe the repository's test-listing command to `hedgewitch tend --tests -`."
                    .to_string(),
            });
        }
        return;
    };
    for (line, name) in &area.tests {
        if !tests.contains(name) {
            problems.push(Problem {
                path: area.path.clone(),
                line: *line,
                message: format!(
                    "the test list has no test named `{name}`. Name a test as the repository's \
                     test-listing command prints it."
                ),
            });
        }
    }
}

/// A spec's name: its file name without `.md`.
fn spec_name(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".md").unwrap_or(name)
}

/// The key of the trailer that counts a spec as touched (ANCHORED-5).
const UNCHANGED: &str = "Spec-unchanged";

/// One `Spec-unchanged: <spec>, <reason>` trailer, from a commit in the change.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Trailer {
    /// The commit, as `git rev-parse --short` names it.
    commit: String,
    /// The trailer's value, as written.
    value: String,
    /// The text before the first comma, trimmed.
    spec: String,
    /// The text after it, trimmed; empty when there is no comma.
    reason: String,
}

impl Trailer {
    fn new(commit: &str, value: &str) -> Self {
        let value = value.trim();
        let (spec, reason) = value.split_once(',').unwrap_or((value, ""));
        Self {
            commit: commit.to_string(),
            value: value.to_string(),
            spec: spec.trim().to_string(),
            reason: reason.trim().to_string(),
        }
    }

    /// What is wrong with the trailer, given every spec's name (ANCHORED-6).
    fn problem(&self, names: &BTreeSet<&str>) -> Option<Problem> {
        let wrong = if !names.contains(self.spec.as_str()) {
            format!("no spec is named {}.", self.spec)
        } else if self.reason.is_empty() {
            format!(
                "give the reason after a comma, as in `{UNCHANGED}: {}, moves parsing into its \
                 own module`.",
                self.spec
            )
        } else {
            return None;
        };
        Some(Problem {
            path: self.commit.clone(),
            line: 0,
            message: format!("{UNCHANGED}: {}: {wrong}", self.value),
        })
    }
}

/// Every `Spec-unchanged:` trailer of the commits `git rev-list <base>..HEAD` lists, merges
/// included, oldest first, read as `git interpret-trailers --parse` reads them, with `:` the
/// only separator and the key in any case (ANCHORED-5).
fn unchanged_trailers(root: &Path, base: &str) -> Result<Vec<Trailer>, Error> {
    let format =
        format!("--format=%h%x1f%(trailers:key={UNCHANGED},valueonly,unfold,separator=%x1f)%x1e");
    let range = format!("{base}..HEAD");
    let log = git(
        root,
        &[
            "-c",
            "trailer.separators=:",
            "log",
            "--reverse",
            "--no-color",
            &format,
            &range,
            "--",
        ],
    )?;
    let mut trailers = Vec::new();
    for commit in log.split('\x1e') {
        let mut fields = commit.trim_start_matches('\n').split('\x1f');
        let Some(hash) = fields.next().filter(|hash| !hash.is_empty()) else {
            continue;
        };
        trailers.extend(
            fields
                .filter(|value| !value.trim().is_empty())
                .map(|value| Trailer::new(hash, value)),
        );
    }
    Ok(trailers)
}

/// The problem with a change that touches an anchored spec's paths but not the spec.
fn change_problem(root: &Path, area: &Area, base: &str) -> Result<Option<Problem>, Error> {
    let range = format!("{base}...HEAD");
    let diff = |pathspecs: &[String]| {
        let mut args = vec![
            "diff",
            "--name-only",
            "--no-renames",
            "-z",
            range.as_str(),
            "--",
        ];
        args.extend(pathspecs.iter().map(String::as_str));
        git(root, &args)
    };
    let globs: Vec<String> = area
        .paths
        .iter()
        .map(|path| format!(":(glob){path}"))
        .collect();
    let touched: BTreeSet<String> = diff(&globs)?
        .split('\0')
        .filter(|path| !path.is_empty() && *path != area.path)
        .map(str::to_string)
        .collect();
    if touched.is_empty() || !diff(&[format!(":(literal){}", area.path)])?.is_empty() {
        return Ok(None);
    }
    let mut named: Vec<&str> = touched.iter().map(String::as_str).take(3).collect();
    if touched.len() > named.len() {
        named.push("…");
    }
    Ok(Some(Problem {
        path: area.path.clone(),
        line: 1,
        message: format!(
            "the change since {base} touches the anchored spec's paths ({}) but not the spec. \
             Update its requirements to match the change, in the same pull request.",
            named.join(", ")
        ),
    }))
}

/// Collects an area's problems and warnings, and returns what the anchored checks need when
/// its frontmatter can be read.
fn parse_area(
    path: &str,
    text: &str,
    vague: &[Vague],
    problems: &mut Vec<Problem>,
    warnings: &mut Vec<Problem>,
    rows: &mut Vec<Row>,
    profile: &crate::audited::Profile,
) -> Option<Area> {
    // Requirement-metadata findings fail in an audited repository and warn elsewhere, in
    // every release (AUDITED-7, AUDITED-8).
    let mut metadata: Vec<(usize, String)> = Vec::new();
    let mut problem = |line: usize, message: String| {
        problems.push(Problem {
            path: path.to_string(),
            line,
            message,
        });
    };
    let mut warning = |line: usize, message: String| {
        warnings.push(Problem {
            path: path.to_string(),
            line,
            message,
        });
    };
    let name = path.rsplit('/').next().unwrap_or(path);
    let stem = name.trim_end_matches(".md");
    if !is_topic_name(stem) {
        problem(
            1,
            format!("{name} isn't a spec name: use lowercase words joined by hyphens."),
        );
    }
    let Some((front, body, body_line)) = split_frontmatter(text) else {
        problem(
            1,
            "the spec has no frontmatter. Start it with `spec`, `paths`, and `anchored` \
             between two `---` lines, as _template.md does."
                .to_string(),
        );
        return None;
    };

    let mut area = None;
    let mut old_area = None;
    let mut paths = None;
    let mut anchored = None;
    let mut kind = None;
    let mut sources = None;
    // VECTORS-16 reads `formats`; here it is only allowed, and set once (AREAS-2).
    let mut formats = None;
    for (offset, line) in front.lines().enumerate() {
        let number = offset + 2;
        let Some((key, value)) = line.split_once(':') else {
            problem(
                number,
                format!("frontmatter lines are `key: value`; this one is {line:?}."),
            );
            continue;
        };
        let value = value.trim();
        let slot = match key {
            "spec" => &mut area,
            "area" => &mut old_area,
            "paths" => &mut paths,
            "anchored" => &mut anchored,
            "type" => &mut kind,
            "sources" => &mut sources,
            "formats" => &mut formats,
            _ => {
                problem(
                    number,
                    format!(
                        "frontmatter has no key {key:?}; the keys are spec, paths, anchored, \
                         type, sources, and formats."
                    ),
                );
                continue;
            }
        };
        if slot.is_some() {
            problem(number, format!("frontmatter sets {key} twice."));
            continue;
        }
        *slot = Some((number, value.to_string()));
    }
    // `area` is read as `spec` until v0.7.0, and the two together fail (AREAS-18, AREAS-19).
    match (&area, old_area) {
        (Some(_), Some((line, _))) => problem(
            line,
            "frontmatter holds both spec and area; keep spec, which area became.".to_string(),
        ),
        (None, Some((line, value))) => {
            warning(
                line,
                crate::tend::staged("frontmatter's area becomes spec; rename the key.".to_string()),
            );
            area = Some((line, value));
        }
        _ => {}
    }
    for (key, slot) in [("spec", &area), ("paths", &paths), ("anchored", &anchored)] {
        if slot.is_none() {
            problem(1, format!("frontmatter has no {key}."));
        }
    }
    if let Some((line, value)) = &area
        && value != stem
    {
        problem(
            *line,
            format!("spec is {value:?}, but the file is {name}; they match."),
        );
    }
    let paths = paths.and_then(|(line, value)| match parse_paths(&value) {
        Some(paths) => Some(paths),
        None => {
            problem(
                line,
                format!(
                    "paths is {value:?}; it is a list of the code paths the spec governs, such \
                     as [src/vault/**, tests/vault.rs]."
                ),
            );
            None
        }
    });
    let anchored = anchored.and_then(|(line, value)| match value.as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => {
            problem(line, format!("anchored is {value:?}; it is true or false."));
            None
        }
    });
    let area_type = match &kind {
        None => {
            metadata.push((
                1,
                format!(
                    "the spec has no `type`; name one of {} (Muniment's requirement-metadata).",
                    TYPES.join(", ")
                ),
            ));
            None
        }
        Some((_, value)) if TYPES.contains(&value.as_str()) => Some(value.clone()),
        Some((line, value)) => {
            metadata.push((
                *line,
                format!("type is {value:?}; it is one of {}.", TYPES.join(", ")),
            ));
            None
        }
    };
    let mut area_sources = match &sources {
        None => Vec::new(),
        Some((line, value)) => parse_list(value).unwrap_or_else(|| {
            metadata.push((
                *line,
                format!("sources is {value:?}; it is a list, such as [GDPR, ISO 27001]."),
            ));
            Vec::new()
        }),
    };
    if area_sources.is_empty() && sources.is_none() && profile.audited {
        area_sources.clone_from(&profile.sources);
    }
    if area_sources.is_empty() {
        metadata.push((
            sources.as_ref().map_or(1, |(line, _)| *line),
            "the spec has no `sources`; list the regulations, standards, or customers it \
             answers to (Muniment's requirement-metadata)."
                .to_string(),
        ));
    }
    let mut metadata_words = 0;

    let blocks = blocks(body);
    let line_of = |offset: usize| body_line + body[..offset].matches('\n').count();
    if !matches!(
        blocks.first(),
        Some(Block {
            kind: Kind::Heading(HeadingLevel::H1, _),
            ..
        })
    ) {
        problem(
            body_line,
            "the spec doesn't start with its title, a `# ` heading.".to_string(),
        );
    }
    for block in blocks.iter().skip(1) {
        if let Kind::Heading(HeadingLevel::H1, _) = block.kind {
            problem(
                line_of(block.start),
                "a spec has one `# ` heading, its title.".to_string(),
            );
        }
    }
    let sections: Vec<(usize, &Block)> = blocks
        .iter()
        .enumerate()
        .filter(|(_, block)| matches!(block.kind, Kind::Heading(HeadingLevel::H2, _)))
        .collect();
    let names: Vec<&str> = sections
        .iter()
        .map(|(_, block)| match &block.kind {
            Kind::Heading(_, text) => text.as_str(),
            _ => "",
        })
        .collect();
    let history = (names.len() == SECTIONS.len() + 1
        && names[..SECTIONS.len()] == SECTIONS
        && names[SECTIONS.len()] == HISTORY)
        .then(|| sections[SECTIONS.len()]);
    let mut tests = Vec::new();
    let mut cited = Vec::new();
    let mut ids: Vec<(usize, String, String, u64)> = Vec::new();
    let mut requirements_line = body_line;
    if names == SECTIONS || history.is_some() {
        let (index, heading) = sections[1];
        let end = sections[2].0;
        requirements_line = line_of(heading.start);
        match only_list(&blocks[index + 1..end]) {
            Some(items) if !items.is_empty() => {
                if items.len() > REQUIREMENT_GUIDE {
                    warning(
                        line_of(heading.start),
                        format!(
                            "the spec has {} requirements; about {REQUIREMENT_GUIDE} keeps it \
                             reviewable. Split it by subject rather than trimming it.",
                            items.len()
                        ),
                    );
                }
                let mut prefix: Option<String> = None;
                let mut seen = HashSet::new();
                for item in items {
                    let line = line_of(item.0);
                    let found = requirement(list_item_text(&body[item.0..item.1]), vague);
                    let found = match found {
                        Ok(found) => found,
                        Err(message) => {
                            problem(line, message);
                            continue;
                        }
                    };
                    match &prefix {
                        None => prefix = Some(found.prefix.clone()),
                        Some(wanted) if *wanted != found.prefix => problem(
                            line,
                            format!(
                                "{} doesn't use the spec's prefix, {wanted}; a spec has one.",
                                found.id
                            ),
                        ),
                        Some(_) => {}
                    }
                    ids.push((
                        line,
                        found.id.clone(),
                        found.prefix.clone(),
                        id_number(&found.id),
                    ));
                    if !seen.insert(found.id.clone()) {
                        problem(
                            line,
                            format!("{} is used twice; each ID is used once.", found.id),
                        );
                    }
                    for message in found.problems {
                        problem(line, format!("{}: {message}", found.id));
                    }
                    for message in &found.metadata {
                        metadata.push((line, format!("{}: {message}", found.id)));
                    }
                    metadata_words += found.metadata_words;
                    let rationale: Vec<String> = found
                        .links
                        .iter()
                        .filter_map(|target| decision_link(path, target))
                        .fold(Vec::new(), |mut seen, link| {
                            if !seen.contains(&link) {
                                seen.push(link);
                            }
                            seen
                        });
                    if rationale.is_empty() {
                        metadata.push((
                            line,
                            format!(
                                "{} links no decision record; link the one that explains it, in \
                                 its sentences or on a `Why:` line.",
                                found.id
                            ),
                        ));
                    }
                    let method = match &found.check {
                        _ if !found.tests.is_empty() => "test".to_string(),
                        Some(check) => first_letters(check),
                        None => String::new(),
                    };
                    if found.check.is_some() && !CHECK_METHODS.contains(&method.as_str()) {
                        metadata.push((
                            line,
                            format!(
                                "{}: its `Check:` starts with its method: {}.",
                                found.id,
                                CHECK_METHODS.join(", ")
                            ),
                        ));
                    }
                    rows.push(Row {
                        area: stem.to_string(),
                        id: found.id.clone(),
                        number: id_number(&found.id),
                        kind: found
                            .kind
                            .clone()
                            .or_else(|| area_type.clone())
                            .unwrap_or_default(),
                        sources: found.source.clone().unwrap_or_else(|| area_sources.clone()),
                        rationale,
                        method,
                        proof: if found.tests.is_empty() {
                            found.check.clone().unwrap_or_default()
                        } else {
                            found
                                .tests
                                .iter()
                                .map(|(_, name)| name.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        },
                    });
                    for words in found.vague {
                        warning(
                            line,
                            format!(
                                "{} says {} with no number in the same sentence; say how much, \
                                 so a test can show it.",
                                found.id,
                                and_list(&words)
                            ),
                        );
                    }
                    cited.push(crate::touched::Cited {
                        line,
                        id: found.id.clone(),
                        tests: found.tests.iter().map(|(_, name)| name.clone()).collect(),
                    });
                    tests.extend(
                        found
                            .tests
                            .into_iter()
                            .map(|(offset, name)| (line + offset, name)),
                    );
                }
            }
            _ => problem(
                line_of(heading.start),
                "`## Requirements` holds one list, an item for each requirement.".to_string(),
            ),
        }
    } else {
        let line = sections
            .iter()
            .zip(SECTIONS)
            .find(|((_, block), wanted)| {
                !matches!(&block.kind, Kind::Heading(_, text) if text == wanted)
            })
            .map_or(body_line, |((_, block), _)| line_of(block.start));
        problem(
            line,
            format!(
                "the sections are `## Purpose`, `## Requirements`, `## Non-goals`, and \
                 `## Related decisions`, in that order, then an optional `## History`, and no \
                 others; this spec has {}.",
                if names.is_empty() {
                    "none".to_string()
                } else {
                    names
                        .iter()
                        .map(|name| format!("`## {name}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                }
            ),
        );
    }
    let mut retired: Vec<(usize, String, String, u64)> = Vec::new();
    if let Some((index, heading)) = history {
        match only_list(&blocks[index + 1..]) {
            Some(items) if !items.is_empty() => {
                for item in items {
                    let line = line_of(item.0);
                    let text = list_item_text(&body[item.0..item.1]);
                    let dated = text.get(..10).is_some_and(is_date)
                        && text.get(10..).is_some_and(|rest| rest.starts_with(": "));
                    if !dated {
                        problem(
                            line,
                            "History items start with a date and a colon, \
                                 `YYYY-MM-DD: `."
                                .to_string(),
                        );
                    }
                    retired.extend(
                        retirements(text)
                            .into_iter()
                            .map(|(id, prefix, number)| (line, id, prefix, number)),
                    );
                }
            }
            _ => problem(
                line_of(heading.start),
                "`## History` holds one list, an item for each dated change, starting \
                     `YYYY-MM-DD: `."
                    .to_string(),
            ),
        }
    }
    let prefix = ids
        .first()
        .or(retired.first())
        .map(|(_, _, prefix, _)| prefix.clone());
    if let Some(prefix) = &prefix {
        for (line, id, other, _) in &retired {
            if other != prefix {
                problem(
                    *line,
                    format!(
                        "the History retires {id}, but the spec's prefix is {prefix}; a spec \
                         retires only its own IDs."
                    ),
                );
            }
        }
        let retired_ids: HashSet<&str> = retired.iter().map(|(_, id, ..)| id.as_str()).collect();
        for (line, id, ..) in &ids {
            if retired_ids.contains(id.as_str()) {
                problem(
                    *line,
                    format!(
                        "{id} is retired in the History, and a retired ID is never used again. \
                         Give the requirement the next number above the highest ever used."
                    ),
                );
            }
        }
        let own = |found: &&(usize, String, String, u64)| found.2 == *prefix;
        let used: HashSet<u64> = ids
            .iter()
            .filter(own)
            .chain(retired.iter().filter(own))
            .map(|found| found.3)
            .collect();
        let highest = used.iter().copied().max().unwrap_or(0);
        for number in (1..highest).filter(|number| !used.contains(number)) {
            problem(
                requirements_line,
                format!(
                    "{prefix}-{number} is neither a requirement nor retired. Retire it with a \
                     History line, `YYYY-MM-DD: retired {prefix}-{number}, <why> (#N)`."
                ),
            );
        }
    }
    let counted = history.map_or(body, |(_, heading)| &body[..heading.start]);
    let words = count_words(counted).saturating_sub(metadata_words);
    if words > WORD_WARNING && words <= WORD_LIMIT {
        warning(
            body_line,
            format!(
                "the spec has {words} words, near the limit of {WORD_LIMIT}. Split it by subject \
                 rather than trimming it."
            ),
        );
    }
    if words > WORD_LIMIT {
        problem(
            body_line,
            format!(
                "the spec has {words} words without frontmatter or its History section; the \
                 limit is {WORD_LIMIT}."
            ),
        );
    }

    for (line, message) in metadata {
        if profile.audited {
            problem(line, message);
        } else {
            warning(line, message);
        }
    }
    Some(Area {
        path: path.to_string(),
        paths: paths?,
        anchored: anchored?,
        tests,
        cited,
        ids: ids.into_iter().map(|(_, id, ..)| id).collect(),
        retired: retired.into_iter().map(|(_, id, ..)| id).collect(),
        requirements_line,
    })
}

/// Whether a requirement's text before its first MUST, SHOULD, or MAY, outside code, is in an
/// EARS form: a `When`, `While`, or `If` clause ending in a comma and then a subject, or a
/// subject alone, the subject being one code span or words starting `The` (AREAS-15). Text
/// with no such word passes, since another check fails it.
fn ears_opening(statement: &str) -> bool {
    // Each code span becomes one placeholder, so code is never read as words or commas.
    const CODE: char = '\u{1}';
    let masked: String = statement
        .split('`')
        .enumerate()
        .map(|(at, part)| {
            if at % 2 == 1 {
                CODE.to_string()
            } else {
                part.to_string()
            }
        })
        .collect();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let keyword = masked.match_indices(['M', 'S']).find(|(at, _)| {
        ["MUST", "SHOULD", "MAY"].iter().any(|word| {
            masked[*at..].starts_with(word)
                && !masked[..*at].chars().next_back().is_some_and(is_word)
                && !masked[at + word.len()..]
                    .chars()
                    .next()
                    .is_some_and(is_word)
        })
    });
    let Some((at, _)) = keyword else {
        return true;
    };
    let before = masked[..at].trim();
    let opens_with = |text: &str, word: &str| {
        text.strip_prefix(word)
            .is_some_and(|rest| !rest.starts_with(is_word))
    };
    let subject = if ["When", "While", "If"]
        .iter()
        .any(|word| opens_with(before, word))
    {
        match before.rsplit_once(',') {
            Some((_, subject)) => subject.trim(),
            None => return false,
        }
    } else if before.contains(',') {
        return false;
    } else {
        before
    };
    // After a clause the subject starts lowercase, as in "If none is given, the check MUST".
    subject == CODE.to_string()
        || subject
            .get(..3)
            .is_some_and(|the| the.eq_ignore_ascii_case("the"))
            && !subject[3..].starts_with(is_word)
}

/// The number in an ID that `requirement` has already read as `PREFIX-N`.
fn id_number(id: &str) -> u64 {
    id.rsplit_once('-')
        .and_then(|(_, number)| number.parse().ok())
        .unwrap_or(0)
}

/// The IDs a History item retires: each `retired PREFIX-N` in it, the number ending at a
/// non-digit or the item's end. What follows, `, now OTHER-M` included, isn't checked.
fn retirements(text: &str) -> Vec<(String, String, u64)> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("retired ") {
        rest = &rest[at + "retired ".len()..];
        let token: String = rest
            .chars()
            .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '-')
            .collect();
        let Some((prefix, number)) = token.rsplit_once('-') else {
            continue;
        };
        let prefix_ok = prefix.starts_with(|c: char| c.is_ascii_uppercase());
        let number_ok = !number.is_empty()
            && number.bytes().all(|b| b.is_ascii_digit())
            && !number.starts_with('0');
        if let (true, true, Ok(value)) = (prefix_ok, number_ok, number.parse()) {
            found.push((token.clone(), prefix.to_string(), value));
        }
    }
    found
}

/// The paths in `[a, b]`, or nothing when the list is empty or isn't one.
fn parse_paths(value: &str) -> Option<Vec<String>> {
    let inner = value.strip_prefix('[')?.strip_suffix(']')?;
    let paths: Vec<String> = inner
        .split(',')
        .map(|path| path.trim().to_string())
        .collect();
    if paths.iter().any(String::is_empty) {
        return None;
    }
    Some(paths)
}

/// What one requirement says, and what is wrong with it.
struct Requirement {
    id: String,
    prefix: String,
    /// The test names its `Test:` line gives, each with its line's offset in the item.
    tests: Vec<(usize, String)>,
    problems: Vec<String>,
    /// What breaks a requirement-metadata rule (AUDITED-7, AUDITED-8).
    metadata: Vec<String>,
    /// For each sentence with a vague word and no number, the vague words it has.
    vague: Vec<Vec<String>>,
    /// Its `Type:`, when it has one on the list.
    kind: Option<String>,
    /// Its `Source:` line's sources, when it has one.
    source: Option<Vec<String>>,
    /// Every link target in its sentences and on its `Why:` lines.
    links: Vec<String>,
    /// What its `Check:` says, when it has one.
    check: Option<String>,
    /// The words on its `Type:`, `Source:`, and `Why:` lines, outside the area's count.
    metadata_words: usize,
}

/// The repository-relative path of the decision record `target` links to from the area at
/// `from`, or the URL of one in another repository; nothing for any other link.
fn decision_link(from: &str, target: &str) -> Option<String> {
    let bare = target.split('#').next().unwrap_or(target);
    if bare.starts_with("https://") || bare.starts_with("http://") {
        return (bare.contains("/docs/decisions/") && bare.ends_with(".md"))
            .then(|| bare.to_string());
    }
    let path = crate::tend::local_target(from, target)?;
    let path = path
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    (path.starts_with("docs/decisions/") && path.ends_with(".md")).then_some(path)
}

/// Every Markdown link target in `text`: what sits between `](` and the next `)`.
fn link_targets(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("](") {
        rest = &rest[at + 2..];
        if let Some(end) = rest.find(')') {
            found.push(rest[..end].trim().to_string());
            rest = &rest[end..];
        }
    }
    found
}

/// The first run of letters in `text`, lowercased: a `Check:` line's method.
fn first_letters(text: &str) -> String {
    text.chars()
        .skip_while(|c| !c.is_alphabetic())
        .take_while(|c| c.is_alphabetic())
        .collect::<String>()
        .to_lowercase()
}

/// The items of `[a, b]`, or none for `[]`; nothing when it isn't such a list.
pub(crate) fn parse_list(value: &str) -> Option<Vec<String>> {
    let inner = value.strip_prefix('[')?.strip_suffix(']')?;
    if inner.trim().is_empty() {
        return Some(Vec::new());
    }
    let items: Vec<String> = inner
        .split(',')
        .map(|item| item.trim().to_string())
        .collect();
    (!items.iter().any(String::is_empty)).then_some(items)
}

/// `"a"`, `"a" and "b"`, or `"a", "b", and "c"`.
fn and_list(words: &[String]) -> String {
    let quoted: Vec<String> = words.iter().map(|word| format!("{word:?}")).collect();
    match quoted.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [one, two] => format!("{one} and {two}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// The vague words in one sentence of a requirement, unless a run of digits is in it too.
fn vague_in(sentence: &str, vague: &[Vague]) -> Vec<String> {
    if sentence.chars().any(|c| c.is_ascii_digit()) {
        return Vec::new();
    }
    let words = plain_words(sentence);
    let mut found: Vec<String> = Vec::new();
    for candidate in vague {
        let present = words
            .windows(candidate.words.len())
            .any(|window| window == candidate.words.as_slice());
        if present && !found.contains(&candidate.written) {
            found.push(candidate.written.clone());
        }
    }
    found
}

/// Reads a requirement's list item, without its marker. An item that doesn't open with its
/// ID is an error, since nothing else about it can be said.
fn requirement(text: &str, vague: &[Vague]) -> Result<Requirement, String> {
    let rest = text.strip_prefix("**").ok_or_else(missing_id)?;
    let (id, rest) = rest.split_once(":**").ok_or_else(missing_id)?;
    let (prefix, number) = id.rsplit_once('-').ok_or_else(missing_id)?;
    let prefix_ok = prefix.starts_with(|c: char| c.is_ascii_uppercase())
        && prefix
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-');
    let number_ok = !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit())
        && !number.starts_with('0');
    if !prefix_ok || !number_ok {
        return Err(format!(
            "{id:?} isn't a requirement ID: the area's prefix in capitals, a hyphen, and a \
             number with no leading zero, such as VAULT-3."
        ));
    }
    let mut problems = Vec::new();
    let mut metadata = Vec::new();
    let mut statement = String::new();
    let mut proofs = Vec::new();
    let mut examples = 0;
    let mut kind: Option<String> = None;
    let mut kinds = 0;
    let mut source: Option<Vec<String>> = None;
    let mut source_lines = 0;
    let mut links = Vec::new();
    let mut check_text = None;
    let mut metadata_words = 0;
    for (offset, line) in rest.lines().enumerate() {
        let line = line.trim();
        if line.starts_with("- ") || line.starts_with("* ") || line.starts_with("+ ") {
            break;
        }
        if line.starts_with("Example:") {
            examples += 1;
        } else if line.starts_with("Vector:") {
            // A citation, not the requirement's text (VECTORS-15).
            metadata_words += count_words(line);
        } else if let Some(value) = line.strip_prefix("Type:") {
            metadata_words += count_words(line);
            kinds += 1;
            let value = value.trim();
            if TYPES.contains(&value) {
                kind = Some(value.to_string());
            } else {
                metadata.push(format!(
                    "its `Type:` is {value:?}; it is one of {}.",
                    TYPES.join(", ")
                ));
            }
        } else if let Some(value) = line.strip_prefix("Source:") {
            metadata_words += count_words(line);
            source_lines += 1;
            source = Some(
                value
                    .split(',')
                    .map(str::trim)
                    .filter(|item| !item.is_empty())
                    .map(str::to_string)
                    .collect(),
            );
        } else if let Some(value) = line.strip_prefix("Why:") {
            metadata_words += count_words(line);
            links.extend(link_targets(value));
        } else if let Some(names) = line.strip_prefix("Test:") {
            proofs.push((offset, Some(names.trim())));
        } else if let Some(check) = line.strip_prefix("Check:") {
            proofs.push((offset, None));
            check_text = Some(check.trim().to_string());
            if check.trim().is_empty() {
                problems.push("its `Check:` says nothing; say what shows it.".to_string());
            }
        } else if proofs.is_empty() {
            statement.push(' ');
            statement.push_str(line);
        }
    }
    let statement = statement.trim();
    let sentences = count_sentences(statement);
    if sentences > REQUIREMENT_SENTENCES {
        problems.push(format!(
            "it has {sentences} sentences; a requirement has at most {REQUIREMENT_SENTENCES}."
        ));
    }
    let words: Vec<&str> = statement
        .split(|c: char| !c.is_alphanumeric() && c != '-')
        .filter(|word| !word.is_empty())
        .collect();
    if !words
        .iter()
        .any(|word| matches!(*word, "MUST" | "SHOULD" | "MAY"))
    {
        problems.push("it says MUST, SHOULD, or MAY.".to_string());
    } else if !ears_opening(statement) {
        problems.push(
            "its text before MUST, SHOULD, or MAY is in neither EARS form: a `When`, `While`, \
             or `If` clause ending in a comma and then a subject, or a subject alone, the \
             subject being one code span or words starting `The` (AREAS-15)."
                .to_string(),
        );
    }
    if kinds > 1 {
        metadata.push("it has two `Type:` lines; a requirement has at most one.".to_string());
    }
    if source_lines > 1 {
        metadata.push("it has two `Source:` lines; a requirement has at most one.".to_string());
    }
    links.extend(link_targets(statement));
    if examples > 1 {
        problems.push(format!(
            "it has {examples} `Example:` lines; a requirement has at most one."
        ));
    }
    let vague = crate::tend::sentences(statement)
        .into_iter()
        .map(|sentence| vague_in(sentence, vague))
        .filter(|found| !found.is_empty())
        .collect();
    let mut tests = Vec::new();
    match proofs.as_slice() {
        [] => problems.push("it names a `Test:` or a `Check:` that shows it.".to_string()),
        [(offset, Some(names))] => {
            let found: Vec<&str> = names.split('`').skip(1).step_by(2).collect();
            if found.is_empty() || found.iter().any(|name| name.trim().is_empty()) {
                problems.push(
                    "its `Test:` names each test in backticks, as the repository's \
                     test-listing command prints it."
                        .to_string(),
                );
            }
            tests.extend(
                found
                    .into_iter()
                    .filter(|name| !name.trim().is_empty())
                    .map(|name| (*offset, name.to_string())),
            );
        }
        [_] => {}
        _ => problems.push("it has one `Test:` or `Check:` line, not several.".to_string()),
    }
    Ok(Requirement {
        id: id.to_string(),
        prefix: prefix.to_string(),
        tests,
        problems,
        metadata,
        vague,
        kind,
        source,
        links,
        check: check_text,
        metadata_words,
    })
}

fn missing_id() -> String {
    "a requirement opens with its ID in bold, such as `**VAULT-3:**`.".to_string()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::process::Command;

    use super::*;
    use crate::gh::tests::temp_dir;
    use crate::tend;

    const AREA: &str = "---
spec: vault
paths: [src/vault/**, tests/vault.rs]
anchored: false
type: security
sources: [GDPR]
---

# The vault

Requirements for the vault.

## Purpose

The vault keeps secrets.

## Requirements

- **VAULT-1:** The vault MUST refuse a key shorter than 32 bytes ([keys](https://example.com/vault/docs/decisions/keys.md)).
  Test: `vault::tests::short_keys_are_refused`
  - Given a 31-byte key, when it is stored, then the vault refuses it.
- **VAULT-2:** The vault SHOULD lock after 5 minutes idle ([locking](https://example.com/vault/docs/decisions/locking.md)).
  Check: demonstration, the manual lock test in the release checklist.

## Non-goals

- Sharing secrets.

## Related decisions

- None yet.

## History

- 2026-12-18: first recorded (#1).
";

    fn git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    /// A git repository holding `files`, with no commits.
    fn repository(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = temp_dir(&format!("requirements-{name}"));
        git(&dir, &["init", "-q", "-b", "main"]);
        for (path, text) in files {
            write(&dir, path, text);
        }
        for (path, text) in crate::status::tests::FIXTURES {
            if !files.iter().any(|(listed, _)| *listed == path) {
                std::fs::write(dir.join(path), text).unwrap();
            }
        }
        dir
    }

    fn write(dir: &Path, path: &str, text: &str) {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// `tend`'s outcome, less the History-line warnings, which history_lines tests; these areas'
    /// fixtures carry no History unless a test is about one.
    fn outcome(dir: &Path, inputs: &Inputs) -> tend::Outcome {
        let mut outcome = tend::check(dir, inputs).unwrap();
        outcome
            .warnings
            .retain(|warning| !crate::history_lines::is_history_line_warning(&warning.message));
        outcome
    }

    fn strings(problems: &[Problem]) -> Vec<String> {
        problems.iter().map(ToString::to_string).collect()
    }

    /// The warnings, less those about a requirement's decision link or its `Check:` method,
    /// for tests of other rules whose requirements don't bother with either.
    fn without_metadata(warnings: &[Problem]) -> Vec<String> {
        strings(warnings)
            .into_iter()
            .filter(|warning| {
                !warning.contains("links no decision record")
                    && !warning.contains("its `Check:` starts with its method")
            })
            .collect()
    }

    /// The problems with `area` as docs/specs/vault.md.
    fn problems(name: &str, area: &str) -> Vec<String> {
        let dir = repository(name, &[("docs/specs/vault.md", area)]);
        strings(&outcome(&dir, &Inputs::default()).problems)
    }

    fn assert_one(problems: &[String], wanted: &str) {
        assert!(
            problems.len() == 1 && problems[0].contains(wanted),
            "wanted one problem containing {wanted:?}, got {problems:#?}"
        );
    }

    #[test]
    fn an_area_in_the_format_passes() {
        let dir = repository(
            "format",
            &[
                ("docs/specs/vault.md", AREA),
                ("docs/specs/_template.md", "Not a spec.\n"),
                ("docs/specs/notes/old.md", "Not a spec either.\n"),
            ],
        );
        let outcome = outcome(&dir, &Inputs::default());
        assert_eq!(outcome.areas, 1);
        assert_eq!(outcome.problems, []);
        assert_eq!(outcome.warnings, []);
    }

    #[test]
    fn frontmatter_names_the_area_its_paths_and_whether_it_is_anchored() {
        let found = problems("no-front", "# The vault\n");
        assert!(
            found[0].starts_with("docs/specs/vault.md:1: the spec has no frontmatter"),
            "{found:#?}"
        );
        let found = problems(
            "front",
            &AREA
                .replace("spec: vault", "spec: safe\nowner: me")
                .replace("[src/vault/**, tests/vault.rs]", "[src/vault/**, ]")
                .replace("anchored: false", "anchored: yes"),
        );
        assert_eq!(found.len(), 4, "{found:#?}");
        assert!(
            found[0]
                .starts_with("docs/specs/vault.md:2: spec is \"safe\", but the file is vault.md")
        );
        assert!(found[1].starts_with("docs/specs/vault.md:3: frontmatter has no key \"owner\""));
        assert!(found[2].starts_with("docs/specs/vault.md:4: paths is \"[src/vault/**, ]\""));
        assert!(found[3].starts_with("docs/specs/vault.md:5: anchored is \"yes\""));
        // `formats` is allowed here; VECTORS-16 checks its value.
        let found = problems(
            "formats",
            &AREA.replace("anchored: false", "anchored: false\nformats: [vault]"),
        );
        assert!(
            !found.iter().any(|f| f.contains("frontmatter has no key")),
            "{found:#?}"
        );
        assert_one(
            &problems(
                "no-paths",
                &AREA.replace("paths: [src/vault/**, tests/vault.rs]\n", ""),
            ),
            "frontmatter has no paths.",
        );
        let dir = repository(
            "Bad_Name",
            &[(
                "docs/specs/Bad_Name.md",
                &AREA.replace("spec: vault", "spec: Bad_Name"),
            )],
        );
        assert_one(
            &strings(&outcome(&dir, &Inputs::default()).problems),
            "Bad_Name.md isn't a spec name",
        );
    }

    #[test]
    fn an_areas_sections_come_in_order() {
        assert_one(
            &problems("sections", &AREA.replace("## Non-goals", "## Out of scope")),
            "docs/specs/vault.md:25: the sections are `## Purpose`, `## Requirements`, \
             `## Non-goals`, and `## Related decisions`, in that order, then an optional \
             `## History`, and no others; this spec has `## Purpose`, `## Requirements`, \
             `## Out of scope`, `## Related decisions`, `## History`.",
        );
        assert_one(
            &problems("title", &AREA.replace("# The vault\n", "")),
            "doesn't start with its title",
        );
        assert_one(
            &problems(
                "no-list",
                &AREA.replace("- **VAULT-1:**", "Intro.\n\n- **VAULT-1:**"),
            ),
            "vault.md:17: `## Requirements` holds one list",
        );
    }

    #[test]
    fn requirements_have_one_prefix_unique_ids_a_keyword_and_one_proof() {
        let found = problems(
            "requirements",
            &AREA.replace(
                "- **VAULT-2:**",
                "- The vault MUST hold.\n  Check: review.\n\
                 - **VAULT-01:** The vault MUST hold.\n  Check: review.\n\
                 - **SAFE-3:** The vault MUST hold.\n  Check: review.\n\
                 - **VAULT-1:** The vault MUST hold.\n  Check: review.\n\
                 - **VAULT-4:** The vault holds.\n\
                 - **VAULT-5:** The vault MUST hold.\n  Test: none\n\
                 - **VAULT-6:** The vault MUST hold.\n  Check: review.\n  Check: again.\n\
                 - **VAULT-7:** The vault MUST hold.\n  Check:\n\
                 - **VAULT-2:**",
            ),
        );
        let wanted = [
            "vault.md:17: VAULT-3 is neither a requirement nor retired",
            "vault.md:22: a requirement opens with its ID in bold",
            "vault.md:24: \"VAULT-01\" isn't a requirement ID",
            "vault.md:26: SAFE-3 doesn't use the spec's prefix, VAULT",
            "vault.md:28: VAULT-1 is used twice",
            "vault.md:30: VAULT-4: it says MUST, SHOULD, or MAY.",
            "vault.md:30: VAULT-4: it names a `Test:` or a `Check:`",
            "vault.md:31: VAULT-5: its `Test:` names each test in backticks",
            "vault.md:33: VAULT-6: it has one `Test:` or `Check:` line, not several.",
            "vault.md:36: VAULT-7: its `Check:` says nothing",
        ];
        assert_eq!(found.len(), wanted.len(), "{found:#?}");
        for (found, wanted) in found.iter().zip(wanted) {
            assert!(
                found.starts_with(&format!("docs/specs/{wanted}")),
                "{found} doesn't start with {wanted}"
            );
        }
    }

    #[test]
    fn requirements_have_at_most_two_sentences_and_areas_800_words() {
        assert_one(
            &problems(
                "sentences",
                &AREA.replace("keys.md)).", "keys.md)). It says so. Then it stops."),
            ),
            "vault.md:19: VAULT-1: it has 3 sentences; a requirement has at most 2.",
        );
        let long = format!("The vault keeps secrets.{}", " And more.".repeat(400));
        assert_one(
            &problems("words", &AREA.replace("The vault keeps secrets.", &long)),
            "vault.md:8: the spec has 866 words without frontmatter or its History section; the \
             limit is 800.",
        );
    }

    #[test]
    fn many_requirements_and_vague_words_warn_without_failing() {
        let mut many = String::new();
        for n in 3..=16 {
            many.push_str(&format!(
                "- **VAULT-{n}:** The vault MUST hold {n}.\n  Check: review.\n"
            ));
        }
        many.push_str("- **VAULT-17:** The vault MUST be fast and secure.\n  Check: review.\n");
        many.push_str(
            "- **VAULT-18:** The vault MUST unlock fast, within 2 seconds.\n  Check: review.\n",
        );
        let dir = repository(
            "warnings",
            &[(
                "docs/specs/vault.md",
                &AREA.replace("\n## Non-goals", &format!("{many}\n## Non-goals")),
            )],
        );
        let outcome = outcome(&dir, &Inputs::default());
        assert_eq!(outcome.problems, []);
        assert_eq!(
            without_metadata(&outcome.warnings),
            [
                "docs/specs/vault.md:17: the spec has 18 requirements; about 15 keeps it \
                 reviewable. Split it by subject rather than trimming it.",
                "docs/specs/vault.md:52: VAULT-17 says \"fast\" and \"secure\" with no \
                 number in the same sentence; say how much, so a test can show it.",
            ]
        );
    }

    #[test]
    fn test_lists_are_read_as_printed_without_rusts_suffixes() {
        let list = TestList::parse(
            "vault::tests::short_keys_are_refused: test\r\nbench_unlock: bench\n\n\
             src/vault.test.ts > vault > locks\n3 tests, 1 benchmark\n",
        );
        assert!(list.contains("vault::tests::short_keys_are_refused"));
        assert!(list.contains("bench_unlock"));
        assert!(list.contains("src/vault.test.ts > vault > locks"));
        assert!(!list.contains("vault::tests::short_keys_are_refused: test"));
        assert!(!list.contains(""));
    }

    #[test]
    fn an_anchored_areas_tests_must_be_in_the_test_list() {
        let anchored = AREA.replace("anchored: false", "anchored: true");
        let dir = repository("anchored", &[("docs/specs/vault.md", &anchored)]);
        assert_eq!(
            strings(&outcome(&dir, &Inputs::default()).problems),
            [
                "docs/specs/vault.md:20: the spec is anchored and names tests, but tend was \
              given no test list. Pipe the repository's test-listing command to \
              `hedgewitch tend --tests -`."
            ]
        );
        let listed = Inputs {
            tests: Some(TestList::parse(
                "vault::tests::short_keys_are_refused: test\n",
            )),
            base: None,
        };
        assert_eq!(outcome(&dir, &listed).problems, []);
        let other = Inputs {
            tests: Some(TestList::parse("vault::tests::long_keys_are_kept: test\n")),
            base: None,
        };
        assert_eq!(
            strings(&outcome(&dir, &other).problems),
            ["docs/specs/vault.md:20: the test list has no test named \
              `vault::tests::short_keys_are_refused`. Name a test as the repository's \
              test-listing command prints it."]
        );
        // An area that isn't anchored is never checked against the list.
        let loose = repository("loose", &[("docs/specs/vault.md", AREA)]);
        assert_eq!(outcome(&loose, &other).problems, []);
    }

    #[test]
    fn a_change_to_an_anchored_areas_paths_must_touch_the_area() {
        let anchored = AREA.replace("anchored: false", "anchored: true");
        let dir = repository(
            "change",
            &[
                ("docs/specs/vault.md", &anchored),
                ("src/vault/keys.rs", "// keys\n"),
                ("src/other.rs", "// other\n"),
            ],
        );
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "base"]);
        let inputs = Inputs {
            tests: Some(TestList::parse("vault::tests::short_keys_are_refused\n")),
            base: Some("main".to_string()),
        };
        git(&dir, &["switch", "-q", "-c", "change"]);
        write(&dir, "src/other.rs", "// other, changed\n");
        git(&dir, &["commit", "-q", "-am", "elsewhere"]);
        assert_eq!(outcome(&dir, &inputs).problems, []);
        write(&dir, "src/vault/keys.rs", "// keys, changed\n");
        git(&dir, &["commit", "-q", "-am", "keys"]);
        assert_eq!(
            strings(&outcome(&dir, &inputs).problems),
            [
                "docs/specs/vault.md:1: the change since main touches the anchored spec's \
              paths (src/vault/keys.rs) but not the spec. Update its requirements to match the \
              change, in the same pull request."
            ]
        );
        write(
            &dir,
            "docs/specs/vault.md",
            &anchored.replace("5 minutes", "4 minutes"),
        );
        git(&dir, &["commit", "-q", "-am", "requirements"]);
        assert_eq!(outcome(&dir, &inputs).problems, []);
        let unknown = Inputs {
            base: Some("no-such-branch".to_string()),
            ..inputs
        };
        assert!(matches!(
            tend::check(&dir, &unknown),
            Err(Error::Git { .. })
        ));
    }

    #[test]
    fn specs_in_docs_requirements_warn_until_v0_7_0() {
        let idle = AREA.replace("after 5 minutes idle", "when idle");
        let dir = repository(
            "legacy",
            &[
                ("docs/requirements/vault.md", &idle),
                ("docs/requirements/vague-words.txt", "idle\n"),
            ],
        );
        let outcome = outcome(&dir, &Inputs::default());
        assert_eq!(outcome.problems, []);
        assert_eq!(outcome.areas, 1);
        let warnings = without_metadata(&outcome.warnings);
        assert_eq!(warnings.len(), 2, "{warnings:#?}");
        assert_eq!(
            warnings[0],
            "docs/requirements/vault.md:1: specs live in docs/specs/ now; move docs/requirements/ \
             there, as `git mv docs/requirements docs/specs` does. This warns until v0.7.0, then \
             fails."
        );
        assert!(
            warnings[1].contains("VAULT-2 says \"idle\""),
            "{warnings:#?}"
        );
        // A vague-words file in docs/specs/ is not read while the specs are elsewhere.
        write(&dir, "docs/specs/vague-words.txt", "refuse\n");
        assert_eq!(
            without_metadata(&tend::check(&dir, &Inputs::default()).unwrap().warnings).len(),
            2
        );
    }

    #[test]
    fn specs_in_both_directories_fail() {
        let safe = AREA
            .replace("spec: vault", "spec: safe")
            .replace("VAULT-", "SAFE-");
        let dir = repository(
            "both-directories",
            &[
                ("docs/specs/vault.md", AREA),
                ("docs/requirements/safe.md", &safe),
            ],
        );
        assert_one(
            &strings(&outcome(&dir, &Inputs::default()).problems),
            "docs/requirements/safe.md:1: specs are in both docs/specs/ and docs/requirements/; \
             move every spec into docs/specs/.",
        );
        // A README or the template alone doesn't make a directory hold specs.
        let dir = repository(
            "readme-only",
            &[
                ("docs/specs/vault.md", AREA),
                ("docs/requirements/README.md", "# Old\n"),
            ],
        );
        assert_eq!(outcome(&dir, &Inputs::default()).problems, []);
    }

    #[test]
    fn an_area_key_warns_until_v0_7_0() {
        assert_eq!(
            warnings_only("area-key", &AREA.replace("spec: vault", "area: vault")),
            [
                "docs/specs/vault.md:2: frontmatter's area becomes spec; rename the key. This \
                 warns until v0.7.0, then fails."
            ]
        );
    }

    #[test]
    fn an_area_and_a_spec_key_fail() {
        assert_one(
            &problems(
                "both-keys",
                &AREA.replace("spec: vault", "spec: vault\narea: vault"),
            ),
            "docs/specs/vault.md:3: frontmatter holds both spec and area; keep spec, which area \
             became.",
        );
    }

    #[test]
    fn an_unreadable_vague_words_file_stops_tend() {
        let dir = repository("unreadable-vague-words", &[("docs/specs/vault.md", AREA)]);
        // A directory exists but can't be read as a file.
        std::fs::create_dir_all(dir.join("docs/specs/vague-words.txt")).unwrap();
        assert!(matches!(
            tend::check(&dir, &Inputs::default()),
            Err(Error::Read { .. })
        ));
    }

    /// An anchored vault spec committed on main, and the branch `change`, checked out, with
    /// its paths changed but not committed.
    fn trailer_repository(name: &str) -> (PathBuf, Inputs) {
        let anchored = AREA.replace("anchored: false", "anchored: true");
        let dir = repository(
            name,
            &[
                ("docs/specs/vault.md", &anchored),
                ("src/vault/keys.rs", "// keys\n"),
            ],
        );
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "base"]);
        git(&dir, &["switch", "-q", "-c", "change"]);
        write(&dir, "src/vault/keys.rs", "// keys, changed\n");
        let inputs = Inputs {
            tests: Some(TestList::parse("vault::tests::short_keys_are_refused\n")),
            base: Some("main".to_string()),
        };
        (dir, inputs)
    }

    fn commit(dir: &Path, message: &str) {
        git(dir, &["commit", "-q", "-a", "--allow-empty", "-m", message]);
    }

    /// The commit `rev` names, as `git rev-parse --short` prints it.
    fn short(dir: &Path, rev: &str) -> String {
        let output = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["rev-parse", "--short", rev])
            .output()
            .unwrap();
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }

    #[test]
    fn a_spec_unchanged_trailer_counts_as_touching_the_spec() {
        let (dir, inputs) = trailer_repository("trailer");
        commit(
            &dir,
            "keys\n\nSpec-unchanged: vault, in the body, so not a trailer\n\nMore text.",
        );
        assert_eq!(outcome(&dir, &inputs).problems.len(), 1);
        commit(
            &dir,
            "refactor\n\nspec-UNCHANGED: vault , moves parsing\n  into its own module",
        );
        let outcome_now = outcome(&dir, &inputs);
        assert_eq!(outcome_now.problems, []);
        assert_eq!(
            strings(&outcome_now.notes),
            [format!(
                "{}: Spec-unchanged: vault, moves parsing into its own module",
                short(&dir, "HEAD")
            )]
        );

        // A trailer on a commit merged into the change counts too.
        let (dir, inputs) = trailer_repository("merged-trailer");
        commit(&dir, "keys");
        git(&dir, &["switch", "-q", "-c", "side", "main"]);
        commit(
            &dir,
            "note\n\nSpec-unchanged: vault, the keys change keeps behaviour",
        );
        git(&dir, &["switch", "-q", "change"]);
        git(&dir, &["merge", "-q", "--no-ff", "--no-edit", "side"]);
        assert_eq!(outcome(&dir, &inputs).problems, []);
    }

    #[test]
    fn a_spec_unchanged_trailer_needs_a_spec_and_a_reason() {
        let (dir, inputs) = trailer_repository("bad-trailers");
        commit(
            &dir,
            "keys\n\nSpec-unchanged: valt, a typo\nSpec-unchanged: vault\nSpec-unchanged: vault,  ",
        );
        let hash = short(&dir, "HEAD");
        let found: Vec<String> = strings(&outcome(&dir, &inputs).problems)
            .into_iter()
            .filter(|problem| problem.starts_with(&hash))
            .collect();
        let reason = "give the reason after a comma, as in `Spec-unchanged: vault, moves parsing \
                      into its own module`.";
        assert_eq!(
            found,
            [
                format!("{hash}: Spec-unchanged: valt, a typo: no spec is named valt."),
                format!("{hash}: Spec-unchanged: vault: {reason}"),
                format!("{hash}: Spec-unchanged: vault,: {reason}"),
            ]
        );
        // A trailer that names no spec fails even when no anchored paths changed.
        let (dir, inputs) = trailer_repository("bad-trailer-elsewhere");
        git(&dir, &["checkout", "-q", "--", "src/vault/keys.rs"]);
        commit(&dir, "docs\n\nSpec-unchanged: valt, a typo");
        assert_eq!(outcome(&dir, &inputs).problems.len(), 1);
        // Without a base, no trailer is read.
        let no_base = Inputs {
            base: None,
            ..inputs
        };
        assert_eq!(outcome(&dir, &no_base).problems, []);
    }

    #[test]
    fn accepted_spec_unchanged_trailers_are_printed_as_notes() {
        let (dir, inputs) = trailer_repository("trailer-notes");
        let safe = AREA
            .replace("spec: vault", "spec: safe")
            .replace("VAULT-", "SAFE-");
        write(&dir, "docs/specs/safe.md", &safe);
        git(&dir, &["add", "-A"]);
        commit(
            &dir,
            "first\n\nSpec-unchanged: vault, moves parsing into its own module",
        );
        let first = short(&dir, "HEAD");
        commit(
            &dir,
            "second\n\nSpec-unchanged: safe, named though not anchored",
        );
        let second = short(&dir, "HEAD");
        let found = outcome(&dir, &inputs);
        assert_eq!(found.problems, []);
        // They follow the touched-test notes, oldest commit first.
        let notes = strings(&found.notes);
        assert!(notes[0].starts_with("docs/specs/"), "{notes:#?}");
        assert_eq!(
            notes[notes.len() - 2..],
            [
                format!("{first}: Spec-unchanged: vault, moves parsing into its own module"),
                format!("{second}: Spec-unchanged: safe, named though not anchored"),
            ]
        );
        let no_base = Inputs {
            base: None,
            ..inputs
        };
        assert_eq!(outcome(&dir, &no_base).notes, []);
    }

    /// The warnings for `area` as docs/specs/vault.md, which must have no problems.
    fn warnings_only(name: &str, area: &str) -> Vec<String> {
        let dir = repository(name, &[("docs/specs/vault.md", area)]);
        let outcome = outcome(&dir, &Inputs::default());
        assert_eq!(outcome.problems, [], "{name}");
        without_metadata(&outcome.warnings)
    }

    /// Every warning, those about decision links and `Check:` methods included.
    fn all_warnings(name: &str, area: &str) -> Vec<String> {
        let dir = repository(name, &[("docs/specs/vault.md", area)]);
        let outcome = outcome(&dir, &Inputs::default());
        assert_eq!(outcome.problems, [], "{name}");
        strings(&outcome.warnings)
    }

    /// `area` with its History replaced by `history`.
    fn with_history(area: &str, history: &str) -> String {
        let area = area.split("\n## History\n").next().unwrap_or(area);
        format!("{area}\n## History\n\n{history}")
    }

    #[test]
    fn an_area_may_end_with_a_history() {
        let long = format!(
            "- 2026-12-21: first recorded,{} (#1).\n",
            " and more".repeat(450)
        );
        assert_eq!(
            warnings_only("history", &with_history(AREA, &long)),
            Vec::<String>::new()
        );
        assert_one(
            &problems(
                "history-first",
                &AREA.replace(
                    "## Purpose",
                    "## History\n\n- 2026-12-21: first.\n\n## Purpose",
                ),
            ),
            "the sections are",
        );
    }

    #[test]
    fn a_history_is_one_list_of_dated_items() {
        let found = problems("history-prose", &with_history(AREA, "Changed a lot.\n"));
        assert!(
            found
                .iter()
                .any(|p| p.contains("`## History` holds one list")),
            "{found:#?}"
        );
        let found = problems(
            "history-undated",
            &with_history(
                AREA,
                "- 2026-12-21: first recorded (#1).\n- 21 Dec: changed.\n",
            ),
        );
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(
            found[0].contains("vault.md:36: History items start with a date"),
            "{found:#?}"
        );
    }

    #[test]
    fn history_lines_retire_ids() {
        let area = AREA.replace(
            "\n## Non-goals",
            "- **VAULT-4:** The vault MUST hold.\n  Check: review.\n\n## Non-goals",
        );
        assert_eq!(
            warnings_only(
                "retired",
                &with_history(
                    &area,
                    "- 2026-12-18: first recorded (#1).\n- 2026-12-21: retired VAULT-3, now SAFE-2 (#9).\n",
                ),
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            retirements("retired VAULT-10 and retired VAULT-1x, then retired vault-2 and VAULT-0"),
            [
                ("VAULT-10".to_string(), "VAULT".to_string(), 10),
                ("VAULT-1".to_string(), "VAULT".to_string(), 1),
            ]
        );
    }

    #[test]
    fn an_area_retires_only_its_own_ids() {
        let found = problems(
            "retired-other",
            &with_history(
                AREA,
                "- 2026-12-18: first recorded (#1).\n- 2026-12-21: retired SAFE-3 (#9).\n",
            ),
        );
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(
            found[0].contains("the History retires SAFE-3, but the spec's prefix is VAULT"),
            "{found:#?}"
        );
    }

    #[test]
    fn a_gap_in_the_ids_needs_a_retirement_line() {
        let area = AREA.replace(
            "\n## Non-goals",
            "- **VAULT-5:** The vault MUST hold.\n  Check: review.\n\n## Non-goals",
        );
        assert_eq!(
            problems("gap", &area),
            [
                "docs/specs/vault.md:17: VAULT-3 is neither a requirement nor retired. \
                 Retire it with a History line, `YYYY-MM-DD: retired VAULT-3, <why> (#N)`.",
                "docs/specs/vault.md:17: VAULT-4 is neither a requirement nor retired. \
                 Retire it with a History line, `YYYY-MM-DD: retired VAULT-4, <why> (#N)`.",
            ]
        );
        assert_eq!(
            warnings_only(
                "gap-retired",
                &with_history(
                    &area,
                    "- 2026-12-18: first recorded (#1).\n- 2026-12-21: retired VAULT-3 and retired VAULT-4 (#9).\n"
                ),
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_retired_id_is_never_reused() {
        let found = problems(
            "reused",
            &with_history(
                AREA,
                "- 2026-12-18: first recorded (#1).\n- 2026-12-21: retired VAULT-2 (#9).\n",
            ),
        );
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(
            found[0].starts_with(
                "docs/specs/vault.md:22: VAULT-2 is retired in the History, and a retired \
                 ID is never used again."
            ),
            "{found:#?}"
        );
    }

    /// A repository whose `main` holds `files`, switched to a branch named `change`.
    fn based(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = repository(name, files);
        write(
            &dir,
            "README.md",
            "A repository.\n\n> **Status: working.**\n",
        );
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "base"]);
        git(&dir, &["switch", "-q", "-c", "change"]);
        dir
    }

    fn base_warnings(dir: &Path) -> Vec<String> {
        let inputs = Inputs {
            base: Some("main".to_string()),
            ..Inputs::default()
        };
        let outcome = outcome(dir, &inputs);
        assert_eq!(outcome.problems, []);
        without_metadata(&outcome.warnings)
    }

    #[test]
    fn an_id_removed_since_the_base_needs_a_retirement_line() {
        let dir = based("removed", &[("docs/specs/vault.md", AREA)]);
        let without = AREA.replace(
            "- **VAULT-2:** The vault SHOULD lock after 5 minutes idle ([locking](https://example.com/vault/docs/decisions/locking.md)).\n  Check: demonstration, the manual lock \
             test in the release checklist.\n",
            "",
        );
        assert_ne!(without, AREA);
        write(&dir, "docs/specs/vault.md", &without);
        git(&dir, &["commit", "-q", "-am", "drop VAULT-2"]);
        let inputs = Inputs {
            base: Some("main".to_string()),
            ..Inputs::default()
        };
        assert_eq!(
            strings(&outcome(&dir, &inputs).problems),
            [
                "docs/specs/vault.md:17: VAULT-2 was in the spec at main, and is now \
                 neither a requirement nor retired. Retire it with a History line, \
                 `YYYY-MM-DD: retired VAULT-2, <why> (#N)`."
            ]
        );
        write(
            &dir,
            "docs/specs/vault.md",
            &with_history(
                &without,
                "- 2026-12-18: first recorded (#1).\n- 2026-12-21: retired VAULT-2, now manual (#9).\n",
            ),
        );
        git(&dir, &["commit", "-q", "-am", "retire VAULT-2"]);
        assert_eq!(base_warnings(&dir), Vec::<String>::new());
        let unknown = Inputs {
            base: Some("no-such-branch".to_string()),
            ..Inputs::default()
        };
        assert!(matches!(
            tend::check(&dir, &unknown),
            Err(Error::Git { .. })
        ));
    }

    #[test]
    fn a_new_area_has_no_base_to_compare() {
        let dir = based("new-area", &[]);
        write(&dir, "docs/specs/vault.md", AREA);
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "add the spec"]);
        assert_eq!(base_warnings(&dir), Vec::<String>::new());
    }

    /// The warnings for a requirement saying `text`, added to the area as VAULT-3.
    fn vague_warnings(name: &str, text: &str) -> Vec<String> {
        let area = AREA.replace(
            "\n## Non-goals",
            &format!("- **VAULT-3:** {text}\n  Check: review.\n\n## Non-goals"),
        );
        warnings_only(name, &area)
    }

    #[test]
    fn a_requirement_may_give_one_example() {
        let one = AREA.replace(
            "  Check: demonstration, the manual lock test",
            "  Example: fast, as in a fast unlock.\n  Check: demonstration, the manual lock test",
        );
        assert_ne!(one, AREA);
        assert_eq!(warnings_only("example", &one), Vec::<String>::new());
        let two = one.replace(
            "  Example: fast, as in a fast unlock.\n",
            "  Example: one.\n  Example: two.\n",
        );
        assert_eq!(
            problems("examples", &two),
            [
                "docs/specs/vault.md:22: VAULT-2: it has 2 `Example:` lines; a requirement has at most one."
            ]
        );
    }

    #[test]
    fn an_area_past_700_words_is_told_to_split_by_subject() {
        let long = format!("The vault keeps secrets.{}", " And more.".repeat(320));
        assert_eq!(
            warnings_only("near", &AREA.replace("The vault keeps secrets.", &long)),
            [
                "docs/specs/vault.md:8: the spec has 706 words, near the limit of 800. \
                 Split it by subject rather than trimming it."
            ]
        );
        let history = format!(
            "- 2026-12-21: first recorded,{} (#1).\n",
            " and more".repeat(300)
        );
        assert_eq!(
            warnings_only("near-history", &with_history(AREA, &history)),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_repository_adds_its_own_vague_words() {
        let area = AREA.replace(
            "\n## Non-goals",
            "- **VAULT-3:** The vault MUST be snappy.\n  Check: review.\n\
             - **VAULT-4:** The vault MUST lock as needed.\n  Check: review.\n\n## Non-goals",
        );
        let dir = repository(
            "own-words",
            &[
                ("docs/specs/vault.md", &area),
                ("docs/specs/vague-words.txt", "  snappy \n\nAs needed\n"),
            ],
        );
        let outcome = outcome(&dir, &Inputs::default());
        assert_eq!(outcome.problems, []);
        assert_eq!(
            without_metadata(&outcome.warnings),
            [
                "docs/specs/vault.md:24: VAULT-3 says \"snappy\" with no number in the same \
                 sentence; say how much, so a test can show it.",
                "docs/specs/vault.md:26: VAULT-4 says \"As needed\" with no number in the \
                 same sentence; say how much, so a test can show it.",
            ]
        );
        std::fs::remove_file(dir.join("docs/specs/vague-words.txt")).unwrap();
        std::fs::create_dir(dir.join("docs/specs/vague-words.txt")).unwrap();
        assert!(matches!(
            tend::check(&dir, &Inputs::default()),
            Err(Error::Read { .. })
        ));
    }

    #[test]
    fn a_number_counts_only_in_the_vague_words_sentence() {
        assert_eq!(
            vague_warnings(
                "sentence",
                "The vault MUST be fast. It MUST keep version 1."
            ),
            [
                "docs/specs/vault.md:24: VAULT-3 says \"fast\" with no number in the same \
                 sentence; say how much, so a test can show it."
            ]
        );
        assert_eq!(
            vague_warnings("same-sentence", "The vault MUST be fast, within 2 seconds."),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_requirement_opens_in_an_ears_form() {
        for good in [
            "¦tend¦ MUST warn.",
            "The vault MUST lock.",
            "When a key is stored, the vault MUST check it.",
            "While idle, ¦walk¦ SHOULD wait.",
            "If no list is given, the check MUST pass.",
            "If ¦a, b¦ is given, ¦tend¦ MAY warn.",
            "If a, b, or c is missing, ¦tend¦ MUST fail.",
            "If no list is given, the check MUST pass.",
            "The vault MUST lock, and ¦With x, y MUST¦ is quoted.",
        ] {
            assert!(ears_opening(&good.replace('¦', "`")), "{good}");
        }
        for bad in [
            "With ¦--base¦, ¦tend¦ MUST note it.",
            "Every area MUST name its paths.",
            "If a key is short ¦tend¦ MUST fail.",
            "In an audited repository, ¦tend¦ MUST fail.",
            "¦tend¦ and ¦walk¦ MUST agree.",
            "Then the vault MUST lock.",
            "Theirs MUST lock.",
            "When idle, every vault MUST lock.",
        ] {
            assert!(!ears_opening(&bad.replace('¦', "`")), "{bad}");
        }
        assert!(ears_opening("Nothing here says the keyword."));
        let area = AREA.replace(
            "\n## Non-goals",
            "- **VAULT-3:** With `--base`, `tend` MUST note it.\n  Check: review.\n\n## Non-goals",
        );
        let found = problems("ears", &area);
        assert!(
            found.iter().any(|problem| problem
                .contains("VAULT-3: its text before MUST, SHOULD, or MAY is in neither EARS form")),
            "{found:#?}"
        );
    }

    #[test]
    fn vague_words_match_whole_words_outside_code() {
        assert_eq!(
            vague_warnings(
                "whole",
                "The vault MUST serve breakfast, `fast_path`, and `fast` faster."
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            vague_warnings("case", "The fast-moving vault MUST lock."),
            [
                "docs/specs/vault.md:24: VAULT-3 says \"fast\" with no number in the same \
                 sentence; say how much, so a test can show it."
            ]
        );
    }

    #[test]
    fn an_area_names_its_type_and_sources() {
        let dir = repository("metadata", &[("docs/specs/vault.md", AREA)]);
        let outcome = outcome(&dir, &Inputs::default());
        assert_eq!(outcome.warnings, []);
        assert_eq!(outcome.rows.len(), 2);
        assert_eq!(outcome.rows[0].kind, "security");
        assert_eq!(outcome.rows[0].sources, ["GDPR"]);
        assert_eq!(
            outcome.rows[1].rationale,
            ["https://example.com/vault/docs/decisions/locking.md"]
        );
        assert_eq!(outcome.rows[1].method, "demonstration");
    }

    #[test]
    fn a_requirement_overrides_its_areas_type_and_source() {
        let area = AREA.replace(
            "  Test: `vault::tests::short_keys_are_refused`",
            "  Type: privacy\n  Source: ISO 27001, SOC 2\n  Test: `vault::tests::short_keys_are_refused`",
        );
        let dir = repository("override", &[("docs/specs/vault.md", &area)]);
        let outcome = outcome(&dir, &Inputs::default());
        assert_eq!(outcome.problems, []);
        assert_eq!(outcome.warnings, []);
        assert_eq!(outcome.rows[0].kind, "privacy");
        assert_eq!(outcome.rows[0].sources, ["ISO 27001", "SOC 2"]);
        assert_eq!(outcome.rows[0].method, "test");
        assert_eq!(outcome.rows[1].kind, "security");
    }

    #[test]
    fn a_type_off_the_list_or_a_second_override_fails() {
        let found = warnings_only(
            "type-off",
            &AREA.replace("type: security", "type: Security"),
        );
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(
            found[0].starts_with("docs/specs/vault.md:5: type is \"Security\"; it is one of"),
            "{found:#?}"
        );
        let twice = AREA.replace(
            "  Test: `vault::tests::short_keys_are_refused`",
            "  Type: privacy\n  Type: secret\n  Source: a\n  Source: b\n  Test: `vault::tests::short_keys_are_refused`",
        );
        let found = warnings_only("type-twice", &twice);
        assert_eq!(found.len(), 3, "{found:#?}");
        assert!(
            found[0].contains("VAULT-1: its `Type:` is \"secret\""),
            "{found:#?}"
        );
        assert!(
            found[1].contains("VAULT-1: it has two `Type:` lines"),
            "{found:#?}"
        );
        assert!(
            found[2].contains("VAULT-1: it has two `Source:` lines"),
            "{found:#?}"
        );
        // Outside an audited repository they warn in every release (AUDITED-8).
        assert!(found.iter().all(|warning| !warning.contains("v0.5.0")));
    }

    #[test]
    fn an_area_without_type_or_sources_warns() {
        let bare = AREA.replace("type: security\nsources: [GDPR]\n", "");
        let found = warnings_only("bare-metadata", &bare);
        assert_eq!(found.len(), 2, "{found:#?}");
        assert!(found[0].contains("the spec has no `type`"), "{found:#?}");
        assert!(found[1].contains("the spec has no `sources`"), "{found:#?}");
        let empty = AREA.replace("sources: [GDPR]", "sources: []");
        let found = warnings_only("empty-sources", &empty);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(found[0].starts_with("docs/specs/vault.md:6: the spec has no `sources`"));
        let overridden = bare.replace(
            "  Test: `vault::tests::short_keys_are_refused`",
            "  Type: privacy\n  Source: GDPR\n  Test: `vault::tests::short_keys_are_refused`",
        );
        assert_eq!(warnings_only("overridden", &overridden).len(), 2);
    }

    #[test]
    fn a_requirement_without_a_decision_link_warns() {
        let unlinked = AREA.replace(
            " ([keys](https://example.com/vault/docs/decisions/keys.md))",
            "",
        );
        assert_ne!(unlinked, AREA);
        assert_eq!(
            all_warnings("unlinked", &unlinked),
            [
                "docs/specs/vault.md:19: VAULT-1 links no decision record; link the one that \
                 explains it, in its sentences or on a `Why:` line."
            ]
        );
        let elsewhere = unlinked.replace(
            "short_keys_are_refused`\n",
            "short_keys_are_refused`\n  Why: [notes](https://example.com/vault/docs/notes.md)\n",
        );
        assert_eq!(all_warnings("elsewhere", &elsewhere).len(), 1);
        let why = unlinked.replace(
            "short_keys_are_refused`\n",
            "short_keys_are_refused`\n  Why: [keys](https://example.com/vault/docs/decisions/keys.md)\n",
        );
        assert_eq!(all_warnings("why", &why), Vec::<String>::new());
    }

    #[test]
    fn a_check_starts_with_its_method() {
        let review = AREA.replace("  Check: demonstration, the", "  Check: review of the");
        assert_eq!(
            all_warnings("review", &review),
            [
                "docs/specs/vault.md:22: VAULT-2: its `Check:` starts with its method: \
                 inspection, analysis, demonstration."
            ]
        );
        let inspection = AREA.replace(
            "  Check: demonstration, the",
            "  Check: *Inspection* of the",
        );
        assert_eq!(
            all_warnings("inspection", &inspection),
            Vec::<String>::new()
        );
    }

    #[test]
    fn metadata_lines_are_outside_the_word_count() {
        let long = format!("The vault keeps secrets.{}", " And more.".repeat(342));
        let near = AREA.replace("The vault keeps secrets.", &long);
        let found = warnings_only("near-limit", &near);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(found[0].contains("the spec has 750 words"), "{found:#?}");
        let why = near.replace(
            "short_keys_are_refused`\n",
            "short_keys_are_refused`\n  Type: privacy\n  Source: one two three\n  Why: [keys](https://example.com/vault/docs/decisions/keys.md) four five six seven\n",
        );
        let found = warnings_only("near-limit-metadata", &why);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(found[0].contains("the spec has 750 words"), "{found:#?}");
    }

    #[test]
    fn links_into_the_requirements_must_resolve() {
        let dir = repository(
            "links",
            &[
                ("docs/specs/vault.md", AREA),
                (
                    "README.md",
                    "[vault](docs/specs/vault.md) [gone](docs/specs/gone.md)\n\n> **Status: working.**\n",
                ),
            ],
        );
        assert_one(
            &strings(&outcome(&dir, &Inputs::default()).problems),
            "README.md:1: the link to docs/specs/gone.md leads nowhere",
        );
    }
    #[test]
    fn vector_lines_are_not_requirement_text() {
        let cited = AREA.replace(
            "  Check: demonstration, the manual lock test",
            "  Vector: vault/one. It is fast. When so, it isn't.\n  Vector: vault/two\n  Check: demonstration, the manual lock test",
        );
        assert_ne!(cited, AREA);
        let found = problems("vector-lines", &cited);
        assert!(
            found.iter().all(|w| w.contains(": the citation ")),
            "only the citations' own findings: {found:#?}"
        );
        // Each citation names a format with no manifest (VECTORS-12), outside a format spec
        // (VECTORS-17).
        assert_eq!(found.len(), 4, "{found:#?}");
    }
}
