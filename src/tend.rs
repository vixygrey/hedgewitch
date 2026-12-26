//! `tend`: checks a repository's decision records and specs from inside its own
//! checkout, and writes the records' index (decisions/tend.md).
//!
//! The format is the one Muniment's `decision-records.md` sets: one file per topic in
//! `docs/decisions/`, with frontmatter, a decision paragraph, four sections, and at most
//! 250 words without History. [`check`] reports every way a repository breaks it, and
//! [`write_index`] writes the topic table its index holds. Requirement areas are checked in
//! [`crate::requirements`].

use std::fmt;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::requirements::{self, Inputs, SPEC_DIRS};

/// Where decision records live, from the repository's root.
pub const DECISIONS: &str = "docs/decisions";
/// The index of the decision records, from the repository's root.
pub const INDEX: &str = "docs/decisions/README.md";
/// The template a new record is copied from, which isn't a record.
const TEMPLATE: &str = "_template.md";
/// The most words a record may have, without frontmatter and History.
pub const WORD_LIMIT: usize = 250;
/// The most a record with a reason in its frontmatter's `long` may have (TEND-7).
pub const LONG_WORD_LIMIT: usize = 400;
/// The most options a record may list.
pub const MAX_OPTIONS: usize = 3;
/// The line before the topic table in the index.
pub const TOPICS_START: &str = "<!-- tend:topics -->";
/// The line after the topic table in the index.
pub const TOPICS_END: &str = "<!-- /tend:topics -->";
/// Where every index outside Muniment links, for the estate-wide records.
const MUNIMENT_DECISIONS: &str = "https://github.com/vixygrey/muniment/";
/// A record's sections, in order.
const SECTIONS: [&str; 4] = ["Decision", "Options considered", "Consequences", "History"];
/// What `tend --migrate` writes where a person has yet to write something (decisions/tend-migrate.md).
pub const TO_BE_WRITTEN: &str = "(to be written";
/// The most sentences a decision paragraph may have.
pub const PARAGRAPH_SENTENCES: usize = 3;
/// The most words a decision paragraph may have.
pub const PARAGRAPH_WORDS: usize = 60;

/// One way the repository breaks the format, at a line of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// The file, from the repository's root.
    pub path: String,
    /// The line, counting from 1.
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // A problem with a commit, rather than a file, has no line (ANCHORED-6).
        if self.line == 0 {
            write!(f, "{}: {}", self.path, self.message)
        } else {
            write!(f, "{}:{}: {}", self.path, self.line, self.message)
        }
    }
}

/// What [`check`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// How many decision records the repository has.
    pub records: usize,
    /// How many specs the repository has.
    pub areas: usize,
    /// Every problem, by file and then line.
    pub problems: Vec<Problem>,
    /// What tend warns about without failing, by file and then line.
    pub warnings: Vec<Problem>,
    /// A traceability matrix row for each requirement it could read.
    pub rows: Vec<crate::matrix::Row>,
    /// With a base, a note for each requirement whose tests the change touches, by area and
    /// then line; notes never change the exit status (decisions/touched-tests.md).
    pub notes: Vec<Problem>,
}

/// What [`write_index`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Written {
    /// The topic table changed.
    Updated,
    /// The topic table was already what it should be.
    Current,
    /// There is no index, or it has no place for the table; [`check`] says what to do.
    Nowhere,
}

/// Why `tend` couldn't finish, as opposed to a problem it found.
#[derive(Debug)]
pub enum Error {
    /// git couldn't run, or refused, for example outside a git repository.
    Git { args: String, detail: String },
    /// A file couldn't be read.
    Read { path: PathBuf, source: io::Error },
    /// The index couldn't be written.
    Write { path: PathBuf, source: io::Error },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Git { args, detail } => write!(
                f,
                "`git {args}` failed: {detail}. tend reads a git checkout; run it inside one, \
                 with git installed."
            ),
            Self::Read { path, source } => write!(
                f,
                "couldn't read {}: {source}. Check that it exists and is readable.",
                path.display()
            ),
            Self::Write { path, source } => write!(
                f,
                "couldn't write {}: {source}. Check that it is writable.",
                path.display()
            ),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Git { .. } => None,
            Self::Read { source, .. } | Self::Write { source, .. } => Some(source),
        }
    }
}

/// Checks the repository at `root`: its decision records, their index, its specs,
/// and every link into `docs/decisions/` or `docs/specs/` from its Markdown. `inputs`
/// give the anchored areas' checks what they need. Changes nothing.
pub fn check(root: &Path, inputs: &Inputs) -> Result<Outcome, Error> {
    let repository = Repository::read(root)?;
    let mut problems = Vec::new();
    let mut notes = Vec::new();
    let records = repository.records(&mut problems, &mut notes);
    if let Some(index) = &repository.index {
        problems.extend(index_problems(index, &records, repository.is_muniment));
    } else if !repository.record_paths.is_empty() {
        problems.push(Problem {
            path: INDEX.to_string(),
            line: 1,
            message: format!(
                "the decision records have no index. Create it with the lines {TOPICS_START} and \
                 {TOPICS_END}, then run `hedgewitch tend --index`."
            ),
        });
    }
    let mut warnings = Vec::new();
    let mut rows = Vec::new();
    let profile = crate::audited::profile(root, &repository.files, &mut problems)?;
    let known = requirements::check(
        root,
        &repository.area_paths,
        inputs,
        &mut problems,
        &mut warnings,
        &mut rows,
        &mut notes,
        &profile,
    )?;
    crate::threats::check(root, &repository.files, &known, &mut problems)?;
    crate::audited::check(root, &repository.files, &profile, &mut problems)?;
    let searched: Vec<String> = (repository.record_paths.iter())
        .chain(&repository.area_paths)
        .cloned()
        .collect();
    crate::glossary::check(
        root,
        &repository.files,
        &searched,
        &mut problems,
        &mut warnings,
    )?;
    crate::vectors::check(root, &repository.files, &mut problems, &mut warnings);
    crate::history_lines::check(
        root,
        &repository.record_paths,
        &repository.area_paths,
        &mut problems,
    )?;
    crate::status::check(root, &repository.files, &mut problems)?;
    crate::placement::check(root, &mut warnings)?;
    crate::design::check(root, &repository.files, &mut problems, &mut warnings)?;
    for path in repository.markdown() {
        let text = read(root, path)?;
        problems.extend(link_problems(root, path, &text));
    }
    problems.sort_by(|a, b| (&a.path, a.line).cmp(&(&b.path, b.line)));
    warnings.sort_by(|a, b| (&a.path, a.line).cmp(&(&b.path, b.line)));
    Ok(Outcome {
        records: repository.record_paths.len(),
        areas: repository.area_paths.len(),
        problems,
        warnings,
        rows,
        notes,
    })
}

