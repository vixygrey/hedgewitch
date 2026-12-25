//! Checks a repository's glossary, `docs/glossary.md`, where it has one, and warns where its
//! records and areas use a phrase an entry says to avoid (decisions/glossary-checks.md,
//! requirements/glossaries.md).

use std::path::Path;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use crate::tend::{
    Error, Kind, Problem, blocks, list_item_text, local_target, read, split_frontmatter,
};

/// Where the glossary lives, from the repository's root.
pub const GLOSSARY: &str = "docs/glossary.md";

/// One glossary entry, as far as the checks need it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    line: usize,
    term: String,
    /// Each phrase to avoid, as written, and its lowercase words.
    avoid: Vec<(String, Vec<String>)>,
}

/// Checks the glossary, when `files` lists one, and the records and areas for its avoided
/// phrases. The glossary's own failures are problems; a use of an avoided phrase is a warning
/// (GLOSS-9).
pub(crate) fn check(
    root: &Path,
    files: &[String],
    searched: &[String],
    problems: &mut Vec<Problem>,
    warnings: &mut Vec<Problem>,
) -> Result<(), Error> {
    if !files.iter().any(|path| path == GLOSSARY) {
        return Ok(());
    }
    let text = read(root, GLOSSARY)?;
    let (entries, found) = entries(&text);
    for (line, message) in found {
        problems.push(Problem {
            path: GLOSSARY.to_string(),
            line,
            message,
        });
    }
    for (line, message) in link_problems(root, &text) {
        problems.push(Problem {
            path: GLOSSARY.to_string(),
            line,
            message,
        });
    }
    let avoided = avoided(&entries);
    if avoided.is_empty() {
        return Ok(());
    }
    for path in searched {
        let text = read(root, path)?;
        for (line, phrase, term) in uses(&text, &avoided) {
            warnings.push(Problem {
                path: path.clone(),
                line,
                message: format!(
                    "{phrase:?} is a name the glossary says to avoid; use {term} ({GLOSSARY})."
                ),
            });
        }
    }
    Ok(())
}

/// The glossary's entries, and every problem with them, by line.
fn entries(text: &str) -> (Vec<Entry>, Vec<(usize, String)>) {
    let (body, body_line) = match split_frontmatter(text) {
        Some((_, body, line)) => (body, line),
        None => (text, 1),
    };
    let line_of = |offset: usize| body_line + body[..offset].matches('\n').count();
    let mut found: Vec<Entry> = Vec::new();
    let mut problems = Vec::new();
    for block in blocks(body) {
        let Kind::List(items) = block.kind else {
            continue;
        };
        for (start, end) in items {
            let line = line_of(start);
            let source = list_item_text(&body[start..end]);
            let mut lines = source.lines();
            let first = lines.next().unwrap_or("");
            let Some(term) = term(first) else {
                problems.push((
                    line,
                    "a glossary entry is a term in bold, an optional parenthesis, a colon, and its \
                     meaning, such as `**Store**: the database.`"
                        .to_string(),
                ));
                continue;
            };
            if let Some(earlier) = found
                .iter()
                .find(|entry| entry.term.to_lowercase() == term.to_lowercase())
            {
                problems.push((
                    line,
                    format!(
                        "{term} is defined twice; the first is on line {}.",
                        earlier.line
                    ),
                ));
            }
            let mut avoid = Vec::new();
            let mut not_lines = 0;
            for (offset, rest) in lines.enumerate() {
                let rest = rest.trim_start();
                let Some(phrases) = rest.strip_prefix("Not:") else {
                    continue;
                };
                not_lines += 1;
                if not_lines == 2 {
                    problems.push((
                        line + offset + 1,
                        format!("{term} has two `Not:` lines; put every phrase on one."),
                    ));
                }
                for phrase in phrases.split(',') {
                    let phrase = phrase.trim();
                    let phrase = phrase.strip_suffix('.').unwrap_or(phrase).trim();
                    let words = words(phrase);
                    if words.is_empty() {
                        problems.push((
                            line + offset + 1,
                            format!("{term}'s `Not:` line has an empty phrase."),
                        ));
                    } else {
                        avoid.push((phrase.to_string(), words));
                    }
                }
            }
            found.push(Entry { line, term, avoid });
        }
    }
    (found, problems)
}

