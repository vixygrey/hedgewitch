//! Checks a repository's threat model, `docs/threat-model.md`, where it has one
//! (decisions/threat-model-checks.md, requirements/threat-models.md).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::tend::{
    Block, Error, Kind, Problem, blocks, is_date, only_list, read, split_frontmatter,
};

/// Where the threat model lives, from the repository's root.
pub const THREAT_MODEL: &str = "docs/threat-model.md";
/// The sections a threat model opens with, in order.
const SECTIONS: [&str; 4] = [
    "Assets",
    "Adversaries and trust boundaries",
    "Threats",
    "Out of scope",
];
/// The column labels the threats table must have, in any order.
const COLUMNS: [&str; 5] = ["ID", "Threat", "Type", "Countered by", "Strength"];
/// The types a threat may have.
const TYPES: [&str; 3] = ["security", "privacy", "safety"];
/// The prefix every threat ID has.
const PREFIX: &str = "THREAT";

/// What the threat model needs to know about one requirement area.
#[derive(Debug, Clone, Default)]
pub struct KnownArea {
    /// The area's path, from the repository's root.
    pub path: String,
    /// The IDs under its `Requirements`.
    pub ids: BTreeSet<String>,
    /// The IDs its History retires.
    pub retired: BTreeSet<String>,
}

/// Checks the threat model, when `files` lists one, against the areas `known`. Each
/// finding fails in an audited repository, and elsewhere warns until
/// [`STRICT_FROM`](crate::tend::STRICT_FROM), then fails (threat-models' Purpose).
pub(crate) fn check(
    root: &Path,
    files: &[String],
    known: &[KnownArea],
    profile: &crate::audited::Profile,
    failures: &mut Vec<Problem>,
    warnings: &mut Vec<Problem>,
) -> Result<(), Error> {
    if !files.iter().any(|path| path == THREAT_MODEL) {
        return Ok(());
    }
    let text = read(root, THREAT_MODEL)?;
    let found = problems(&text, known)
        .into_iter()
        .map(|(line, message)| Problem {
            path: THREAT_MODEL.to_string(),
            line,
            message,
        });
    if profile.audited {
        failures.extend(found);
    } else {
        warnings.extend(found.map(|problem| Problem {
            message: crate::tend::staged(problem.message),
            ..problem
        }));
    }
    Ok(())
}

/// Every problem with the threat model's text, by line.
fn problems(text: &str, known: &[KnownArea]) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let (body, body_line) = match split_frontmatter(text) {
        Some((front, body, body_line)) => {
            frontmatter(front, &mut found);
            (body, body_line)
        }
        None => {
            found.push((
                1,
                "the threat model has no frontmatter. Start it with `reviewed: YYYY-MM-DD` \
                 between two `---` lines."
                    .to_string(),
            ));
            (text, 1)
        }
    };
    let line_of = |offset: usize| body_line + body[..offset].matches('\n').count();
    let blocks = blocks(body);
    let titles = blocks
        .iter()
        .filter(|block| matches!(block.kind, Kind::Heading(HeadingLevel::H1, _)))
        .count();
    if titles != 1 {
        found.push((
            body_line,
            format!("the threat model has {titles} `#` titles; it has exactly one."),
        ));
    }
    let sections: Vec<(usize, &str)> = blocks
        .iter()
        .enumerate()
        .filter_map(|(at, block)| match &block.kind {
            Kind::Heading(HeadingLevel::H2, heading) => Some((at, heading.as_str())),
            _ => None,
        })
        .collect();
    let opening: Vec<&str> = sections.iter().take(4).map(|(_, name)| *name).collect();
    if opening != SECTIONS {
        found.push((
            body_line,
            format!(
                "the threat model's first sections are {opening:?}; they are {SECTIONS:?}, in \
                 that order."
            ),
        ));
    }
    let section = |at: usize| -> &[Block] {
        let next = sections
            .iter()
            .map(|(index, _)| *index)
            .find(|index| *index > at)
            .unwrap_or(blocks.len());
        &blocks[at + 1..next]
    };
    let mut retired = BTreeSet::new();
    if let Some(position) = sections.iter().position(|(_, name)| *name == "History") {
        let (at, _) = sections[position];
        let line = line_of(blocks[at].start);
        if position + 1 != sections.len() {
            found.push((line, "the History section comes last.".to_string()));
        }
        match only_list(section(at)) {
            Some(items) => {
                for &(start, end) in items {
                    let item = crate::tend::list_item_text(&body[start..end]);
                    if !dated(item) {
                        found.push((
                            line_of(start),
                            "each History item starts with a date, `YYYY-MM-DD: `.".to_string(),
                        ));
                    }
                    for number in retirements(item) {
                        retired.insert(number);
                    }
                }
            }
            None => found.push((
                line,
                "the History section is one list of dated items, as IDS-2 sets out.".to_string(),
            )),
        }
    }
    if let Some(&(at, _)) = sections.iter().find(|(_, name)| *name == "Threats") {
        let heading_line = line_of(blocks[at].start);
        let inside = section(at);
        let range = match (inside.first(), inside.last()) {
            (Some(first), Some(last)) => first.start..last.end,
            _ => 0..0,
        };
        threats(
            body,
            range,
            heading_line,
            &line_of,
            &retired,
            known,
            &mut found,
        );
    }
    found.sort();
    found
}