/// Writes the topic table into the index, from the records that can be read.
pub fn write_index(root: &Path) -> Result<Written, Error> {
    let repository = Repository::read(root)?;
    let records = repository.records(&mut Vec::new(), &mut Vec::new());
    let Some(index) = &repository.index else {
        return Ok(Written::Nowhere);
    };
    let Some(table) = table_span(&index.text) else {
        return Ok(Written::Nowhere);
    };
    let wanted = topic_table(&records);
    if index.text[table.clone()] == wanted {
        return Ok(Written::Current);
    }
    let mut text = index.text.clone();
    text.replace_range(table, &wanted);
    let path = root.join(INDEX);
    std::fs::write(&path, text).map_err(|source| Error::Write { path, source })?;
    Ok(Written::Updated)
}

/// Every file git tracks or would track, from the root, that is still there, sorted.
pub(crate) fn files(root: &Path) -> Result<Vec<String>, Error> {
    let listed = git(
        root,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
    )?;
    let mut files = Vec::new();
    for path in listed.split('\0').filter(|path| !path.is_empty()) {
        // A file deleted from the working tree but not yet from the index isn't there to
        // check; it is gone from the change being checked.
        match std::fs::symlink_metadata(root.join(path)) {
            Ok(_) => files.push(path.to_string()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(source) => {
                return Err(Error::Read {
                    path: root.join(path),
                    source,
                });
            }
        }
    }
    // A draft stands in for its path, whether or not the file is there (DRAFT-1).
    files.extend(crate::draft::path());
    files.sort();
    files.dedup();
    Ok(files)
}

/// The repository, as git lists it.
struct Repository {
    root: PathBuf,
    /// Every file git tracks or would track, from the root, that is still there.
    files: Vec<String>,
    /// The decision records' paths, sorted.
    record_paths: Vec<String>,
    /// The specs' paths, sorted.
    area_paths: Vec<String>,
    index: Option<Index>,
    /// Whether this is Muniment, the one repository with estate-wide records.
    is_muniment: bool,
}

struct Index {
    text: String,
}

/// What the index needs from one record.
struct Record {
    stem: String,
    title: String,
    area: String,
    scope: String,
    status: String,
}

impl Repository {
    fn read(root: &Path) -> Result<Self, Error> {
        let files = files(root)?;
        let record_paths = files
            .iter()
            .filter(|path| is_record_path(path))
            .cloned()
            .collect();
        let area_paths = files
            .iter()
            .filter(|path| requirements::is_area_path(path))
            .cloned()
            .collect();
        let index = if files.iter().any(|path| path == INDEX) {
            Some(Index {
                text: read(root, INDEX)?,
            })
        } else {
            None
        };
        let is_muniment = origin(root)?.is_some_and(|url| is_muniment_url(&url));
        Ok(Self {
            root: root.to_path_buf(),
            files,
            record_paths,
            area_paths,
            index,
            is_muniment,
        })
    }

    /// Reads every record, adding what is wrong with each to `problems`, and returns those
    /// that can go in the index.
    fn records(&self, problems: &mut Vec<Problem>, notes: &mut Vec<Problem>) -> Vec<Record> {
        let mut records = Vec::new();
        for path in &self.record_paths {
            let text = match read(&self.root, path) {
                Ok(text) => text,
                Err(error) => {
                    problems.push(Problem {
                        path: path.clone(),
                        line: 1,
                        message: error.to_string(),
                    });
                    continue;
                }
            };
            if let Some(record) = parse_record(path, &text, self.is_muniment, problems, notes) {
                records.push(record);
            }
        }
        records
    }

    fn markdown(&self) -> impl Iterator<Item = &String> {
        self.files.iter().filter(|path| path.ends_with(".md"))
    }
}

/// Whether `path` is a decision record: a Markdown file directly in `docs/decisions/`, other
/// than the index and the template.
pub(crate) fn is_record_path(path: &str) -> bool {
    path.strip_prefix(DECISIONS)
        .and_then(|rest| rest.strip_prefix('/'))
        .is_some_and(|name| {
            !name.contains('/') && name.ends_with(".md") && name != "README.md" && name != TEMPLATE
        })
}

/// Whether `url` is Muniment's on GitHub, over HTTPS or SSH.
fn is_muniment_url(url: &str) -> bool {
    let url = url.trim().trim_end_matches('/');
    let url = url.strip_suffix(".git").unwrap_or(url);
    url.ends_with("github.com/vixygrey/muniment") || url.ends_with("github.com:vixygrey/muniment")
}

/// The URL of the repository's `origin` remote, or nothing when it has none.
pub(crate) fn origin(root: &Path) -> Result<Option<String>, Error> {
    let args = ["config", "--get", "remote.origin.url"];
    let output = run_git(root, &args)?;
    match output.status.code() {
        Some(0) => Ok(Some(
            String::from_utf8_lossy(&output.stdout).trim().to_string(),
        )),
        // git config --get exits 1 when the key isn't set.
        Some(1) => Ok(None),
        _ => Err(Error::Git {
            args: args.join(" "),
            detail: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        }),
    }
}

pub(crate) fn run_git(root: &Path, args: &[&str]) -> Result<std::process::Output, Error> {
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|error| Error::Git {
            args: args.join(" "),
            detail: error.to_string(),
        })
}