/// The term of an entry's first line, when the line is in the format (GLOSS-3).
fn term(first: &str) -> Option<String> {
    let rest = first.strip_prefix("**")?;
    let (term, mut rest) = rest.split_once("**")?;
    if term.trim().is_empty() || term.ends_with(':') {
        return None;
    }
    if let Some(inside) = rest.strip_prefix(" (") {
        let mut depth = 1;
        let mut close = None;
        for (at, c) in inside.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(at);
                        break;
                    }
                }
                _ => {}
            }
        }
        rest = &inside[close? + 1..];
    }
    let meaning = rest.strip_prefix(": ")?;
    (!meaning.trim().is_empty()).then(|| term.to_string())
}

/// The relative links in the glossary that lead nowhere, other than those TEND-8 reports.
fn link_problems(root: &Path, text: &str) -> Vec<(usize, String)> {
    let mut problems = Vec::new();
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
        let (Event::Start(Tag::Link { dest_url, .. }) | Event::Start(Tag::Image { dest_url, .. })) =
            event
        else {
            continue;
        };
        let Some(target) = local_target(GLOSSARY, &dest_url) else {
            continue;
        };
        let reported = std::iter::once("docs/decisions")
            .chain(crate::requirements::SPEC_DIRS)
            .any(|dir| target.starts_with(dir));
        if !reported && !root.join(&target).exists() {
            problems.push((
                text[..range.start].matches('\n').count() + 1,
                format!(
                    "the link to {dest_url} leads nowhere: there is no {}.",
                    target.display()
                ),
            ));
        }
    }
    problems
}

/// Every phrase to avoid, as written, its words, and the term of the first entry listing it.
fn avoided(entries: &[Entry]) -> Vec<(String, Vec<String>, String)> {
    let mut found: Vec<(String, Vec<String>, String)> = Vec::new();
    for entry in entries {
        for (phrase, words) in &entry.avoid {
            if !found.iter().any(|(_, known, _)| known == words) {
                found.push((phrase.clone(), words.clone(), entry.term.clone()));
            }
        }
    }
    found
}