/// Checks the frontmatter: exactly `reviewed`, a calendar date.
fn frontmatter(front: &str, found: &mut Vec<(usize, String)>) {
    let mut reviewed = false;
    for (offset, line) in front.lines().enumerate() {
        let number = offset + 2;
        match line.split_once(':') {
            Some(("reviewed", value)) if !reviewed => {
                reviewed = true;
                if !is_date(value.trim()) {
                    found.push((
                        number,
                        format!(
                            "reviewed is {:?}; it is a calendar date, `YYYY-MM-DD`.",
                            value.trim()
                        ),
                    ));
                }
            }
            _ => found.push((
                number,
                format!(
                    "the threat model's frontmatter holds only `reviewed`; this line is {line:?}."
                ),
            )),
        }
    }
    if !reviewed {
        found.push((
            1,
            "the threat model's frontmatter has no `reviewed` date.".to_string(),
        ));
    }
}

/// Whether a History item starts `YYYY-MM-DD: `.
fn dated(item: &str) -> bool {
    item.get(..10).is_some_and(is_date) && item[10..].starts_with(": ")
}

/// The threat numbers a History item retires: each `retired THREAT-N`.
fn retirements(item: &str) -> Vec<u64> {
    let mut found = Vec::new();
    let mut rest = item;
    let marker = format!("retired {PREFIX}-");
    while let Some(at) = rest.find(&marker) {
        rest = &rest[at + marker.len()..];
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if let Some(number) = threat_number(&digits) {
            found.push(number);
        }
    }
    found
}

