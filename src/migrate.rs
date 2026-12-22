//! `tend --migrate`: drafts topic files from a repository's numbered ADRs, for a person to
//! finish (decisions/tend-migrate.md).
//!
//! Each ADR still in force becomes a draft topic file. What can be moved, moves: the title,
//! status, date, Decision, Alternatives considered, and Consequences. What a person must write,
//! the decision paragraph and the area, is left marked [`TO_BE_WRITTEN`], which
//! `tend` fails until it is gone. Nothing is committed.

use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use crate::tend::{self, DECISIONS, INDEX, TO_BE_WRITTEN};

/// The template a new record is copied from, as Muniment keeps it.
pub const TEMPLATE: &str = "---
status: proposed
area: the part of the project this governs
scope: repo
---

# The topic, in a few words

What is chosen, and the alternative it is chosen over, with the project, a part of it, or every repository as the subject. Why, in one sentence. The cost, in one sentence.

## Decision

- Each rule, stated plainly enough to check work against.

## Options considered

- **The chosen option (chosen):** why, in one line.
- **An alternative:** why it lost, in one line.

## Consequences

- What the paragraph and rules leave unsaid: what becomes easier or harder.

## History

- YYYY-MM-DD: first recorded (#N).
- YYYY-MM-DD: what changed, because why (#N); [the old text](a link to the file at a default-branch commit holding it).
";

/// What the migration did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Migrated {
    /// The numbered records read, the template among them.
    pub numbered: usize,
    /// The topic files drafted, from the root.
    pub drafts: Vec<String>,
    /// The other Markdown files whose links to numbered records now lead to topics.
    pub relinked: Vec<String>,
}

/// Why the migration couldn't run. It changes nothing before it knows it can finish.
#[derive(Debug)]
pub enum Error {
    Tend(tend::Error),
    /// There are no numbered records to migrate.
    NothingToMigrate,
    /// The repository has no GitHub `origin`, so the old texts can't be linked.
    NoGitHubOrigin {
        url: Option<String>,
    },
    /// The numbered records differ from the last commit, whose texts the links name.
    Uncommitted {
        paths: Vec<String>,
    },
    /// A draft would overwrite a file that is already there.
    Exists {
        path: String,
    },
    /// A record's status can't be read, so the migration can't tell whether it is in force.
    NoStatus {
        path: String,
    },
    /// A record is superseded by one that doesn't exist.
    UnknownSuccessor {
        path: String,
        number: String,
    },
    Write {
        path: PathBuf,
        source: io::Error,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tend(error) => error.fmt(f),
            Self::NothingToMigrate => write!(
                f,
                "there are no numbered records, such as {DECISIONS}/0001-name.md, to migrate."
            ),
            Self::NoGitHubOrigin { url } => write!(
                f,
                "the migration links each old record's last text on GitHub, but origin is {}. \
                 Add the repository's GitHub remote as origin first.",
                url.as_deref()
                    .map_or("not set".to_string(), |url| format!("{url:?}"))
            ),
            Self::Uncommitted { paths } => write!(
                f,
                "{} differ from the last commit, whose texts the migration links. Commit or \
                 stash them first.",
                paths.join(", ")
            ),
            Self::Exists { path } => write!(
                f,
                "{path} is already there, and the migration won't overwrite it. Rename or move \
                 it, then migrate again."
            ),
            Self::NoStatus { path } => write!(
                f,
                "{path} has no status the migration can read, so it can't tell whether the \
                 record is in force. Give it a `Status:` field, such as `Status: Accepted`, \
                 then migrate again."
            ),
            Self::UnknownSuccessor { path, number } => write!(
                f,
                "{path} is superseded by ADR-{number}, which isn't in {DECISIONS}. Fix its \
                 status line, then migrate again."
            ),
            Self::Write { path, source } => write!(
                f,
                "couldn't write {}: {source}. Check that it is writable.",
                path.display()
            ),
        }
    }
}

impl std::error::Error for Error {}

impl From<tend::Error> for Error {
    fn from(error: tend::Error) -> Self {
        Self::Tend(error)
    }
}

/// One numbered record, as read.
#[derive(Debug)]
struct Numbered {
    number: String,
    /// The file's name, such as `0003-reading-the-estate.md`.
    file: String,
    title: String,
    status: Status,
    /// The status as written.
    status_line: String,
    /// The lines between the title and the first section, bold removed, which can name
    /// the records that amend this one.
    header: String,
    date: Option<String>,
    sections: BTreeMap<String, String>,
}

#[derive(Debug, PartialEq, Eq)]
enum Status {
    Accepted,
    Proposed,
    /// Replaced by the record with this number.
    Superseded(String),
    /// No longer in force, for this reason, such as "Rejected".
    Retired(String),
}