/// The lowercase words of `text`: runs of letters and digits, so a hyphen separates words.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Each use of an avoided phrase in a record or area, outside frontmatter, History, code, and
/// link targets: its line, the phrase as the glossary writes it, and the term to use. One per
/// phrase and line.
fn uses(text: &str, avoided: &[(String, Vec<String>, String)]) -> Vec<(usize, String, String)> {
    let (body, body_line) = match split_frontmatter(text) {
        Some((_, body, line)) => (body, line),
        None => (text, 1),
    };
    let body = match body.find("\n## History") {
        Some(at) => &body[..=at],
        None => body,
    };
    let line_of = |offset: usize| body_line + body[..offset].matches('\n').count();
    // Runs of words that a phrase may span: a run ends at a block's end and at code.
    let mut runs: Vec<Vec<(String, usize)>> = vec![Vec::new()];
    let mut in_code = false;
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    for (event, range) in Parser::new_ext(body, options).into_offset_iter() {
        match event {
            Event::Start(Tag::CodeBlock(_)) => in_code = true,
            Event::End(TagEnd::CodeBlock) => {
                in_code = false;
                runs.push(Vec::new());
            }
            Event::Text(text) | Event::Html(text) | Event::InlineHtml(text) if !in_code => {
                let source = &body[range.clone()];
                let mut cursor = 0;
                for piece in text.split(|c: char| !c.is_alphanumeric()) {
                    if piece.is_empty() {
                        continue;
                    }
                    let at = match source[cursor..].find(piece) {
                        Some(found) => {
                            cursor += found + piece.len();
                            range.start + cursor - piece.len()
                        }
                        None => range.start,
                    };
                    if let Some(run) = runs.last_mut() {
                        run.push((piece.to_lowercase(), line_of(at)));
                    }
                }
            }
            Event::SoftBreak | Event::HardBreak => {}
            Event::End(
                TagEnd::Emphasis
                | TagEnd::Strong
                | TagEnd::Strikethrough
                | TagEnd::Link
                | TagEnd::Image,
            ) => {}
            Event::Code(_) | Event::End(_) | Event::Rule => runs.push(Vec::new()),
            _ => {}
        }
    }
    let mut found: Vec<(usize, String, String)> = Vec::new();
    for run in &runs {
        for (phrase, words, term) in avoided {
            for (at, window) in run.windows(words.len()).enumerate() {
                if window.iter().map(|(word, _)| word).eq(words.iter()) {
                    let line = run[at].1;
                    if !found.iter().any(|(l, p, _)| *l == line && p == phrase) {
                        found.push((line, phrase.clone(), term.clone()));
                    }
                }
            }
        }
    }
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::temp_dir;
    use crate::requirements::Inputs;
    use std::process::Command;

    const GLOSSARY_TEXT: &str = "# Glossary

Each entry gives the term and its meaning.

## Structure

- **Store** (¦Store¦): the SQLite database ([store](decisions/store.md)).
  Not: database file, state db.
- **Writer task** (the one writer): the single task that applies every write,
  in order.

## Index

1. **Tier**: how a file is indexed.
";

    const AREA: &str = "---
spec: vault
paths: [src/vault.rs]
anchored: false
---

# The vault

## Purpose

The vault keeps the state DB.

## Requirements

- **VAULT-1:** The vault MUST write the database
  file once (see ¦database file¦).
  Check: inspection of the [database file](https://example.com/database-file).

## Non-goals

- A **database** *file* shared with others.

## Related decisions

- None yet.

## History

- 2026-12-21: first written, with the state db (#1).
";

    fn repository(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let dir = temp_dir(&format!("glossary-{name}"));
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
        dir
    }

    fn problems_in(text: &str) -> Vec<String> {
        entries(&text.replace('¦', "`"))
            .1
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

    fn glossary_warnings(dir: &Path) -> Vec<String> {
        crate::tend::check(dir, &Inputs::default())
            .unwrap()
            .warnings
            .iter()
            .filter(|w| w.path == GLOSSARY || w.message.contains("the glossary says to avoid"))
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn a_glossary_in_the_format_passes() {
        assert_eq!(problems_in(GLOSSARY_TEXT), Vec::<String>::new());
        let dir = repository(
            "in-format",
            &[
                (GLOSSARY, GLOSSARY_TEXT),
                ("docs/decisions/store.md", "# Store\n"),
            ],
        );
        assert_eq!(glossary_warnings(&dir), Vec::<String>::new());
    }

    #[test]
    fn a_repository_without_a_glossary_passes() {
        let dir = repository("none", &[("docs/specs/vault.md", AREA)]);
        assert_eq!(glossary_warnings(&dir), Vec::<String>::new());
    }

    #[test]
    fn every_top_level_item_is_an_entry() {
        let (found, _) = entries(&GLOSSARY_TEXT.replace('¦', "`"));
        let terms: Vec<&str> = found.iter().map(|entry| entry.term.as_str()).collect();
        assert_eq!(terms, ["Store", "Writer task", "Tier"]);
        assert_eq!(found[2].line, 14);
        let nested = GLOSSARY_TEXT.replace("  in order.", "  in order.\n  - a nested note.");
        assert_eq!(problems_in(&nested), Vec::<String>::new());
    }

    #[test]
    fn an_entry_is_a_bold_term_and_its_meaning() {
        for bad in [
            "- **Store:** the database.",
            "- **** : nothing.",
            "- Store: the database.",
            "- **Store** (a) (b): the database.",
            "- **Store** (unclosed: the database.",
            "- **Store**:",
            "- **Store**:\n  the database.",
            "- [links](decisions/store.md)",
        ] {
            let text = GLOSSARY_TEXT.replace("1. **Tier**: how a file is indexed.", bad);
            assert_one(&problems_in(&text), "a glossary entry is a term in bold");
        }
        let nested = GLOSSARY_TEXT.replace("(the one writer)", "(the (only) writer)");
        assert_eq!(problems_in(&nested), Vec::<String>::new());
    }

    #[test]
    fn a_term_is_defined_once() {
        let twice = GLOSSARY_TEXT.replace("**Tier**", "**STORE**");
        assert_one(
            &problems_in(&twice),
            "14: STORE is defined twice; the first is on line 7.",
        );
    }

    #[test]
    fn not_lines_list_phrases_to_avoid() {
        let (found, _) = entries(GLOSSARY_TEXT);
        let phrases: Vec<&str> = found[0].avoid.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(phrases, ["database file", "state db"]);
        assert!(found[1].avoid.is_empty());
        let nested =
            GLOSSARY_TEXT.replace("  Not: database file, state db.", "  - Not: database file.");
        assert!(entries(&nested).0[0].avoid.is_empty());
    }

    #[test]
    fn a_second_not_line_or_an_empty_phrase_fails() {
        let twice = GLOSSARY_TEXT.replace("state db.", "state db.\n  Not: store file.");
        assert_one(
            &problems_in(&twice),
            "9: Store has two ¦Not:¦ lines".replace('¦', "`").as_str(),
        );
        for bad in [
            "Not:",
            "Not: database file,",
            "Not: , state db",
            "Not: a,, b",
        ] {
            let text = GLOSSARY_TEXT.replace("Not: database file, state db.", bad);
            assert_one(&problems_in(&text), "has an empty phrase");
        }
    }

    #[test]
    fn links_in_the_glossary_must_resolve() {
        let dir = repository(
            "links",
            &[(
                GLOSSARY,
                &GLOSSARY_TEXT.replace("indexed.", "indexed ([tiers](design/tiers.md))."),
            )],
        );
        assert_eq!(glossary_warnings(&dir), Vec::<String>::new());
        let problems = crate::tend::check(&dir, &Inputs::default())
            .unwrap()
            .problems;
        assert!(
            problems.iter().any(|p| p.to_string()
                == "docs/glossary.md:14: the link to design/tiers.md leads nowhere: there is no \
                    docs/design/tiers.md."),
            "{problems:#?}"
        );
        assert!(
            problems
                .iter()
                .any(|p| p.message.contains("decisions/store.md")),
            "TEND-8 reports the decision link: {problems:#?}"
        );
    }

    #[test]
    fn avoided_phrases_are_sought_in_records_and_areas() {
        let dir = repository(
            "sought",
            &[
                (GLOSSARY, GLOSSARY_TEXT),
                (
                    "docs/decisions/store.md",
                    "---\nstatus: accepted\n---\n\n# Store\n\nThe database file.\n",
                ),
                ("docs/specs/vault.md", AREA),
                ("docs/design.md", "# Design\n\nThe database file.\n"),
                ("README.md", "The database file.\n"),
            ],
        );
        let paths: Vec<String> = glossary_warnings(&dir)
            .iter()
            .map(|w| w.split(':').next().unwrap().to_string())
            .collect();
        assert!(
            paths.contains(&"docs/decisions/store.md".to_string()),
            "{paths:?}"
        );
        assert!(
            paths.contains(&"docs/specs/vault.md".to_string()),
            "{paths:?}"
        );
        assert!(
            !paths
                .iter()
                .any(|p| p == "docs/design.md" || p == "README.md"),
            "{paths:?}"
        );
    }

    #[test]
    fn avoided_phrases_warn_in_records_and_areas() {
        let (found, _) = entries(GLOSSARY_TEXT);
        let uses = uses(&AREA.replace('¦', "`"), &avoided(&found));
        assert_eq!(
            uses,
            [
                (11, "state db".to_string(), "Store".to_string()),
                (15, "database file".to_string(), "Store".to_string()),
                (17, "database file".to_string(), "Store".to_string()),
                (21, "database file".to_string(), "Store".to_string()),
            ]
        );
        let message = format!(
            "{:?} is a name the glossary says to avoid; use {} ({GLOSSARY}).",
            uses[0].1, uses[0].2
        );
        assert_eq!(
            message,
            "\"state db\" is a name the glossary says to avoid; use Store (docs/glossary.md)."
        );
    }

    #[test]
    fn avoided_phrases_match_whole_words_outside_code() {
        let (found, _) = entries(GLOSSARY_TEXT);
        let avoided = avoided(&found);
        let area = |line: &str| format!("# A\n\n{line}\n");
        assert_eq!(
            uses(&area("A Database-File in 2 parts."), &avoided).len(),
            1
        );
        assert_eq!(uses(&area("The databases file."), &avoided).len(), 0);
        assert_eq!(uses(&area("The `database file`."), &avoided).len(), 0);
        assert_eq!(uses(&area("~~~\ndatabase file\n~~~"), &avoided).len(), 0);
        assert_eq!(
            uses(&area("[the docs](database-file.md)"), &avoided).len(),
            0
        );
        assert_eq!(
            uses(&area("The database file and the database file."), &avoided).len(),
            1
        );
    }
}