/// N, when `digits` is a whole number from 1 without a leading zero.
fn threat_number(digits: &str) -> Option<u64> {
    if digits.is_empty() || digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// A cell's text: trimmed, with a code span around the whole of it unwrapped (THREATS-7).
fn cell(source: &str) -> &str {
    let trimmed = source.trim();
    match trimmed
        .strip_prefix('`')
        .and_then(|inner| inner.strip_suffix('`'))
    {
        Some(inner) if !inner.contains('`') => inner.trim(),
        _ => trimmed,
    }
}

/// One table: its header cells, and each row's cells and line.
struct Table {
    header: Vec<String>,
    rows: Vec<(usize, Vec<String>)>,
}

/// The tables in `body[range]`, each cell's source as written.
fn tables(
    body: &str,
    range: std::ops::Range<usize>,
    line_of: &dyn Fn(usize) -> usize,
) -> Vec<Table> {
    let text = &body[range.clone()];
    let mut found: Vec<Table> = Vec::new();
    let mut in_head = false;
    let mut row: Option<(usize, Vec<String>)> = None;
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    for (event, span) in Parser::new_ext(text, options).into_offset_iter() {
        let at = range.start + span.start;
        match event {
            Event::Start(Tag::Table(_)) => found.push(Table {
                header: Vec::new(),
                rows: Vec::new(),
            }),
            Event::Start(Tag::TableHead) => in_head = true,
            Event::End(TagEnd::TableHead) => in_head = false,
            Event::Start(Tag::TableRow) => row = Some((line_of(at), Vec::new())),
            Event::End(TagEnd::TableRow) => {
                if let (Some(row), Some(table)) = (row.take(), found.last_mut()) {
                    table.rows.push(row);
                }
            }
            Event::Start(Tag::TableCell) => {
                let source = text[span.clone()].trim().trim_matches('|').to_string();
                if in_head {
                    if let Some(table) = found.last_mut() {
                        table.header.push(cell(&source).to_string());
                    }
                } else if let Some((_, cells)) = row.as_mut() {
                    cells.push(source);
                }
            }
            _ => {}
        }
    }
    found
}

/// Checks the Threats section's table, its rows, and their citations.
fn threats(
    body: &str,
    range: std::ops::Range<usize>,
    heading_line: usize,
    line_of: &dyn Fn(usize) -> usize,
    retired: &BTreeSet<u64>,
    known: &[KnownArea],
    found: &mut Vec<(usize, String)>,
) {
    let tables = tables(body, range, line_of);
    let [table] = tables.as_slice() else {
        found.push((
            heading_line,
            format!(
                "the Threats section holds {} tables; it holds exactly one.",
                tables.len()
            ),
        ));
        return;
    };
    let mut columns = BTreeMap::new();
    for label in COLUMNS {
        let at: Vec<usize> = table
            .header
            .iter()
            .enumerate()
            .filter(|(_, cell)| cell.as_str() == label)
            .map(|(at, _)| at)
            .collect();
        match at.as_slice() {
            [at] => {
                columns.insert(label, *at);
            }
            _ => found.push((
                heading_line,
                format!(
                    "the threats table has {} {label:?} columns; it has exactly one of each of \
                     {COLUMNS:?}.",
                    at.len()
                ),
            )),
        }
    }
    if columns.len() != COLUMNS.len() {
        return;
    }
    let value = |cells: &[String], label: &str| -> String {
        cells
            .get(columns[label])
            .map_or("", |source| cell(source))
            .to_string()
    };
    let mut live = BTreeMap::new();
    for (line, cells) in &table.rows {
        let line = *line;
        let id = value(cells, "ID");
        match id
            .strip_prefix(&format!("{PREFIX}-"))
            .and_then(threat_number)
        {
            None => found.push((
                line,
                format!("{id:?} isn't a threat ID; it is THREAT-N, N a whole number from 1."),
            )),
            Some(number) => {
                if retired.contains(&number) {
                    found.push((
                        line,
                        format!("{id} is retired in the History; use a new number."),
                    ));
                }
                if let Some(first) = live.insert(number, line) {
                    found.push((
                        line,
                        format!("{id} is used twice; the first is on line {first}."),
                    ));
                }
            }
        }
        let kind = value(cells, "Type");
        if !TYPES.contains(&kind.as_str()) {
            found.push((
                line,
                format!("{id}: its Type is {kind:?}; it is security, privacy, or safety."),
            ));
        }
        if value(cells, "Strength").is_empty() {
            found.push((line, format!("{id}: its Strength is empty.")));
        }
        let countered = cells
            .get(columns["Countered by"])
            .map_or("", String::as_str);
        countered_by(&id, countered, line, known, found);
    }
    let highest = live.keys().chain(retired).max().copied().unwrap_or(0);
    for number in 1..=highest {
        if !live.contains_key(&number) && !retired.contains(&number) {
            found.push((
                heading_line,
                format!(
                    "{PREFIX}-{number} is neither a threat nor retired. Retire it with a History \
                     line, `YYYY-MM-DD: retired {PREFIX}-{number}, <why> (#N)`."
                ),
            ));
        }
    }
}

/// Checks one `Countered by` cell: requirement IDs, or an Accepted risk.
fn countered_by(
    id: &str,
    source: &str,
    line: usize,
    known: &[KnownArea],
    found: &mut Vec<(usize, String)>,
) {
    let text = cell(source);
    if let Some(accepted) = text.strip_prefix("Accepted:") {
        let parts = accepted.split_once("; by ").and_then(|(reason, rest)| {
            rest.split_once("; review by ")
                .map(|(who, date)| (reason.trim(), who.trim(), date.trim()))
        });
        match parts {
            None => found.push((line, neither(id))),
            Some((reason, who, date)) => {
                if reason.is_empty() || who.is_empty() || !is_date(date) {
                    found.push((
                        line,
                        format!(
                            "{id}: an Accepted threat gives its reason, who accepted it, and a \
                             review-by date, `YYYY-MM-DD`."
                        ),
                    ));
                }
            }
        }
        return;
    }
    let items: Vec<&str> = source.split(',').map(cell).collect();
    if !items.iter().all(|item| is_requirement_id(item)) {
        found.push((line, neither(id)));
        return;
    }
    for item in items {
        if known.iter().any(|area| area.ids.contains(item)) {
            continue;
        }
        let message = match known.iter().find(|area| area.retired.contains(item)) {
            Some(area) => format!("{id} cites {item}, which {} retired.", area.path),
            None => {
                format!("{id} cites {item}, which is no requirement in this repository's areas.")
            }
        };
        found.push((line, message));
    }
}

/// Each Accepted threat's ID and review-by date, as written, from the threats table: the one
/// whose header has `ID` and `Countered by` (WALKDOCS-11). A row whose cell can't be read
/// as THREATS-12 sets out is left out.
pub(crate) fn accepted(text: &str) -> Vec<(String, String)> {
    let body = split_frontmatter(text).map_or(text, |(_, body, _)| body);
    let mut found = Vec::new();
    for table in tables(body, 0..body.len(), &|_| 0) {
        let column = |label: &str| table.header.iter().position(|cell| cell == label);
        let (Some(id), Some(countered)) = (column("ID"), column("Countered by")) else {
            continue;
        };
        for (_, cells) in &table.rows {
            let date = cells
                .get(countered)
                .map(|source| cell(source))
                .and_then(|text| text.strip_prefix("Accepted:"))
                .and_then(|accepted| accepted.split_once("; by "))
                .and_then(|(_, rest)| rest.split_once("; review by "))
                .map(|(_, date)| date.trim().to_string());
            if let (Some(date), Some(id)) = (date, cells.get(id)) {
                found.push((cell(id).to_string(), date));
            }
        }
    }
    found
}

/// The message for a `Countered by` cell in neither form.
fn neither(id: &str) -> String {
    format!(
        "{id}: Countered by is requirement IDs separated by commas, or `Accepted: <reason>; by \
         <who>; review by YYYY-MM-DD`; write ranges out ID by ID."
    )
}

/// Whether `text` is a requirement ID: `PREFIX-N`, the prefix capitals and digits.
fn is_requirement_id(text: &str) -> bool {
    text.rsplit_once('-').is_some_and(|(prefix, number)| {
        prefix.starts_with(|c: char| c.is_ascii_uppercase())
            && prefix
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')
            && threat_number(number).is_some()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::temp_dir;
    use crate::requirements::Inputs;
    use std::process::Command;

    const MODEL: &str = "---
reviewed: 2026-12-21
---

# Threat model

What the vault protects.

## Assets

- Secrets.

## Adversaries and trust boundaries

- A thief of the vault file.

## Threats

| ID | Name | Threat | Type | Countered by | Strength |
| :--- | :--- | :--- | :--- | :--- | :--- |
| THREAT-1 | The Thief | Reads the vault file | security | VAULT-1, ¦VAULT-2¦ | Strong |
| ¦THREAT-2¦ | The Gossip | Learns the vault's size | privacy | Accepted: size leaks little; by Grey; review by 2027-06-30 | None |

## Out of scope

- A compromised machine.
";

    fn known() -> Vec<KnownArea> {
        vec![KnownArea {
            path: "docs/requirements/vault.md".to_string(),
            ids: ["VAULT-1", "VAULT-2"].map(str::to_string).into(),
            retired: ["VAULT-3"].map(str::to_string).into(),
        }]
    }

    fn found(text: &str) -> Vec<String> {
        problems(&text.replace('¦', "`"), &known())
            .into_iter()
            .map(|(line, message)| format!("{line}: {message}"))
            .collect()
    }

    fn assert_one(problems: &[String], wanted: &str) {
        assert!(
            problems.len() == 1 && problems[0].contains(wanted),
            "wanted one problem containing {wanted:?}, got {problems:#?}"
        );
    }

    fn with_row(row: &str) -> String {
        MODEL.replace(
            "\n\n## Out of scope",
            &format!("\n{row}\n\n## Out of scope"),
        )
    }

    fn repository(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let dir = temp_dir(&format!("threats-{name}"));
        let status = Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(["init", "-q"])
            .status()
            .unwrap();
        assert!(status.success());
        for (path, text) in files {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text.replace('¦', "`")).unwrap();
        }
        for (path, text) in crate::status::tests::FIXTURES {
            if !files.iter().any(|(listed, _)| *listed == path) {
                std::fs::write(dir.join(path), text).unwrap();
            }
        }
        dir
    }

    const AREA: &str = "---
area: vault
paths: [src/vault.rs]
anchored: false
---

# The vault

## Purpose

The vault keeps secrets.

## Requirements

- **VAULT-1:** The vault MUST refuse a key shorter than 32 bytes.
  Check: inspection of the key check.
- **VAULT-2:** The vault MUST lock after 300 seconds idle.
  Check: demonstration of the lock.

## Non-goals

- Sharing secrets.

## Related decisions

- None yet.

## History

- 2026-12-18: first recorded (#1).
";

    #[test]
    fn a_threat_model_in_the_format_passes() {
        assert_eq!(found(MODEL), Vec::<String>::new());
        let dir = repository(
            "in-format",
            &[
                ("docs/threat-model.md", MODEL),
                ("docs/requirements/vault.md", AREA),
            ],
        );
        let outcome = crate::tend::check(&dir, &Inputs::default()).unwrap();
        assert!(
            !outcome
                .warnings
                .iter()
                .any(|warning| warning.path == THREAT_MODEL),
            "{:#?}",
            outcome.warnings
        );
        let broken = MODEL.replace("VAULT-1, ¦VAULT-2¦", "VAULT-9");
        let dir = repository(
            "broken-citation",
            &[
                ("docs/threat-model.md", &broken),
                ("docs/requirements/vault.md", AREA),
            ],
        );
        let outcome = crate::tend::check(&dir, &Inputs::default()).unwrap();
        let ours: Vec<String> = outcome
            .warnings
            .iter()
            .filter(|warning| warning.path == THREAT_MODEL)
            .map(ToString::to_string)
            .collect();
        assert_eq!(
            ours,
            [
                "docs/threat-model.md:21: THREAT-1 cites VAULT-9, which is no requirement in this \
              repository's areas. This warns until v0.6.0, then fails."
            ]
        );
        assert_eq!(outcome.problems, []);
    }

    #[test]
    fn a_repository_without_a_threat_model_passes() {
        let dir = repository("none", &[("docs/requirements/vault.md", AREA)]);
        let outcome = crate::tend::check(&dir, &Inputs::default()).unwrap();
        assert!(!outcome.warnings.iter().any(|w| w.path == THREAT_MODEL));
    }

    #[test]
    fn the_frontmatter_holds_a_review_date() {
        assert_one(
            &found(&MODEL.replace("---\nreviewed: 2026-12-21\n---\n\n", "")),
            "1: the threat model has no frontmatter",
        );
        assert_one(
            &found(&MODEL.replace("2026-12-21\n---", "2026-02-30\n---")),
            "2: reviewed is \"2026-02-30\"",
        );
        assert_one(
            &found(&MODEL.replace(
                "reviewed: 2026-12-21\n",
                "reviewed: 2026-12-21\nowner: Grey\n",
            )),
            "3: the threat model's frontmatter holds only",
        );
        assert_one(
            &found(&MODEL.replace("reviewed: 2026-12-21\n", "")),
            "has no ¦reviewed¦ date".replace('¦', "`").as_str(),
        );
        assert_eq!(
            found(&MODEL.replace("2026-12-21\n---", "2099-01-01\n---")),
            Vec::<String>::new()
        );
    }

    #[test]
    fn the_sections_come_in_order() {
        assert_one(
            &found(&MODEL.replace("## Assets", "## What it guards")),
            "first sections are",
        );
        assert_one(
            &found(&MODEL.replace("## Out of scope", "## Notes\n\nNone.\n\n## Out of scope")),
            "first sections are",
        );
        assert_one(
            &found(&MODEL.replace("What the vault", "# Again\n\nWhat the vault")),
            "2 ¦#¦ titles".replace('¦', "`").as_str(),
        );
    }

    #[test]
    fn other_sections_may_follow() {
        let more = format!("{MODEL}\n## Review\n\nEach milestone.\n\n## Out of scope\n\nAgain.\n");
        assert_eq!(found(&more), Vec::<String>::new());
    }

    #[test]
    fn a_history_retires_threat_ids() {
        let retired =
            with_row("| THREAT-4 | The Mimic | Copies a key | security | VAULT-1 | Weak |");
        assert_one(&found(&retired), "THREAT-3 is neither a threat nor retired");
        let history = format!(
            "{retired}\n## History\n\n- 2026-12-21: retired THREAT-3, merged into THREAT-1 (#12).\n"
        );
        assert_eq!(found(&history), Vec::<String>::new());
        let undated = format!("{retired}\n## History\n\n- retired THREAT-3.\n");
        assert_one(&found(&undated), "starts with a date");
        let early = MODEL.replace(
            "## Out of scope",
            "## History\n\n- 2026-12-21: first written (#1).\n\n## Out of scope",
        );
        assert!(
            found(&early)
                .iter()
                .any(|p| p.contains("History section comes last"))
        );
        let prose = format!("{MODEL}\n## History\n\nIt began in 2026.\n");
        assert_one(&found(&prose), "one list of dated items");
    }

    #[test]
    fn the_threats_are_one_table_with_its_columns() {
        assert_one(
            &found(&MODEL.replace("| Countered by |", "| Counters |")),
            "0 \"Countered by\" columns",
        );
        assert_one(
            &found(
                &MODEL
                    .replace("| Strength |\n", "| Strength | Type |\n")
                    .replace(" :--- |\n", " :--- | :--- |\n"),
            ),
            "2 \"Type\" columns",
        );
        assert_one(
            &found(&MODEL.replace(
                "\n\n## Out of scope",
                "\n\n| A |\n| - |\n| b |\n\n## Out of scope",
            )),
            "holds 2 tables",
        );
    }

    #[test]
    fn cells_are_trimmed_and_unwrapped() {
        let spaced = MODEL.replace("| security |", "|   ¦security¦   |");
        assert_eq!(found(&spaced), Vec::<String>::new());
        assert_one(
            &found(&MODEL.replace("| security |", "| Security |")),
            "its Type is \"Security\"",
        );
    }

    #[test]
    fn threat_ids_are_numbered_from_1() {
        for bad in ["THREAT-0", "THREAT-01", "Threat-1", "THREAT-1a"] {
            let text = MODEL.replace("| THREAT-1 |", &format!("| {bad} |"));
            assert!(
                found(&text).iter().any(|p| p.contains("isn't a threat ID")),
                "{bad}: {:#?}",
                found(&text)
            );
        }
    }

    #[test]
    fn a_threat_id_is_used_once() {
        let twice = with_row("| THREAT-2 | The Echo | Repeats | safety | VAULT-1 | Weak |");
        assert_one(
            &found(&twice),
            "THREAT-2 is used twice; the first is on line 22",
        );
        let reused =
            format!("{MODEL}\n## History\n\n- 2026-12-21: retired THREAT-2, since merged (#12).\n");
        assert_one(&found(&reused), "THREAT-2 is retired in the History");
    }

    #[test]
    fn a_gap_in_the_threat_ids_needs_a_retirement_line() {
        let gap = with_row("| THREAT-5 | The Mimic | Copies a key | security | VAULT-1 | Weak |");
        let problems = found(&gap);
        assert_eq!(problems.len(), 2, "{problems:#?}");
        assert!(problems[0].contains("THREAT-3 is neither"));
        assert!(problems[1].contains("THREAT-4 is neither"));
    }

    #[test]
    fn each_threat_has_a_type_and_a_strength() {
        assert_one(
            &found(&MODEL.replace("| privacy |", "| integrity |")),
            "THREAT-2: its Type is \"integrity\"",
        );
        assert_one(
            &found(&MODEL.replace("| Strong |", "|   |")),
            "THREAT-1: its Strength is empty",
        );
    }

    #[test]
    fn a_threat_is_countered_or_accepted() {
        for bad in [
            "",
            "UNLOCK-1 to UNLOCK-12",
            "VAULT-1,",
            "VAULT-1, Accepted: fine; by Grey; review by 2027-01-01",
            "Accepted: fine, by Grey",
            "vault-1",
        ] {
            let text = MODEL.replace("VAULT-1, ¦VAULT-2¦", bad);
            assert_one(&found(&text), "THREAT-1: Countered by is requirement IDs");
        }
        let semicolon = MODEL.replace("size leaks little", "size leaks little; padding hides most");
        assert_eq!(found(&semicolon), Vec::<String>::new());
    }

    #[test]
    fn an_accepted_threat_names_its_reason_who_and_date() {
        for bad in [
            "Accepted: ; by Grey; review by 2027-06-30",
            "Accepted: fine; by ; review by 2027-06-30",
            "Accepted: fine; by Grey; review by 2027-13-01",
        ] {
            let text = MODEL.replace(
                "Accepted: size leaks little; by Grey; review by 2027-06-30",
                bad,
            );
            assert_one(
                &found(&text),
                "THREAT-2: an Accepted threat gives its reason",
            );
        }
    }

    #[test]
    fn a_citation_of_a_missing_or_retired_requirement_fails() {
        assert_one(
            &found(&MODEL.replace("VAULT-1, ¦VAULT-2¦", "VAULT-3")),
            "THREAT-1 cites VAULT-3, which docs/requirements/vault.md retired.",
        );
        assert_one(
            &found(&MODEL.replace("VAULT-1, ¦VAULT-2¦", "THREAT-2")),
            "THREAT-1 cites THREAT-2, which is no requirement in this repository's areas.",
        );
    }
}