pub(crate) fn git(root: &Path, args: &[&str]) -> Result<String, Error> {
    let output = run_git(root, args)?;
    if !output.status.success() {
        return Err(Error::Git {
            args: args.join(" "),
            detail: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    String::from_utf8(output.stdout).map_err(|_| Error::Git {
        args: args.join(" "),
        detail: "it printed a path that isn't UTF-8".to_string(),
    })
}

pub(crate) fn read(root: &Path, path: &str) -> Result<String, Error> {
    if let Some(text) = crate::draft::text(path) {
        return Ok(text);
    }
    let path = root.join(path);
    std::fs::read_to_string(&path).map_err(|source| Error::Read { path, source })
}

/// Collects a record's problems, and returns what the index needs when the record has a
/// title and its frontmatter.
fn parse_record(
    path: &str,
    text: &str,
    is_muniment: bool,
    problems: &mut Vec<Problem>,
    notes: &mut Vec<Problem>,
) -> Option<Record> {
    let mut problem = |line: usize, message: String| {
        problems.push(Problem {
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
            format!("{name} isn't a topic name: use lowercase words joined by hyphens."),
        );
    }
    let Some((front, body, body_line)) = split_frontmatter(text) else {
        problem(
            1,
            "the record has no frontmatter. Start it with `status`, `date`, `area`, and \
             `scope` between two `---` lines, as _template.md does."
                .to_string(),
        );
        return None;
    };
    let mut status = None;
    let mut date = None;
    let mut area = None;
    let mut scope = None;
    let mut long = None;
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
            "status" => &mut status,
            "date" => &mut date,
            "area" => &mut area,
            "scope" => &mut scope,
            "long" => &mut long,
            // The audited record names its areas' default sources (AUDITED-2), and the day its
            // releases owe evidence from (AUDITED-10).
            "sources" | "adopted" if path == crate::audited::AUDITED => continue,
            _ => {
                problem(
                    number,
                    format!(
                        "frontmatter has no key {key:?}; the keys are status, area, scope, and long."
                    ),
                );
                continue;
            }
        };
        if slot.is_some() {
            problem(number, format!("frontmatter sets {key} twice."));
            continue;
        }
        if value.is_empty() {
            problem(number, format!("frontmatter's {key} is empty."));
        }
        *slot = Some((number, value.to_string()));
    }
    for (key, slot) in [("status", &status), ("area", &area), ("scope", &scope)] {
        if slot.is_none() {
            problem(1, format!("frontmatter has no {key}."));
        }
    }
    if let Some((line, value)) = &status
        && value != "proposed"
        && value != "accepted"
    {
        problem(
            *line,
            format!("status is {value:?}; it is proposed or accepted."),
        );
    }
    if let Some((line, value)) = &scope {
        match value.as_str() {
            "repo" => {}
            "estate" if is_muniment => {}
            "estate" => problem(
                *line,
                "scope is estate, but estate-wide records live only in Muniment; link to \
                 Muniment's record instead."
                    .to_string(),
            ),
            _ => problem(*line, format!("scope is {value:?}; it is repo or estate.")),
        }
    }

    for (offset, line) in text.lines().enumerate() {
        if line.contains(TO_BE_WRITTEN) {
            problem(
                offset + 1,
                "this was left for a person to write (tend --migrate or --adopt); write it."
                    .to_string(),
            );
        }
    }
    let blocks = blocks(body);
    let line_of = |offset: usize| body_line + body[..offset].matches('\n').count();
    let mut title = None;
    match blocks.first() {
        Some(Block {
            kind: Kind::Heading(HeadingLevel::H1, text),
            ..
        }) => title = Some(text.clone()),
        _ => problem(
            body_line,
            "the record doesn't start with its title, a `# ` heading.".to_string(),
        ),
    }
    for block in blocks.iter().skip(1) {
        if let Kind::Heading(HeadingLevel::H1, _) = block.kind {
            problem(
                line_of(block.start),
                "a record has one `# ` heading, its title.".to_string(),
            );
        }
    }
    match blocks.get(1) {
        Some(
            block @ Block {
                kind: Kind::Paragraph,
                ..
            },
        ) => {
            let paragraph = body[block.start..block.end].trim_end();
            if let Some(message) = paragraph_problem(paragraph)
                && !paragraph.contains(TO_BE_WRITTEN)
            {
                problem(line_of(block.start), message);
            }
        }
        _ => problem(
            body_line,
            "the decision paragraph comes right after the title: what is chosen, over what, why, \
             and the cost."
                .to_string(),
        ),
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
    let history_start = sections
        .iter()
        .find(|(_, block)| matches!(&block.kind, Kind::Heading(_, text) if text == "History"))
        .map_or(body.len(), |(_, block)| block.start);
    if names == SECTIONS {
        if sections[0].0 != 2 {
            problem(
                line_of(blocks[2].start),
                "only the decision paragraph goes between the title and `## Decision`.".to_string(),
            );
        }
        let section = |n: usize| {
            let end = sections.get(n + 1).map_or(blocks.len(), |(i, _)| *i);
            (sections[n].1, &blocks[sections[n].0 + 1..end])
        };
        let (heading, options) = section(1);
        match only_list(options) {
            Some(items) => {
                if items.is_empty() || items.len() > MAX_OPTIONS {
                    problem(
                        line_of(heading.start),
                        format!(
                            "a record considers 1 to {MAX_OPTIONS} options; this one lists {}.",
                            items.len()
                        ),
                    );
                }
                let chosen = items
                    .iter()
                    .filter(|item| body[item.0..item.1].contains("(chosen)"))
                    .count();
                if chosen != 1 {
                    problem(
                        line_of(heading.start),
                        format!("exactly one option is marked (chosen); {chosen} are.",),
                    );
                }
            }
            None => problem(
                line_of(heading.start),
                "`## Options considered` holds one list, an item for each option.".to_string(),
            ),
        }
        let (heading, history) = section(3);
        match only_list(history) {
            Some(items) if !items.is_empty() => {
                for item in items {
                    let text = list_item_text(&body[item.0..item.1]);
                    let dated = text
                        .split_once(": ")
                        .is_some_and(|(date, rest)| is_date(date) && !rest.trim().is_empty());
                    if !dated {
                        problem(
                            line_of(item.0),
                            "each History line starts with its date, `YYYY-MM-DD: `, then \
                             what changed."
                                .to_string(),
                        );
                    }
                }
            }
            _ => problem(
                line_of(heading.start),
                "`## History` holds one list, a dated line for each change.".to_string(),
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
                "the sections are `## Decision`, `## Options considered`, `## Consequences`, \
                 and `## History`, in that order, and no others; this record has {}.",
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
    // A reason in `long` raises the limit, and is printed for review; an empty one fails
    // as every empty key does (TEND-7, TEND-16).
    let limit = match &long {
        Some((line, reason)) if !reason.is_empty() => {
            notes.push(Problem {
                path: path.to_string(),
                line: *line,
                message: format!("long: {reason}"),
            });
            LONG_WORD_LIMIT
        }
        _ => WORD_LIMIT,
    };
    let words = count_words(&body[..history_start]);
    if words > limit {
        problem(
            body_line,
            format!(
                "the record has {words} words without frontmatter and History; the limit is \
                 {limit}{}.",
                if limit == WORD_LIMIT {
                    ", or 400 with a reason in the frontmatter's `long`"
                } else {
                    ""
                }
            ),
        );
    }

    Some(Record {
        stem: stem.to_string(),
        title: title?,
        area: area?.1,
        scope: scope?.1,
        status: status?.1,
    })
}

/// Whether `stem` is lowercase words joined by hyphens.
pub(crate) fn is_topic_name(stem: &str) -> bool {
    !stem.is_empty()
        && stem.split('-').all(|word| {
            !word.is_empty()
                && word
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

/// Splits frontmatter from the body, returning the frontmatter's lines, the body, and the
/// body's first line number.
pub(crate) fn split_frontmatter(text: &str) -> Option<(&str, &str, usize)> {
    let rest = text.strip_prefix("---\n")?;
    let mut offset = 0;
    for (n, line) in rest.split_inclusive('\n').enumerate() {
        if line.trim_end_matches('\n') == "---" {
            return Some((&rest[..offset], &rest[offset + line.len()..], n + 3));
        }
        offset += line.len();
    }
    None
}

/// What is wrong with the decision paragraph, if anything.
fn paragraph_problem(paragraph: &str) -> Option<String> {
    let sentences = count_sentences(paragraph);
    if sentences > PARAGRAPH_SENTENCES {
        return Some(format!(
            "the decision paragraph has {sentences} sentences; it has at most \
             {PARAGRAPH_SENTENCES}: what is chosen, over what, why, and the cost."
        ));
    }
    let words = count_words(paragraph);
    if words > PARAGRAPH_WORDS {
        return Some(format!(
            "the decision paragraph has {words} words; it has at most {PARAGRAPH_WORDS}."
        ));
    }
    if !paragraph.ends_with(['.', '!', '?']) {
        return Some("the decision paragraph ends with a full stop.".to_string());
    }
    None
}

/// The sentences in `text`: each ends with `.`, `!`, or `?`, perhaps before a closing mark,
/// at the end or before whitespace and a capital letter, digit, or mark that can start one.
/// So "e.g. the" doesn't end a sentence.
pub fn count_sentences(text: &str) -> usize {
    let chars: Vec<char> = text.trim().chars().collect();
    let mut count = 0;
    let mut i = 0;
    while i < chars.len() {
        if matches!(chars[i], '.' | '!' | '?') {
            let mut j = i + 1;
            while j < chars.len()
                && matches!(chars[j], ')' | '"' | '\'' | '`' | '*' | '_' | '”' | '’')
            {
                j += 1;
            }
            if j == chars.len() {
                count += 1;
            } else if chars[j].is_whitespace() {
                let mut k = j;
                while k < chars.len() && chars[k].is_whitespace() {
                    k += 1;
                }
                if k < chars.len()
                    && (chars[k].is_uppercase()
                        || chars[k].is_ascii_digit()
                        || matches!(chars[k], '`' | '"' | '*' | '_' | '[' | '(' | '“'))
                {
                    count += 1;
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    count
}

/// `text` split into its sentences, at the ends [`count_sentences`] counts; what follows the
/// last end, if anything, is a sentence too.
pub fn sentences(text: &str) -> Vec<&str> {
    let text = text.trim();
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut found = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < chars.len() {
        if matches!(chars[i].1, '.' | '!' | '?') {
            let mut j = i + 1;
            while j < chars.len()
                && matches!(chars[j].1, ')' | '"' | '\'' | '`' | '*' | '_' | '”' | '’')
            {
                j += 1;
            }
            let end = chars.get(j).map_or(text.len(), |(at, _)| *at);
            let ends = j == chars.len()
                || (chars[j].1.is_whitespace() && {
                    let mut k = j;
                    while k < chars.len() && chars[k].1.is_whitespace() {
                        k += 1;
                    }
                    k < chars.len()
                        && (chars[k].1.is_uppercase()
                            || chars[k].1.is_ascii_digit()
                            || matches!(chars[k].1, '`' | '"' | '*' | '_' | '[' | '(' | '“'))
                });
            if ends {
                found.push(text[start..end].trim());
                start = end;
            }
            i = j;
        } else {
            i += 1;
        }
    }
    if !text[start..].trim().is_empty() {
        found.push(text[start..].trim());
    }
    found
}

/// The words in `text`: whitespace-separated tokens with a letter or digit in them.
pub fn count_words(text: &str) -> usize {
    text.split_whitespace()
        .filter(|token| token.chars().any(char::is_alphanumeric))
        .count()
}

/// The release from which a rule made stricter in this one fails; until then it warns
/// (TEND-15).
pub(crate) const STRICT_FROM: &str = "v0.7.0";

/// A stricter rule's message, as the warning it is until [`STRICT_FROM`].
pub(crate) fn staged(message: String) -> String {
    format!("{message} This warns until {STRICT_FROM}, then fails.")
}

/// Whether `text` is a real date, written `YYYY-MM-DD`.
pub(crate) fn is_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let number = |range: std::ops::Range<usize>| {
        let part = &text[range];
        if part.bytes().all(|b| b.is_ascii_digit()) {
            part.parse::<u32>().ok()
        } else {
            None
        }
    };
    let (Some(year), Some(month), Some(day)) = (number(0..4), number(5..7), number(8..10)) else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

/// A top-level block of a Markdown document.
pub(crate) struct Block {
    pub(crate) kind: Kind,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

pub(crate) enum Kind {
    /// A heading, and its text.
    Heading(HeadingLevel, String),
    Paragraph,
    /// A list, and each item's source range.
    List(Vec<(usize, usize)>),
    Other,
}

fn parser(text: &str) -> Parser<'_> {
    Parser::new_ext(text, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH)
}

/// The top-level blocks of `text`, in order.
pub(crate) fn blocks(text: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut depth = 0usize;
    let mut item_start = 0;
    for (event, range) in parser(text).into_offset_iter() {
        match event {
            Event::Start(tag) => {
                if depth == 0 {
                    let kind = match tag {
                        Tag::Heading { level, .. } => Kind::Heading(level, String::new()),
                        Tag::Paragraph => Kind::Paragraph,
                        Tag::List(_) => Kind::List(Vec::new()),
                        _ => Kind::Other,
                    };
                    blocks.push(Block {
                        kind,
                        start: range.start,
                        end: range.end,
                    });
                } else if depth == 1 && matches!(tag, Tag::Item) {
                    item_start = range.start;
                }
                depth += 1;
            }
            Event::End(tag) => {
                depth = depth.saturating_sub(1);
                if let (
                    1,
                    TagEnd::Item,
                    Some(Block {
                        kind: Kind::List(items),
                        ..
                    }),
                ) = (depth, tag, blocks.last_mut())
                {
                    items.push((item_start, range.end));
                }
            }
            Event::Text(text) | Event::Code(text) => {
                if let Some(Block {
                    kind: Kind::Heading(_, heading),
                    ..
                }) = blocks.last_mut()
                    && depth > 0
                {
                    heading.push_str(&text);
                }
            }
            _ if depth == 0 => blocks.push(Block {
                kind: Kind::Other,
                start: range.start,
                end: range.end,
            }),
            _ => {}
        }
    }
    blocks
}

/// The items of the only block in a section, when that block is a list.
pub(crate) fn only_list(section: &[Block]) -> Option<&[(usize, usize)]> {
    match section {
        [
            Block {
                kind: Kind::List(items),
                ..
            },
        ] => Some(items),
        _ => None,
    }
}

/// A list item's text, without its marker.
pub(crate) fn list_item_text(source: &str) -> &str {
    let source = source.trim_start();
    let marker = source.find(char::is_whitespace).unwrap_or(source.len());
    source[marker..].trim_start()
}

/// The byte range between the index's markers, when both are there, in order.
fn table_span(text: &str) -> Option<std::ops::Range<usize>> {
    let start = line_start(text, TOPICS_START, 0)? + TOPICS_START.len() + 1;
    let end = line_start(text, TOPICS_END, start)?;
    Some(start..end)
}

/// Where the first line from `from` that is exactly `line` starts.
pub(crate) fn line_start(text: &str, line: &str, from: usize) -> Option<usize> {
    let mut offset = from;
    for candidate in text[from..].split_inclusive('\n') {
        if candidate.trim_end_matches('\n') == line
            && (offset == 0 || text[..offset].ends_with('\n'))
        {
            return Some(offset);
        }
        offset += candidate.len();
    }
    None
}

/// The topic table, as it goes between the markers.
fn topic_table(records: &[Record]) -> String {
    if records.is_empty() {
        return "\nNo decision records yet.\n\n".to_string();
    }
    let cell = |text: &str| text.replace('|', "\\|");
    let mut table =
        String::from("\n| Topic | Area | Scope | Status |\n| :--- | :--- | :--- | :--- |\n");
    for record in records {
        let mut status = record.status.clone();
        if let Some(first) = status.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        table.push_str(&format!(
            "| [{}]({}.md) | {} | {} | {} |\n",
            cell(&record.title),
            record.stem,
            cell(&record.area),
            cell(&record.scope),
            cell(&status)
        ));
    }
    table.push('\n');
    table
}

/// What is wrong with the index.
fn index_problems(index: &Index, records: &[Record], is_muniment: bool) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut problem = |line: usize, message: String| {
        problems.push(Problem {
            path: INDEX.to_string(),
            line,
            message,
        });
    };
    match table_span(&index.text) {
        None => problem(
            1,
            format!(
                "the index has no place for its topic table. Add a line {TOPICS_START} and, after \
                 it, a line {TOPICS_END}, then run `hedgewitch tend --index`."
            ),
        ),
        Some(span) => {
            if index.text[span.clone()] != topic_table(records) {
                problem(
                    index.text[..span.start].matches('\n').count(),
                    "the topic table is out of date; run `hedgewitch tend --index`.".to_string(),
                );
            }
        }
    }
    if !is_muniment {
        let links_muniment = parser(&index.text).any(|event| {
            matches!(event, Event::Start(Tag::Link { dest_url, .. })
                if dest_url.starts_with(MUNIMENT_DECISIONS) && dest_url.contains("/docs/decisions"))
        });
        if !links_muniment {
            problem(
                1,
                format!(
                    "the index doesn't link to Muniment's decision records, the estate-wide ones: \
                     {MUNIMENT_DECISIONS}tree/main/docs/decisions"
                ),
            );
        }
    }
    problems
}

/// The links in the Markdown file `path` that point into `docs/decisions/` or `docs/specs/`,
/// or `docs/requirements/` until v0.7.0, at nothing.
fn link_problems(root: &Path, path: &str, text: &str) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (event, range) in parser(text).into_offset_iter() {
        let (Event::Start(Tag::Link { dest_url, .. }) | Event::Start(Tag::Image { dest_url, .. })) =
            event
        else {
            continue;
        };
        let Some(target) = local_target(path, &dest_url) else {
            continue;
        };
        let inside = std::iter::once(DECISIONS)
            .chain(SPEC_DIRS)
            .any(|dir| target == Path::new(dir) || target.starts_with(dir));
        if inside && !root.join(&target).exists() {
            problems.push(Problem {
                path: path.to_string(),
                line: text[..range.start].matches('\n').count() + 1,
                message: format!(
                    "the link to {dest_url} leads nowhere: there is no {}.",
                    target.display()
                ),
            });
        }
    }
    problems
}

/// Where a link in the file `from` leads in the repository, from its root, or nothing for a
/// link elsewhere: to another site, to a heading in the same file, or above the root.
pub(crate) fn local_target(from: &str, dest: &str) -> Option<PathBuf> {
    if dest.is_empty() || dest.starts_with('#') {
        return None;
    }
    if let Some(colon) = dest.find(':')
        && !dest[..colon].contains('/')
    {
        return None;
    }
    let dest = dest.split(['#', '?']).next().unwrap_or(dest);
    let dest = percent_decode(dest);
    let joined = match dest.strip_prefix('/') {
        Some(from_root) => PathBuf::from(from_root),
        None => Path::new(from)
            .parent()
            .unwrap_or(Path::new(""))
            .join(&dest),
    };
    let mut target = PathBuf::new();
    for component in joined.components() {
        match component {
            Component::Normal(part) => target.push(part),
            Component::ParentDir => {
                if !target.pop() {
                    return None;
                }
            }
            Component::CurDir | Component::RootDir | Component::Prefix(_) => {}
        }
    }
    Some(target)
}

/// `text` with each `%XX` escape decoded, or as written when that isn't UTF-8.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(byte)) => {
                decoded.push(byte);
                i += 3;
            }
            (byte, _) => {
                decoded.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8(decoded).unwrap_or_else(|_| text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::temp_dir;

    const RECORD: &str = "---
status: accepted
area: process
scope: repo
---

# Planting

The garden is sown in spring, rather than autumn, so the seedlings live. The cost is a later harvest.

## Decision

- Sow after the last frost.

## Options considered

- **Spring (chosen):** the seedlings live.
- **Autumn:** frost takes them.

## Consequences

- A later harvest.

## History

- 2026-12-18: first recorded (#1).
";

    const INDEX_TEXT: &str = "# Decision records

The estate-wide records are [Muniment's](https://github.com/vixygrey/muniment/tree/main/docs/decisions).

<!-- tend:topics -->
<!-- /tend:topics -->
";

    fn git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    /// A git repository holding `files`, with no commits.
    fn repository(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = temp_dir(&format!("tend-{name}"));
        git(&dir, &["init", "-q"]);
        for (path, text) in files {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        for (path, text) in crate::status::tests::FIXTURES {
            if !files.iter().any(|(listed, _)| *listed == path) {
                std::fs::write(dir.join(path), text).unwrap();
            }
        }
        dir
    }

    /// The messages `check` gives, after the index is written.
    fn messages(dir: &Path) -> Vec<String> {
        write_index(dir).unwrap();
        check(dir, &Inputs::default())
            .unwrap()
            .problems
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    fn one_record(name: &str, record: &str) -> Vec<String> {
        let dir = repository(
            name,
            &[
                ("docs/decisions/planting.md", record),
                ("docs/decisions/README.md", INDEX_TEXT),
            ],
        );
        messages(&dir)
    }

    fn assert_one(problems: &[String], wanted: &str) {
        assert!(
            problems.len() == 1 && problems[0].contains(wanted),
            "wanted one problem containing {wanted:?}, got {problems:#?}"
        );
    }

    #[test]
    fn a_record_in_the_format_passes() {
        let dir = repository(
            "good",
            &[
                ("docs/decisions/planting.md", RECORD),
                ("docs/decisions/README.md", INDEX_TEXT),
                ("docs/decisions/_template.md", "not a record"),
                (
                    "README.md",
                    "See [planting](docs/decisions/planting.md#history).\n\n> **Status: working.**\n",
                ),
            ],
        );
        assert_eq!(write_index(&dir).unwrap(), Written::Updated);
        assert_eq!(write_index(&dir).unwrap(), Written::Current);
        let outcome = check(&dir, &Inputs::default()).unwrap();
        assert_eq!(outcome.records, 1);
        assert_eq!(outcome.problems, []);
        let index = std::fs::read_to_string(dir.join(INDEX)).unwrap();
        assert!(
            index.contains(
                "<!-- tend:topics -->\n\n| Topic | Area | Scope | Status |\n\
                 | :--- | :--- | :--- | :--- |\n\
                 | [Planting](planting.md) | process | repo | Accepted |\n\n<!-- /tend:topics -->\n"
            ),
            "{index}"
        );
    }

    #[test]
    fn frontmatter_is_checked_key_by_key() {
        let record = RECORD
            .replace("status: accepted", "status: superseded")
            .replace("scope: repo", "scope: repo\nowner: me");
        let problems = one_record("frontmatter", &record);
        assert_eq!(problems.len(), 2, "{problems:#?}");
        assert!(problems[0].starts_with("docs/decisions/planting.md:2: status is \"superseded\""));
        assert!(
            problems[1]
                .starts_with("docs/decisions/planting.md:5: frontmatter has no key \"owner\"")
        );
    }

    #[test]
    fn a_record_without_frontmatter_or_a_key_fails() {
        let problems = one_record("no-frontmatter", RECORD.trim_start_matches("---\n"));
        assert_one(&problems, "planting.md:1: the record has no frontmatter");
        let problems = one_record("no-area", &RECORD.replace("area: process\n", ""));
        assert!(
            problems
                .iter()
                .any(|p| p.contains("frontmatter has no area")),
            "{problems:#?}"
        );
    }

    #[test]
    fn estate_records_belong_in_muniment_alone() {
        let record = RECORD.replace("scope: repo", "scope: estate");
        assert_one(
            &one_record("estate", &record),
            "planting.md:4: scope is estate, but estate-wide records live only in Muniment",
        );
        let dir = repository(
            "muniment",
            &[
                ("docs/decisions/planting.md", &record),
                (
                    "docs/decisions/README.md",
                    "<!-- tend:topics -->\n<!-- /tend:topics -->\n",
                ),
            ],
        );
        git(
            &dir,
            &[
                "remote",
                "add",
                "origin",
                "git@github.com:vixygrey/muniment.git",
            ],
        );
        assert_eq!(messages(&dir), Vec::<String>::new());
    }

    #[test]
    fn the_decision_paragraph_is_short() {
        let record = RECORD.replace(
            "The cost is a later harvest.",
            "The cost is a later harvest. Frost is rare in May. Snow is rarer.",
        );
        assert_one(
            &one_record("four-sentences", &record),
            "planting.md:9: the decision paragraph has 4 sentences; it has at most 3",
        );
        let record = RECORD.replace(
            "The cost is a later harvest.",
            &format!(
                "The cost is a later harvest, {}.",
                vec!["word"; 50].join(" ")
            ),
        );
        assert_one(
            &one_record("long-paragraph", &record),
            "has 69 words; it has at most 60",
        );
        let record = RECORD.replace("a later harvest.", "a later harvest");
        assert_one(&one_record("no-stop", &record), "ends with a full stop");
        // Written one sentence per line, the paragraph is the same paragraph.
        let record = RECORD.replace("live. The cost", "live.\nThe cost");
        assert_eq!(one_record("one-per-line", &record), Vec::<String>::new());
    }

    #[test]
    fn sentences_are_counted_at_their_ends() {
        assert_eq!(count_sentences("One. Two? Three!"), 3);
        assert_eq!(
            count_sentences("Tools, e.g. a spade, stay. `walk` reports."),
            2
        );
        assert_eq!(count_sentences("It runs `walk`. It costs 2 minutes."), 2);
        assert_eq!(count_sentences("Version 1.2 ships. 3 jobs run."), 2);
        assert_eq!(count_sentences("No full stop"), 0);
    }

    #[test]
    fn the_sections_come_in_order() {
        let record = RECORD.replace("## Consequences", "## Costs");
        assert_one(
            &one_record("sections", &record),
            "planting.md:20: the sections are `## Decision`, `## Options considered`",
        );
        let record = RECORD.replace("# Planting\n", "# Planting\n\nA preamble.\n");
        assert_one(
            &one_record("preamble", &record),
            ":11: only the decision paragraph goes between",
        );
        let record = RECORD.replace("## Decision\n", "## Decision\n\n# Again\n");
        assert_one(&one_record("two-titles", &record), "one `# ` heading");
    }

    #[test]
    fn options_are_one_to_three_with_one_chosen() {
        let record = RECORD.replace(
            "- **Autumn:** frost takes them.",
            "- **Autumn:** frost.\n- **Winter:** snow.\n- **Never:** nothing.",
        );
        assert_one(
            &one_record("four-options", &record),
            "1 to 3 options; this one lists 4",
        );
        let record = RECORD.replace(" (chosen)", "");
        assert_one(
            &one_record("none-chosen", &record),
            "one option is marked (chosen); 0 are",
        );
    }

    #[test]
    fn history_lines_start_with_a_date() {
        let record = RECORD.replace("- 2026-12-18: first", "- first");
        assert_one(
            &one_record("history", &record),
            "planting.md:26: each History line starts",
        );
        let record = RECORD.replace("\n- 2026-12-18: first recorded (#1).\n", "\nWritten.\n");
        assert_one(&one_record("history-prose", &record), "holds one list");
    }

    #[test]
    fn words_are_counted_without_frontmatter_and_history() {
        let decision = "- Sow after the last frost.";
        let used = count_words(
            &RECORD[RECORD.find("# Planting").unwrap()..RECORD.find("## History").unwrap()],
        );
        let filler = |n: usize| vec!["word"; n].join(" ");
        let at_limit = RECORD.replace(
            decision,
            &format!("{decision} {}", filler(WORD_LIMIT - used)),
        );
        assert_eq!(one_record("at-limit", &at_limit), Vec::<String>::new());
        let over = RECORD.replace(
            decision,
            &format!("{decision} {}", filler(WORD_LIMIT - used + 1)),
        );
        assert_one(&one_record("over-limit", &over), "has 251 words");
        let long_history = RECORD.replace("first written (#1).", &filler(400));
        assert_eq!(
            one_record("long-history", &long_history),
            Vec::<String>::new()
        );
        assert_eq!(count_words("a — `b` 📜 [c](d.md) 12"), 4);
    }

    #[test]
    fn a_long_record_names_its_reason() {
        let decision = "- Sow after the last frost.";
        let used = count_words(
            &RECORD[RECORD.find("# Planting").unwrap()..RECORD.find("## History").unwrap()],
        );
        let filler = |n: usize| vec!["word"; n].join(" ");
        let long = |reason: &str, words: usize| {
            RECORD
                .replace("scope: repo\n", &format!("scope: repo\nlong: {reason}\n"))
                .replace(decision, &format!("{decision} {}", filler(words - used)))
        };
        let found = |name: &str, record: &str| {
            let dir = repository(
                name,
                &[
                    ("docs/decisions/planting.md", record),
                    ("docs/decisions/README.md", INDEX_TEXT),
                ],
            );
            write_index(&dir).unwrap();
            let outcome = check(&dir, &Inputs::default()).unwrap();
            let strings = |found: &[Problem]| -> Vec<String> {
                found.iter().map(ToString::to_string).collect()
            };
            (strings(&outcome.problems), strings(&outcome.notes))
        };
        let (problems, notes) = found("long", &long("compares five formats", LONG_WORD_LIMIT));
        assert_eq!(problems, Vec::<String>::new());
        assert_eq!(
            notes,
            ["docs/decisions/planting.md:5: long: compares five formats"]
        );
        let (problems, _) = found(
            "too-long",
            &long("compares five formats", LONG_WORD_LIMIT + 1),
        );
        assert_one(
            &problems,
            "has 401 words without frontmatter and History; the limit is 400.",
        );
        // An empty reason fails, and leaves the limit at 250.
        let (problems, notes) = found("empty-long", &long("  ", WORD_LIMIT + 1));
        assert_eq!(problems.len(), 2, "{problems:#?}");
        assert!(problems[0].ends_with("frontmatter's long is empty."));
        assert!(problems[1].contains("the limit is 250, or 400 with a reason"));
        assert_eq!(notes, Vec::<String>::new());
        // The reason is printed whatever the record's length.
        let short = RECORD.replace("scope: repo\n", "scope: repo\nlong: a short one\n");
        let (problems, notes) = found("short-long", &short);
        assert_eq!(problems, Vec::<String>::new());
        assert_eq!(notes, ["docs/decisions/planting.md:5: long: a short one"]);
    }

    #[test]
    fn links_into_the_decisions_must_resolve() {
        let dir = repository(
            "links",
            &[
                ("docs/decisions/planting.md", RECORD),
                ("docs/decisions/README.md", INDEX_TEXT),
                (
                    "docs/guide.md",
                    "[a](decisions/planting.md) [b](decisions/harvest.md#why) [c](../README.md)\n\
                     [d](https://example.com/docs/decisions/x.md) [e](#top) [f](other.md)\n\
                     [g](/docs/decisions/sowing%20seeds.md) [h](decisions/)",
                ),
            ],
        );
        let problems = messages(&dir);
        assert_eq!(problems.len(), 2, "{problems:#?}");
        assert!(
            problems[0]
                .starts_with("docs/guide.md:1: the link to decisions/harvest.md#why leads nowhere")
        );
        assert!(problems[1].starts_with("docs/guide.md:3: the link to /docs/decisions/sowing%20seeds.md leads nowhere: there is no docs/decisions/sowing seeds.md."));
    }

    #[test]
    fn the_index_is_checked() {
        let dir = repository("no-index", &[("docs/decisions/planting.md", RECORD)]);
        assert_eq!(write_index(&dir).unwrap(), Written::Nowhere);
        assert_one(
            &messages(&dir),
            "README.md:1: the decision records have no index",
        );
        let dir = repository(
            "no-markers",
            &[
                ("docs/decisions/planting.md", RECORD),
                ("docs/decisions/README.md", "# Decision records\n"),
            ],
        );
        let problems = messages(&dir);
        assert_eq!(problems.len(), 2, "{problems:#?}");
        assert!(problems[0].contains("no place for its topic table"));
        assert!(problems[1].contains("doesn't link to Muniment's decision records"));
        let dir = repository(
            "stale",
            &[
                ("docs/decisions/planting.md", RECORD),
                ("docs/decisions/README.md", INDEX_TEXT),
            ],
        );
        assert_one(
            &check(&dir, &Inputs::default())
                .unwrap()
                .problems
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            "README.md:5: the topic table is out of date",
        );
    }

    #[test]
    fn an_index_with_no_records_says_so() {
        let dir = repository("empty", &[("docs/decisions/README.md", INDEX_TEXT)]);
        assert_eq!(messages(&dir), Vec::<String>::new());
        let index = std::fs::read_to_string(dir.join(INDEX)).unwrap();
        assert!(
            index.contains(
                "<!-- tend:topics -->\n\nNo decision records yet.\n\n<!-- /tend:topics -->"
            )
        );
    }

    #[test]
    fn a_repository_without_records_passes() {
        let dir = repository(
            "bare",
            &[("README.md", "# Bare\n\n> **Status: working.**\n")],
        );
        assert_eq!(
            check(&dir, &Inputs::default()).unwrap(),
            Outcome {
                records: 0,
                areas: 0,
                problems: Vec::new(),
                warnings: Vec::new(),
                rows: Vec::new(),
                notes: Vec::new(),
            }
        );
    }

    #[test]
    fn topic_names_are_lowercase_words() {
        let dir = repository(
            "names",
            &[
                ("docs/decisions/Planting_Notes.md", RECORD),
                ("docs/decisions/README.md", INDEX_TEXT),
            ],
        );
        assert_one(&messages(&dir), "Planting_Notes.md isn't a topic name");
    }

    #[test]
    fn outside_a_repository_tend_fails_itself() {
        let dir = temp_dir("tend-not-a-repository");
        let error = check(&dir, &Inputs::default()).unwrap_err();
        assert!(matches!(error, Error::Git { .. }), "{error:?}");
        assert!(error.to_string().contains("run it inside one"));
    }

    #[test]
    fn muniment_is_known_by_its_remote() {
        assert!(is_muniment_url("https://github.com/vixygrey/muniment.git"));
        assert!(is_muniment_url("git@github.com:vixygrey/muniment.git"));
        assert!(is_muniment_url("https://github.com/vixygrey/muniment/"));
        assert!(!is_muniment_url(
            "https://github.com/vixygrey/muniment-fork"
        ));
        assert!(!is_muniment_url("https://github.com/someone/muniment"));
    }

    #[test]
    fn a_record_needs_no_date() {
        assert_eq!(
            one_record("no-date", &RECORD.replace("date: 2026-12-18\n", "")),
            Vec::<String>::new()
        );
        assert!(is_date("2024-02-29"));
        assert!(is_date("2024-02-29"));
        assert!(!is_date("2026-02-29"));
        assert!(!is_date("2026-13-01"));
        assert!(!is_date("2026-1-01"));
        assert!(!is_date("YYYY-MM-DD"));
    }
}