/// Drafts topic files from the numbered records in `root`, writes a new index with a Former
/// numbers table, deletes the numbered records, and writes the topic table. Each draft's History opens with
/// the earliest date of its numbered record and those it superseded (TEND-13).
pub fn migrate(root: &Path) -> Result<Migrated, Error> {
    let listed = tend::git(root, &["ls-files", "-z", "--", DECISIONS])?;
    let mut files: Vec<String> = listed
        .split('\0')
        .filter_map(|path| path.strip_prefix(DECISIONS)?.strip_prefix('/'))
        .filter(|name| is_numbered(name))
        // A numbered record already deleted from the working tree, as by an earlier migration
        // not yet committed, has nothing left to migrate.
        .filter(|name| root.join(DECISIONS).join(name).exists())
        .map(str::to_string)
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(Error::NothingToMigrate);
    }
    let paths: Vec<String> = files
        .iter()
        .map(|file| format!("{DECISIONS}/{file}"))
        .collect();
    let mut args = vec!["status", "--porcelain", "--"];
    args.extend(paths.iter().map(String::as_str));
    let changed = tend::git(root, &args)?;
    if !changed.trim().is_empty() {
        return Err(Error::Uncommitted {
            paths: changed.lines().map(|line| line[3..].to_string()).collect(),
        });
    }
    let url = tend::origin(root)?;
    let Some((owner, repo)) = url.as_deref().and_then(github_repository) else {
        return Err(Error::NoGitHubOrigin { url });
    };
    let commit = tend::git(root, &["rev-parse", "HEAD"])?.trim().to_string();
    let last_text =
        |file: &str| format!("https://github.com/{owner}/{repo}/blob/{commit}/{DECISIONS}/{file}");

    let mut records = Vec::new();
    for file in &files {
        let path = root.join(DECISIONS).join(file);
        let text =
            std::fs::read_to_string(&path).map_err(|source| tend::Error::Read { path, source })?;
        if let Some(record) = parse(file, &text) {
            if record.status_line.is_empty() {
                return Err(Error::NoStatus {
                    path: format!("{DECISIONS}/{file}"),
                });
            }
            records.push(record);
        }
    }
    let numbers: BTreeMap<&str, &Numbered> =
        records.iter().map(|r| (r.number.as_str(), r)).collect();
    // Where each record now lives: its own draft, its successor's, or nowhere.
    let mut home: BTreeMap<String, Option<String>> = BTreeMap::new();
    for record in &records {
        let mut current = record;
        let mut seen = vec![record.number.as_str()];
        let target = loop {
            match &current.status {
                Status::Accepted | Status::Proposed => break Some(topic(&current.file)),
                Status::Retired(_) => break None,
                Status::Superseded(number) => {
                    let Some(next) = numbers.get(number.as_str()) else {
                        return Err(Error::UnknownSuccessor {
                            path: format!("{DECISIONS}/{}", current.file),
                            number: number.clone(),
                        });
                    };
                    if seen.contains(&next.number.as_str()) {
                        break None;
                    }
                    seen.push(&next.number);
                    current = next;
                }
            }
        };
        home.insert(record.file.clone(), target);
    }
    let mut drafts = BTreeMap::new();
    for record in &records {
        if matches!(record.status, Status::Accepted | Status::Proposed)
            && let Some(Some(stem)) = home.get(&record.file)
        {
            let path = format!("{DECISIONS}/{stem}.md");
            if root.join(&path).exists() {
                return Err(Error::Exists { path });
            }
            drafts.insert(record.file.clone(), path);
        }
    }
    for record in &records {
        let Some(path) = drafts.get(&record.file) else {
            continue;
        };
        // Earlier records first, then this one, then what amended it, each in date order.
        let mut history = Vec::new();
        for other in &records {
            if other.file == record.file {
                continue;
            }
            if matches!(&other.status, Status::Superseded(_))
                && home[&other.file].as_deref() == Some(topic(&record.file).as_str())
            {
                history.push((
                    other.date.clone().unwrap_or_default(),
                    format!(
                        "decided earlier as ADR-{}, since superseded; [its last text]({}).",
                        other.number,
                        last_text(&other.file)
                    ),
                ));
            }
        }
        history.push((
            record.date.clone().unwrap_or_default(),
            format!(
                "decided as ADR-{}; [its last text]({}).",
                record.number,
                last_text(&record.file)
            ),
        ));
        for other in &records {
            if amending_numbers(&record.header).contains(&other.number) {
                let number = &other.number;
                history.push((
                    other.date.clone().unwrap_or_default(),
                    format!(
                        "amended by ADR-{number}, now [{}]({}.md).",
                        other.title,
                        home[&other.file]
                            .clone()
                            .unwrap_or_else(|| topic(&other.file))
                    ),
                ));
            }
        }
        history.sort_by(|a, b| a.0.cmp(&b.0));
        // The first item dates the topic, from the earliest of its numbered record and those
        // it superseded, so the items run oldest first (TEND-13, LINES-3, LINES-4).
        let first = (records.iter())
            .filter(|other| {
                other.file == record.file
                    || (matches!(&other.status, Status::Superseded(_))
                        && home[&other.file].as_deref() == Some(topic(&record.file).as_str()))
            })
            .filter_map(|other| other.date.clone())
            .min()
            .unwrap_or_default();
        history.insert(
            0,
            (
                first,
                format!(
                    "first recorded, from ADR-{} ({TO_BE_WRITTEN}: the issue, as #N)).",
                    record.number
                ),
            ),
        );
        let text = draft(record, &history);
        write(root, path, &text)?;
    }

    let mut rows = String::new();
    for record in &records {
        let topic = match &home[&record.file] {
            Some(stem) => {
                let title = records
                    .iter()
                    .find(|r| topic(&r.file) == *stem)
                    .map_or(stem.as_str(), |r| r.title.as_str());
                format!("[{}]({stem}.md)", title.replace('|', "\\|"))
            }
            None => match &record.status {
                Status::Retired(status) => format!("None: {}", status.replace('|', "\\|")),
                _ => "None".to_string(),
            },
        };
        rows.push_str(&format!(
            "| [ADR-{}]({}) | {topic} |\n",
            record.number,
            last_text(&record.file)
        ));
    }
    let name = {
        let mut name = repo.clone();
        if let Some(first) = name.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        name
    };
    let index = format!(
        "# Decision records

Each file records {name}'s current decision on one topic, in the format Muniment's [decision-records](https://github.com/vixygrey/muniment/blob/main/docs/decisions/decision-records.md) sets out.
The rules every repository on the estate follows are estate-wide and live in [Muniment's decision records](https://github.com/vixygrey/muniment/tree/main/docs/decisions); {name} keeps no copy.
To add one, copy [_template.md](_template.md) to `<topic>.md`, then run `hedgewitch tend --index` to write its row in the table below, which Hedgewitch generates.

{start}
{end}

## Former numbers

{name}'s numbered records, and the topic each now lives in.
Each link in the first column is the record's last text.

| Former record | Topic |
| :--- | :--- |
{rows}",
        start = tend::TOPICS_START,
        end = tend::TOPICS_END,
    );
    write(root, INDEX, &index)?;
    let template = format!("{DECISIONS}/_template.md");
    if !root.join(&template).exists() {
        write(root, &template, TEMPLATE)?;
    }
    for file in &files {
        let path = root.join(DECISIONS).join(file);
        std::fs::remove_file(&path).map_err(|source| Error::Write { path, source })?;
    }
    let mut targets: BTreeMap<String, String> = records
        .iter()
        .map(|record| {
            let target = match &home[&record.file] {
                Some(stem) => format!("{stem}.md"),
                None => last_text(&record.file),
            };
            (format!("{DECISIONS}/{}", record.file), target)
        })
        .collect();
    // The old template, numbered 0000, is replaced by _template.md.
    for file in files.iter().filter(|file| file.starts_with("0000-")) {
        targets.insert(format!("{DECISIONS}/{file}"), "_template.md".to_string());
    }
    let markdown = tend::git(
        root,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
    )?;
    let mut relinked = Vec::new();
    for path in markdown.split('\0').filter(|path| path.ends_with(".md")) {
        let full = root.join(path);
        if !full.exists() {
            continue;
        }
        let text = std::fs::read_to_string(&full).map_err(|source| tend::Error::Read {
            path: full.clone(),
            source,
        })?;
        let changed = relink(path, &text, &targets);
        if changed != text {
            write(root, path, &changed)?;
            if !drafts.values().any(|draft| draft == path) && path != INDEX {
                relinked.push(path.to_string());
            }
        }
    }
    tend::write_index(root)?;
    Ok(Migrated {
        numbered: files.len(),
        drafts: drafts.into_values().collect(),
        relinked,
    })
}

fn write(root: &Path, path: &str, text: &str) -> Result<(), Error> {
    let path = root.join(path);
    std::fs::write(&path, text).map_err(|source| Error::Write { path, source })
}

/// `text`, the Markdown file `path`, with each relative link to a numbered record in `targets`
/// leading to its topic instead, or to its last text when it has none.
fn relink(path: &str, text: &str, targets: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("](") {
        let start = at + 2;
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest
            .find(|c: char| c == ')' || c.is_whitespace())
            .unwrap_or(rest.len());
        let dest = &rest[..end];
        let (file_part, fragment) = match dest.find('#') {
            Some(hash) => (&dest[..hash], &dest[hash..]),
            None => (dest, ""),
        };
        let target =
            tend::local_target(path, file_part).and_then(|target| targets.get(target.to_str()?));
        match target {
            Some(target) if target.contains("://") => out.push_str(&format!("{target}{fragment}")),
            Some(target) => {
                let prefix = file_part
                    .rfind('/')
                    .map_or("", |slash| &file_part[..=slash]);
                out.push_str(&format!("{prefix}{target}{fragment}"));
            }
            None => out.push_str(dest),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// Whether `name` is a numbered record's file, such as `0003-reading-the-estate.md`.
fn is_numbered(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.len() > 8
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && !name.contains('/')
        && name.ends_with(".md")
}

/// The topic a numbered record's file becomes: its name without the number.
fn topic(file: &str) -> String {
    file[5..].trim_end_matches(".md").to_string()
}

/// The owner and name of a GitHub repository, from its remote URL.
fn github_repository(url: &str) -> Option<(String, String)> {
    let url = url.trim().trim_end_matches('/');
    let url = url.strip_suffix(".git").unwrap_or(url);
    let rest = url
        .strip_prefix("https://github.com/")
        .or_else(|| url.strip_prefix("ssh://git@github.com/"))
        .or_else(|| url.strip_prefix("git@github.com:"))?;
    let (owner, repo) = rest.split_once('/')?;
    (!owner.is_empty() && !repo.is_empty() && !repo.contains('/'))
        .then(|| (owner.to_string(), repo.to_string()))
}

/// Reads a numbered record, or nothing for the old template, whose number is `0000`.
fn parse(file: &str, text: &str) -> Option<Numbered> {
    let number = file[..4].to_string();
    if number == "0000" {
        return None;
    }
    let mut title = None;
    let mut header = String::new();
    let mut sections: BTreeMap<String, String> = BTreeMap::new();
    let mut section: Option<String> = None;
    for line in text.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            let name = section_name(heading);
            sections.entry(name.clone()).or_default();
            section = Some(name);
            continue;
        }
        if let Some(name) = &section {
            let body = sections.entry(name.clone()).or_default();
            body.push_str(line);
            body.push('\n');
            continue;
        }
        if let Some(heading) = line.strip_prefix("# ") {
            let heading = heading.trim();
            let heading = heading
                .strip_prefix(&format!("ADR-{number}:"))
                .unwrap_or(heading)
                .trim();
            title = Some(heading.to_string());
        } else {
            header.push_str(&line.replace("**", ""));
            header.push('\n');
        }
    }
    let fields = header_fields(&header);
    let field = |label: &str| {
        fields
            .iter()
            .find(|(name, _)| name == label)
            .map(|(_, value)| value.clone())
    };
    let date = field("Date").and_then(|value| {
        value
            .get(..10)
            .filter(|d| tend::is_date(d))
            .map(str::to_string)
    });
    let status = field("Status").unwrap_or_default();
    let lower = status.to_ascii_lowercase();
    let parsed = if lower.starts_with("superseded") {
        match superseding_number(&status) {
            Some(number) => Status::Superseded(number),
            None => Status::Retired(status.clone()),
        }
    } else if lower.starts_with("accepted") {
        Status::Accepted
    } else if lower.starts_with("proposed") {
        Status::Proposed
    } else {
        Status::Retired(status.clone())
    };
    Some(Numbered {
        number,
        file: file.to_string(),
        title: title.unwrap_or_else(|| format!("{TO_BE_WRITTEN}: the topic)")),
        status: parsed,
        status_line: status,
        header,
        date,
        sections,
    })
}

/// The labels a numbered record's header may carry, each followed by a colon: one to a
/// line, as `**Status:** Accepted`, or several to a line, as
/// `Status: Accepted Date: 2026-12-10 Issue: #9`.
const LABELS: &[&str] = &[
    "Status",
    "Date",
    "Issue",
    "Issues",
    "Refs",
    "Requirements",
    "Deciders",
    "Supersedes",
    "Superseded by",
    "Amends",
    "Amended by",
    "Extends",
    "Extended by",
    "Related",
];

/// Each labelled field in `header`, its bold already removed, as (label, value), in order.
fn header_fields(header: &str) -> Vec<(String, String)> {
    let mut fields = Vec::new();
    for line in header.lines() {
        // Where each label starts, at the start of the line or after a space.
        let mut starts: Vec<(usize, &str)> = Vec::new();
        for (at, _) in line.char_indices() {
            if at > 0 && !line[..at].ends_with(char::is_whitespace) {
                continue;
            }
            if let Some(label) = LABELS
                .iter()
                .filter(|label| line[at..].starts_with(&format!("{label}:")))
                .max_by_key(|label| label.len())
            {
                starts.push((at, label));
            }
        }
        for (i, (at, label)) in starts.iter().enumerate() {
            let from = at + label.len() + 1;
            let to = starts.get(i + 1).map_or(line.len(), |(next, _)| *next);
            fields.push((label.to_string(), line[from..to].trim().to_string()));
        }
    }
    fields
}

/// A section's name, without a trailing note in parentheses, so `Decision (proposed)` is
/// the Decision.
fn section_name(heading: &str) -> String {
    let heading = heading.trim();
    match heading
        .strip_suffix(')')
        .and_then(|rest| rest.rsplit_once(" ("))
    {
        Some((name, _)) => name.trim().to_string(),
        None => heading.to_string(),
    }
}

/// Every record number in `text` written as `ADR-0010`, `ADR 0010`, or `ADR-10`, in order.
fn record_numbers(text: &str) -> Vec<String> {
    let mut numbers = Vec::new();
    for (at, _) in text.match_indices("ADR") {
        let rest = &text[at + 3..];
        let rest = rest.strip_prefix(['-', ' ']).unwrap_or(rest);
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if !digits.is_empty() {
            numbers.push(format!("{digits:0>4}"));
        }
    }
    numbers
}

/// The numbers after "amended by" in a record's header, as in "Accepted, amended by
/// [ADR-0011](0011-shared-layers.md) and ADR-17" or "Amended by: [ADR 0010](…)".
fn amending_numbers(header: &str) -> Vec<String> {
    let Some(at) = header.to_ascii_lowercase().find("amended by") else {
        return Vec::new();
    };
    let rest = &header[at..];
    // Only to the end of the field: the next label, or the end of the line.
    let end = rest.find('\n').unwrap_or(rest.len());
    let field = &rest[..end];
    let end = LABELS
        .iter()
        .filter(|label| **label != "Amended by")
        .filter_map(|label| field.find(&format!(" {label}:")))
        .min()
        .unwrap_or(field.len());
    record_numbers(&field[..end])
}

/// The number in "Superseded by [ADR-0021](0021-git-alone.md)", "Superseded by ADR-21", or
/// "Superseded by ADR 0021".
fn superseding_number(status: &str) -> Option<String> {
    record_numbers(status).into_iter().next()
}

/// The draft topic file for `record`.
fn draft(record: &Numbered, history: &[(String, String)]) -> String {
    let section = |name: &str| {
        record
            .sections
            .get(name)
            .map(|body| body.trim().to_string())
            .filter(|body| !body.is_empty())
            .unwrap_or_else(|| format!("- {TO_BE_WRITTEN}: {name}.)"))
    };
    let status = if record.status == Status::Proposed {
        "proposed"
    } else {
        "accepted"
    };
    let considered = ["Options considered", "Alternatives considered"]
        .iter()
        .filter_map(|name| record.sections.get(*name))
        .map(|body| body.trim())
        .find(|body| !body.is_empty());
    // A list that already marks its chosen option is carried as it is.
    let mut options = match considered {
        Some(listed) if listed.contains("(chosen)") => String::new(),
        _ => format!(
            "- **{} (chosen):** {TO_BE_WRITTEN}: why, in one line.)\n",
            record.title
        ),
    };
    if let Some(listed) = considered {
        options.push_str(listed);
        options.push('\n');
    }
    let history: String = history
        .iter()
        .map(|(date, line)| {
            let date = if date.is_empty() {
                format!("{TO_BE_WRITTEN}: YYYY-MM-DD)")
            } else {
                date.clone()
            };
            format!("- {date}: {line}\n")
        })
        .collect();
    format!(
        "---
status: {status}
area: {TO_BE_WRITTEN}: the part of the project this governs)
scope: repo
---

# {title}

{TO_BE_WRITTEN}: the decision paragraph: what is chosen, over what, why, and the cost, in at most three sentences.)

## Decision

{decision}

## Options considered

{options}
## Consequences

{consequences}

## History

{history}",
        title = record.title,
        decision = section("Decision"),
        consequences = section("Consequences"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::temp_dir;
    use std::process::Command;

    fn git(dir: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.com",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn adr(number: &str, title: &str, status: &str, extra: &str) -> String {
        format!(
            "# ADR-{number}: {title}\n\n**Status:** {status}\n**Date:** 2026-12-1{}, in UTC\n\
             **Refs:** #1\n\n## Context\n\nWhy.\n\n## Decision\n\n- Rule {number}.{extra}\n\n\
             ## Consequences\n\n- Cost {number}.\n\n## Alternatives considered\n\n\
             - **Other {number}:** lost.\n",
            &number[3..]
        )
    }

    /// A committed repository with numbered records, and its HEAD.
    fn numbered(name: &str) -> (PathBuf, String) {
        let dir = temp_dir(&format!("migrate-{name}"));
        git(&dir, &["init", "-q"]);
        git(
            &dir,
            &[
                "remote",
                "add",
                "origin",
                "git@github.com:someone/garden.git",
            ],
        );
        let files = [
            ("0000-template.md", "# ADR-NNNN: The decision\n".to_string()),
            (
                "0001-sowing.md",
                adr(
                    "0001",
                    "Sow in autumn",
                    "Superseded by [ADR-0003](0003-spring.md)",
                    "",
                ),
            ),
            (
                "0002-tools.md",
                adr(
                    "0002",
                    "Tools stay in the shed",
                    "Accepted, amended by [ADR-0004](0004-gloves.md)",
                    " See [ADR-0001](0001-sowing.md#decision) and the [template](0000-template.md).",
                ),
            ),
            (
                "0003-spring.md",
                adr("0003", "Sow in spring", "Accepted", ""),
            ),
            (
                "0004-gloves.md",
                adr("0004", "Gloves are worn", "Proposed", ""),
            ),
            ("0005-scythe.md", adr("0005", "A scythe", "Rejected", "")),
        ];
        for (file, text) in &files {
            let path = dir.join(DECISIONS).join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        std::fs::write(
            dir.join("README.md"),
            "[Tools](docs/decisions/0002-tools.md), [scythe](docs/decisions/0005-scythe.md), \
             [elsewhere](https://example.com/docs/decisions/0002-tools.md)\n",
        )
        .unwrap();
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "records"]);
        let head = git(&dir, &["rev-parse", "HEAD"]).trim().to_string();
        (dir, head)
    }

    fn read(dir: &Path, path: &str) -> String {
        std::fs::read_to_string(dir.join(path)).unwrap()
    }

    #[test]
    fn records_in_force_become_drafts_and_the_rest_are_linked() {
        let (dir, head) = numbered("drafts");
        let done = migrate(&dir).unwrap();
        assert_eq!(done.numbered, 6);
        assert_eq!(
            done.drafts,
            [
                "docs/decisions/tools.md",
                "docs/decisions/spring.md",
                "docs/decisions/gloves.md"
            ]
        );
        assert_eq!(done.relinked, ["README.md"]);
        let old = |file: &str| {
            format!("https://github.com/someone/garden/blob/{head}/docs/decisions/{file}")
        };

        let spring = read(&dir, "docs/decisions/spring.md");
        assert!(
            spring.starts_with(
                "---\nstatus: accepted\narea: (to be written: the part of the \
             project this governs)\nscope: repo\n---\n\n# Sow in spring\n\n(to be written: the \
             decision paragraph"
            ),
            "{spring}"
        );
        assert!(spring.contains(
            "## Options considered\n\n- **Sow in spring (chosen):** (to be written: why, in one \
             line.)\n- **Other 0003:** lost.\n\n## Consequences\n\n- Cost 0003.\n"
        ), "{spring}");
        assert!(
            spring.ends_with(&format!(
                "## History\n\n\
             - 2026-12-11: first recorded, from ADR-0003 ((to be written: the issue, as #N)).\n\
             - 2026-12-11: decided earlier as ADR-0001, since superseded; [its last text]({}).\n\
             - 2026-12-13: decided as ADR-0003; [its last text]({}).\n",
                old("0001-sowing.md"),
                old("0003-spring.md")
            )),
            "{spring}"
        );
        assert!(!spring.contains("Context"), "{spring}");

        let tools = read(&dir, "docs/decisions/tools.md");
        assert!(
            tools.contains(
                "- Rule 0002. See [ADR-0001](spring.md#decision) and the [template](_template.md)."
            ),
            "{tools}"
        );
        assert!(
            tools
                .contains("- 2026-12-14: amended by ADR-0004, now [Gloves are worn](gloves.md).\n"),
            "{tools}"
        );
        assert!(read(&dir, "docs/decisions/gloves.md").contains("status: proposed"));

        let index = read(&dir, INDEX);
        assert!(
            index.starts_with(
                "# Decision records\n\nEach file records Someone"
                    .replace("Someone", "Garden")
                    .as_str()
            ),
            "{index}"
        );
        for row in [
            format!(
                "| [ADR-0001]({}) | [Sow in spring](spring.md) |",
                old("0001-sowing.md")
            ),
            format!(
                "| [ADR-0002]({}) | [Tools stay in the shed](tools.md) |",
                old("0002-tools.md")
            ),
            format!("| [ADR-0005]({}) | None: Rejected |", old("0005-scythe.md")),
            "| [Gloves are worn](gloves.md) | (to be written: the part of the project this \
             governs) | repo | Proposed |"
                .to_string(),
        ] {
            assert!(index.contains(&row), "{row}\n{index}");
        }
        assert_eq!(read(&dir, "docs/decisions/_template.md"), TEMPLATE);
        assert_eq!(
            read(&dir, "README.md"),
            format!(
                "[Tools](docs/decisions/tools.md), [scythe]({}), \
                 [elsewhere](https://example.com/docs/decisions/0002-tools.md)\n",
                old("0005-scythe.md")
            )
        );
        for file in ["0000-template.md", "0001-sowing.md", "0005-scythe.md"] {
            assert!(!dir.join(DECISIONS).join(file).exists(), "{file}");
        }
    }

    #[test]
    fn drafts_fail_tend_until_a_person_finishes_them() {
        let (dir, _) = numbered("finish");
        migrate(&dir).unwrap();
        for (path, text) in crate::status::tests::FIXTURES {
            std::fs::write(dir.join(path), text).unwrap();
        }
        let outcome = tend::check(&dir, &Default::default()).unwrap();
        assert!(
            outcome
                .problems
                .iter()
                .any(|p| p.path == "docs/decisions/spring.md"
                    && p.line == 3
                    && p.message.contains("left for a person")),
            "{:#?}",
            outcome.problems
        );
        for draft in ["tools", "spring", "gloves"] {
            let path = dir.join(format!("docs/decisions/{draft}.md"));
            let text = std::fs::read_to_string(&path)
                .unwrap()
                .replace("(to be written: the part of the project this governs)", "garden")
                .replace(
                    "(to be written: the decision paragraph: what is chosen, over what, why, and the cost, in at most three sentences.)",
                    "The garden grows this rather than that, so it thrives. The cost is work.",
                )
                .replace("(to be written: why, in one line.)", "it grows.")
                .replace("(to be written: the issue, as #N)", "#1");
            std::fs::write(path, text).unwrap();
        }
        tend::write_index(&dir).unwrap();
        assert_eq!(tend::check(&dir, &Default::default()).unwrap().problems, []);
    }

    #[test]
    fn migration_refuses_what_it_cannot_link_or_would_overwrite() {
        let (dir, _) = numbered("uncommitted");
        std::fs::write(dir.join("docs/decisions/0003-spring.md"), "changed").unwrap();
        let error = migrate(&dir).unwrap_err();
        assert!(
            matches!(&error, Error::Uncommitted { paths } if paths == &["docs/decisions/0003-spring.md"]),
            "{error}"
        );

        let (dir, _) = numbered("no-origin");
        git(&dir, &["remote", "remove", "origin"]);
        assert!(matches!(
            migrate(&dir),
            Err(Error::NoGitHubOrigin { url: None })
        ));

        let (dir, _) = numbered("exists");
        std::fs::write(dir.join("docs/decisions/spring.md"), "mine").unwrap();
        let error = migrate(&dir).unwrap_err();
        assert!(matches!(&error, Error::Exists { path } if path == "docs/decisions/spring.md"));
        // Nothing was changed.
        assert!(dir.join("docs/decisions/0003-spring.md").exists());
        assert_eq!(
            git(&dir, &["status", "--porcelain"]),
            "?? docs/decisions/spring.md\n"
        );

        let (dir, _) = numbered("again");
        migrate(&dir).unwrap();
        assert!(matches!(migrate(&dir), Err(Error::NothingToMigrate)));
    }

    #[test]
    fn a_superseded_record_with_its_successors_name_is_drafted_once() {
        let (dir, _) = numbered("same-name");
        std::fs::rename(
            dir.join("docs/decisions/0001-sowing.md"),
            dir.join("docs/decisions/0001-spring.md"),
        )
        .unwrap();
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "same name"]);
        let done = migrate(&dir).unwrap();
        assert_eq!(done.drafts.len(), 3, "{:?}", done.drafts);
        let spring = read(&dir, "docs/decisions/spring.md");
        assert!(spring.contains("# Sow in spring\n"), "{spring}");
        assert!(spring.contains("decided earlier as ADR-0001"), "{spring}");
    }

    #[test]
    fn a_missing_successor_is_named() {
        let (dir, _) = numbered("successor");
        std::fs::write(
            dir.join("docs/decisions/0001-sowing.md"),
            adr("0001", "Sow in autumn", "Superseded by ADR-9", ""),
        )
        .unwrap();
        git(&dir, &["commit", "-q", "-am", "point at nothing"]);
        let error = migrate(&dir).unwrap_err();
        assert!(
            matches!(&error, Error::UnknownSuccessor { number, .. } if number == "0009"),
            "{error}"
        );
    }

    /// A committed repository whose records keep their header on one line, without bold,
    /// as Briarcrypt's do, holding `records` as (file, text).
    fn one_line_headers(name: &str, records: &[(&str, &str)]) -> PathBuf {
        let dir = temp_dir(&format!("migrate-{name}"));
        git(&dir, &["init", "-q"]);
        git(
            &dir,
            &[
                "remote",
                "add",
                "origin",
                "https://github.com/someone/vault.git",
            ],
        );
        for (file, text) in records {
            let path = dir.join(DECISIONS).join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "records"]);
        dir
    }

    #[test]
    fn headers_with_several_fields_to_a_line_are_read() {
        let format = "# Encrypted vault format\n\nStatus: Accepted Date: 2026-12-10 Issue: [#9](https://github.com/someone/vault/issues/9) Requirements: 2, 4 Amended by: [ADR 0002](0002-slots.md) (slot layout).\n\n## Context\n\nWhy.\n\n## Options considered\n\n- **One file (chosen):** simple.\n- **Many files:** leaky.\n\n## Decision\n\n- One encrypted file.\n\n## Consequences\n\n- Cost.\n";
        let slots = "# Multi-slot envelope\n\nStatus: Accepted Date: 2026-12-11 Issue: [#15](https://github.com/someone/vault/issues/15) Amends: [ADR 0001](0001-format.md) (envelope layout).\n\n## Decision\n\n- Slots.\n\n## Consequences\n\n- More bytes.\n";
        let agent = "# Unlock agent\n\nStatus: Proposed Issue: [#33](https://github.com/someone/vault/issues/33) (post-MLP) Requirements: 21\n\n## Decision (proposed)\n\n- An agent holds the key.\n\n## Consequences\n\n- A process to trust.\n";
        let dir = one_line_headers(
            "one-line",
            &[
                ("0001-format.md", format),
                ("0002-slots.md", slots),
                ("0003-agent.md", agent),
            ],
        );
        let done = migrate(&dir).unwrap();
        assert_eq!(
            done.drafts,
            [
                "docs/decisions/format.md",
                "docs/decisions/slots.md",
                "docs/decisions/agent.md"
            ]
        );
        let format = read(&dir, "docs/decisions/format.md");
        assert!(
            format.starts_with("---\nstatus: accepted\narea: "),
            "{format}"
        );
        assert!(
            format.contains("## History\n\n- 2026-12-10: first recorded, from ADR-"),
            "the numbered record's date opens its History: {format}"
        );
        assert!(
            format.contains("## Options considered\n\n- **One file (chosen):** simple.\n- **Many files:** leaky.\n\n## Consequences"),
            "the list keeps its own chosen option, and gains no second one: {format}"
        );
        assert!(
            format.contains(
                "- 2026-12-11: amended by ADR-0002, now [Multi-slot envelope](slots.md).\n"
            ),
            "{format}"
        );
        let agent = read(&dir, "docs/decisions/agent.md");
        assert!(agent.starts_with("---\nstatus: proposed\n"), "{agent}");
        assert!(
            agent.contains("## Decision\n\n- An agent holds the key.\n"),
            "{agent}"
        );
    }

    #[test]
    fn a_record_with_no_status_it_can_read_stops_the_migration_before_any_change() {
        let dir = one_line_headers(
            "no-status",
            &[
                (
                    "0001-format.md",
                    "# Format\n\nStatus: Accepted Date: 2026-12-10\n\n## Decision\n\n- One file.\n",
                ),
                (
                    "0002-mystery.md",
                    "# Mystery\n\nState of play: settled\n\n## Decision\n\n- Something.\n",
                ),
            ],
        );
        let error = migrate(&dir).unwrap_err();
        assert!(
            matches!(&error, Error::NoStatus { path } if path == "docs/decisions/0002-mystery.md"),
            "{error:?}"
        );
        assert_eq!(git(&dir, &["status", "--porcelain"]), "", "nothing changed");
    }

    #[test]
    fn header_fields_are_split_at_their_labels() {
        assert_eq!(
            header_fields(
                "Status: Superseded by ADR 0004 Date: 2026-12-10 Amended by: [ADR 0002](x.md)\nRefs: #1\n"
            ),
            [
                ("Status".to_string(), "Superseded by ADR 0004".to_string()),
                ("Date".to_string(), "2026-12-10".to_string()),
                ("Amended by".to_string(), "[ADR 0002](x.md)".to_string()),
                ("Refs".to_string(), "#1".to_string()),
            ]
        );
        assert_eq!(
            superseding_number("Superseded by ADR 4"),
            Some("0004".into())
        );
        assert_eq!(
            amending_numbers(
                "Status: Accepted Amended by: [ADR 0010](a.md) and [ADR-15](b.md) Related: [ADR 0003](c.md)\n"
            ),
            ["0010", "0015"]
        );
    }

    #[test]
    fn github_remotes_name_their_repository() {
        let pair = |o: &str, r: &str| Some((o.to_string(), r.to_string()));
        assert_eq!(
            github_repository("https://github.com/o/r.git"),
            pair("o", "r")
        );
        assert_eq!(github_repository("git@github.com:o/r"), pair("o", "r"));
        assert_eq!(
            github_repository("ssh://git@github.com/o/r.git"),
            pair("o", "r")
        );
        assert_eq!(github_repository("https://gitlab.com/o/r"), None);
        assert_eq!(github_repository("https://github.com/o"), None);
    }
}
