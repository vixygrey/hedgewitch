//! Muniment's audited profile: whether a repository opts in, and the documents and template it
//! then needs (decisions/audited-profile-checks.md, requirements/audited.md).

use std::ops::Range;
use std::path::Path;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag};

use crate::requirements::{is_area_path, parse_list};
use crate::tend::{Error, Kind, Problem, TO_BE_WRITTEN, blocks, is_date, read, split_frontmatter};

/// The record that switches the profile on.
pub const AUDITED: &str = "docs/decisions/audited.md";
/// The documents an audited repository holds, besides its records and areas.
pub const DOCUMENTS: [&str; 3] = [
    "docs/threat-model.md",
    "docs/data-inventory.md",
    "AI-DECLARATION.md",
];
/// Where GitHub looks for a pull request template, in its order.
pub const TEMPLATES: [&str; 3] = [
    ".github/pull_request_template.md",
    "pull_request_template.md",
    "docs/pull_request_template.md",
];

/// Whether the repository is audited, and the sources its areas default to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Profile {
    pub audited: bool,
    /// The audited record's `sources`, when it names any.
    pub sources: Vec<String>,
    /// The audited record's `adopted` and its line, when it has one (AUDITED-10).
    pub adopted: Option<(usize, String)>,
}

/// Reads the profile from `audited.md`, when `files` lists it, failing on a `sources` that isn't
/// a non-empty list (AUDITED-1, AUDITED-2).
pub(crate) fn profile(
    root: &Path,
    files: &[String],
    problems: &mut Vec<Problem>,
) -> Result<Profile, Error> {
    if !files.iter().any(|path| path == AUDITED) {
        return Ok(Profile::default());
    }
    let text = read(root, AUDITED)?;
    let Some((front, ..)) = split_frontmatter(&text) else {
        return Ok(Profile::default());
    };
    let mut status = None;
    let mut scope = None;
    let mut sources = Vec::new();
    let mut adopted = None;
    for (offset, line) in front.lines().enumerate() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key {
            "status" => status = Some(value),
            "scope" => scope = Some(value),
            "adopted" => adopted = Some((offset + 2, value.to_string())),
            "sources" => match parse_list(value) {
                Some(list) if !list.is_empty() => sources = list,
                _ => problems.push(Problem {
                    path: AUDITED.to_string(),
                    line: offset + 2,
                    message: format!(
                        "sources is {value:?}; it is a non-empty list of the regulations, \
                         standards, or customers areas answer to, such as [GDPR, ISO 27001]."
                    ),
                }),
            },
            _ => {}
        }
    }
    Ok(Profile {
        audited: status == Some("accepted") && scope == Some("repo"),
        sources,
        adopted,
    })
}

/// Fails a missing document or template section while audited (AUDITED-4 to AUDITED-6), and
/// each placeholder left in a drafted document (AUDITED-9).
pub(crate) fn check(
    root: &Path,
    files: &[String],
    profile: &Profile,
    problems: &mut Vec<Problem>,
) -> Result<(), Error> {
    if profile.audited {
        for document in DOCUMENTS {
            if !files.iter().any(|path| path == document) {
                problems.push(Problem {
                    path: AUDITED.to_string(),
                    line: 1,
                    message: format!(
                        "the repository is audited, but has no {document}; write it, or run \
                         `hedgewitch tend --adopt audited` to draft it."
                    ),
                });
            }
        }
        problems.extend(template_problem(root, files)?);
        // The first day releases owe evidence (AUDITED-10).
        match &profile.adopted {
            None => problems.push(Problem {
                path: AUDITED.to_string(),
                line: 1,
                message: "the repository is audited, but audited.md has no `adopted`; add \
                          `adopted: YYYY-MM-DD`, the first day releases owe evidence."
                    .to_string(),
            }),
            Some((line, value)) if !is_date(value) => problems.push(Problem {
                path: AUDITED.to_string(),
                line: *line,
                message: format!(
                    "adopted is {value:?}; it is a real date, written YYYY-MM-DD, the first day \
                     releases owe evidence."
                ),
            }),
            Some(_) => {}
        }
    }
    for path in files
        .iter()
        .filter(|path| is_area_path(path) || DOCUMENTS.contains(&path.as_str()))
    {
        let text = read(root, path)?;
        for line in placeholder_lines(&text) {
            problems.push(Problem {
                path: path.clone(),
                line,
                message:
                    "this was left for a person to write (tend --migrate or --adopt); write it."
                        .to_string(),
            });
        }
    }
    Ok(())
}

/// The pull request template: the first of [`TEMPLATES`] that `files` lists, ignoring case.
pub(crate) fn template(files: &[String]) -> Option<&String> {
    TEMPLATES
        .iter()
        .find_map(|wanted| files.iter().find(|path| path.eq_ignore_ascii_case(wanted)))
}

/// What is wrong with the template's `## AI assistance` section, if anything (AUDITED-5).
pub(crate) fn template_problem(root: &Path, files: &[String]) -> Result<Option<Problem>, Error> {
    let Some(path) = template(files) else {
        return Ok(Some(Problem {
            path: AUDITED.to_string(),
            line: 1,
            message: "the repository is audited, but has no pull request template; add \
                      .github/pull_request_template.md with `## AI assistance` after \
                      `## Verification`."
                .to_string(),
        }));
    };
    let text = read(root, path)?;
    let headings: Vec<(usize, String)> = blocks(&text)
        .into_iter()
        .filter_map(|block| match block.kind {
            Kind::Heading(HeadingLevel::H2, title) => {
                Some((1 + text[..block.start].matches('\n').count(), title))
            }
            _ => None,
        })
        .collect();
    let Some(at) = headings
        .iter()
        .position(|(_, title)| title == "Verification")
    else {
        return Ok(Some(Problem {
            path: path.clone(),
            line: 1,
            message: "the template has no `## Verification` section; the audited profile puts \
                      `## AI assistance` right after it."
                .to_string(),
        }));
    };
    Ok(match headings.get(at + 1) {
        Some((_, title)) if title == "AI assistance" => None,
        _ => Some(Problem {
            path: path.clone(),
            line: headings[at].0,
            message: "the next section after `## Verification` is `## AI assistance`, asking \
                      what AI assistance the change had."
                .to_string(),
        }),
    })
}

/// The lines holding the placeholder outside code spans and blocks, frontmatter included.
pub(crate) fn placeholder_lines(text: &str) -> Vec<usize> {
    let code = code_ranges(text);
    let mut lines: Vec<usize> = text
        .match_indices(TO_BE_WRITTEN)
        .filter(|(at, _)| !code.iter().any(|range| range.contains(at)))
        .map(|(at, _)| 1 + text[..at].matches('\n').count())
        .collect();
    lines.dedup();
    lines
}

/// The byte ranges of code spans and fenced or indented code in `text`.
fn code_ranges(text: &str) -> Vec<Range<usize>> {
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    Parser::new_ext(text, options)
        .into_offset_iter()
        .filter_map(|(event, range)| {
            matches!(event, Event::Code(_) | Event::Start(Tag::CodeBlock(_))).then_some(range)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::temp_dir;
    use crate::requirements::Inputs;
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static RUNS: AtomicUsize = AtomicUsize::new(0);

    const RECORD: &str = "---
status: accepted
area: profile
scope: repo
sources: [GDPR, ISO 27001]
adopted: 2026-12-21
---

# Audited

This repository follows Muniment's audited profile.
";

    const TEMPLATE: &str = "## What changed and why

## Verification

## AI assistance

## Follow-up issues
";

    const AREA: &str = "---
area: vault
paths: [src/vault.rs]
anchored: false
---

# The vault

Requirements for the vault.

## Purpose

The vault keeps secrets.

## Requirements

- **VAULT-1:** The vault MUST refuse a key shorter than 32 bytes.
  Check: inspection of the key check.

## Non-goals

- Sharing secrets.

## Related decisions

- None yet.
";

    fn repository(files: &[(&str, &str)]) -> PathBuf {
        let dir = temp_dir(&format!("audited-{}", RUNS.fetch_add(1, Ordering::SeqCst)));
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
            std::fs::write(path, text).unwrap();
        }
        for (path, text) in crate::status::tests::FIXTURES {
            if !files.iter().any(|(listed, _)| *listed == path) {
                std::fs::write(dir.join(path), text).unwrap();
            }
        }
        dir
    }

    /// An audited repository with every document, a template, and `extra`.
    fn audited(extra: &[(&str, &str)]) -> PathBuf {
        let mut files = vec![
            (AUDITED, RECORD),
            ("docs/data-inventory.md", "# Data inventory\n"),
            ("AI-DECLARATION.md", "# AI declaration\n"),
            (".github/pull_request_template.md", TEMPLATE),
        ];
        files.extend_from_slice(extra);
        repository(&files)
    }

    fn read_profile(dir: &Path) -> (Profile, Vec<String>) {
        let files = crate::tend::files(dir).unwrap();
        let mut problems = Vec::new();
        let profile = profile(dir, &files, &mut problems).unwrap();
        (profile, problems.iter().map(ToString::to_string).collect())
    }

    fn messages(problems: &[Problem]) -> Vec<String> {
        problems.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn an_accepted_audited_record_switches_the_profile_on() {
        assert!(read_profile(&repository(&[(AUDITED, RECORD)])).0.audited);
        for (from, to) in [
            ("status: accepted", "status: proposed"),
            ("scope: repo", "scope: estate"),
            ("status: accepted\n", ""),
        ] {
            let dir = repository(&[(AUDITED, &RECORD.replace(from, to))]);
            assert!(!read_profile(&dir).0.audited, "{to}");
        }
        assert_eq!(read_profile(&repository(&[])).0, Profile::default());
    }

    #[test]
    fn the_audited_record_may_name_sources() {
        let dir = repository(&[(AUDITED, RECORD)]);
        assert_eq!(
            read_profile(&dir),
            (
                Profile {
                    audited: true,
                    sources: vec!["GDPR".to_string(), "ISO 27001".to_string()],
                    adopted: Some((6, "2026-12-21".to_string())),
                },
                vec![]
            )
        );
        let outcome = crate::tend::check(&dir, &Inputs::default()).unwrap();
        assert!(
            !messages(&outcome.problems)
                .iter()
                .any(|problem| problem.contains("no key \"sources\"")),
            "{:#?}",
            outcome.problems
        );
        for broken in ["sources: []", "sources: GDPR"] {
            let dir = repository(&[(
                AUDITED,
                &RECORD.replace("sources: [GDPR, ISO 27001]", broken),
            )]);
            let (profile, problems) = read_profile(&dir);
            assert_eq!(profile.sources, Vec::<String>::new());
            assert_eq!(problems.len(), 1, "{problems:#?}");
            assert!(
                problems[0].starts_with("docs/decisions/audited.md:5: sources is "),
                "{problems:#?}"
            );
        }
    }

    #[test]
    fn areas_default_to_the_audited_records_sources() {
        let own = AREA
            .replace("anchored: false\n", "anchored: false\nsources: [PCI DSS]\n")
            .replace("area: vault", "area: keys");
        let dir = audited(&[
            ("docs/requirements/vault.md", AREA),
            ("docs/requirements/keys.md", &own),
        ]);
        let outcome = crate::tend::check(&dir, &Inputs::default()).unwrap();
        let all = [messages(&outcome.problems), messages(&outcome.warnings)].concat();
        assert!(
            !all.iter().any(|found| found.contains("has no `sources`")),
            "{all:#?}"
        );
        let sources: Vec<(&str, Vec<String>)> = outcome
            .rows
            .iter()
            .map(|row| (row.area.as_str(), row.sources.clone()))
            .collect();
        assert_eq!(
            sources,
            [
                ("keys", vec!["PCI DSS".to_string()]),
                ("vault", vec!["GDPR".to_string(), "ISO 27001".to_string()]),
            ]
        );
    }

    #[test]
    fn audited_documents_must_exist() {
        let dir = repository(&[
            (AUDITED, RECORD),
            (".github/pull_request_template.md", TEMPLATE),
        ]);
        let outcome = crate::tend::check(&dir, &Inputs::default()).unwrap();
        let missing: Vec<String> = messages(&outcome.problems)
            .into_iter()
            .filter(|problem| problem.contains("the repository is audited, but has no"))
            .collect();
        assert_eq!(missing.len(), 3, "{missing:#?}");
        for (found, document) in missing.iter().zip(DOCUMENTS) {
            assert!(
                found.starts_with(&format!(
                    "docs/decisions/audited.md:1: the repository is audited, but has no {document};"
                )),
                "{found}"
            );
        }
        let whole = audited(&[("docs/threat-model.md", "# Threat model\n")]);
        let outcome = crate::tend::check(&whole, &Inputs::default()).unwrap();
        assert!(
            !messages(&outcome.problems)
                .iter()
                .any(|problem| problem.contains("is audited")),
            "{:#?}",
            outcome.problems
        );
        let proposed = repository(&[(AUDITED, &RECORD.replace("accepted", "proposed"))]);
        let outcome = crate::tend::check(&proposed, &Inputs::default()).unwrap();
        assert!(
            !messages(&outcome.problems)
                .iter()
                .any(|problem| problem.contains("is audited")),
            "{:#?}",
            outcome.problems
        );
    }

    #[test]
    fn the_template_asks_about_ai_assistance() {
        let problem_with = |template: Option<&str>| {
            let mut files = vec![(AUDITED, RECORD)];
            if let Some(text) = template {
                files.push((".github/pull_request_template.md", text));
            }
            let dir = repository(&files);
            template_problem(&dir, &crate::tend::files(&dir).unwrap())
                .unwrap()
                .map(|problem| problem.to_string())
        };
        assert_eq!(problem_with(Some(TEMPLATE)), None);
        assert!(problem_with(None).unwrap().starts_with("docs/decisions/audited.md:1: the repository is audited, but has no pull request template"));
        assert!(
            problem_with(Some("## What changed\n\n## AI assistance\n"))
                .unwrap()
                .starts_with(
                    ".github/pull_request_template.md:1: the template has no `## Verification`"
                )
        );
        for wrong in [
            "## What changed\n\n## Verification\n\n## Follow-up issues\n\n## AI assistance\n",
            "## What changed\n\n## Verification\n\n## AI Assistance\n",
            "## What changed\n\n## Verification\n",
        ] {
            assert_eq!(
                problem_with(Some(wrong)).as_deref(),
                Some(
                    ".github/pull_request_template.md:3: the next section after `## Verification` is `## AI assistance`, asking what AI assistance the change had."
                ),
                "{wrong}"
            );
        }
        assert_eq!(
            problem_with(Some("## Verification\n\n### Steps\n\n## AI assistance\n")),
            None
        );
    }

    #[test]
    fn the_template_is_found_where_github_looks() {
        let listed = |paths: &[&str]| paths.iter().map(ToString::to_string).collect::<Vec<_>>();
        let files = listed(&["docs/pull_request_template.md", "PULL_REQUEST_TEMPLATE.md"]);
        assert_eq!(
            template(&files).map(String::as_str),
            Some("PULL_REQUEST_TEMPLATE.md")
        );
        let files = listed(&[
            "docs/pull_request_template.md",
            "pull_request_template.md",
            ".github/Pull_Request_Template.md",
        ]);
        assert_eq!(
            template(&files).map(String::as_str),
            Some(".github/Pull_Request_Template.md")
        );
        let files = listed(&["docs/PULL_REQUEST_TEMPLATE.md"]);
        assert_eq!(
            template(&files).map(String::as_str),
            Some("docs/PULL_REQUEST_TEMPLATE.md")
        );
        let files = listed(&[
            ".github/PULL_REQUEST_TEMPLATE/feature.md",
            "src/pull_request_template.md",
        ]);
        assert_eq!(template(&files), None);
    }

    #[test]
    fn metadata_findings_fail_only_when_audited() {
        let found = |dir: &Path| {
            let outcome = crate::tend::check(dir, &Inputs::default()).unwrap();
            let metadata = |problems: &[Problem]| -> Vec<String> {
                messages(problems)
                    .into_iter()
                    .filter(|found| found.contains("has no `type`"))
                    .collect()
            };
            (metadata(&outcome.problems), metadata(&outcome.warnings))
        };
        let (problems, warnings) = found(&audited(&[("docs/requirements/vault.md", AREA)]));
        assert!(warnings.is_empty(), "{warnings:#?}");
        assert!(!problems.is_empty(), "{problems:#?}");
        let (problems, warnings) = found(&repository(&[("docs/requirements/vault.md", AREA)]));
        assert!(problems.is_empty(), "{problems:#?}");
        assert!(!warnings.is_empty(), "{warnings:#?}");
        assert!(
            warnings
                .iter()
                .all(|warning| !warning.contains("warns until")),
            "{warnings:#?}"
        );
    }

    #[test]
    fn threat_model_findings_fail_when_audited_and_warn_until_v0_6_0_elsewhere() {
        let model = "---\nreviewed: 2026-12-01\n---\n\n# Threat model\n";
        let found = |dir: &Path| {
            let outcome = crate::tend::check(dir, &Inputs::default()).unwrap();
            let threats = |problems: &[Problem]| -> Vec<String> {
                messages(problems)
                    .into_iter()
                    .filter(|found| found.starts_with("docs/threat-model.md"))
                    .collect()
            };
            (threats(&outcome.problems), threats(&outcome.warnings))
        };
        let (problems, warnings) = found(&audited(&[
            ("docs/requirements/vault.md", AREA),
            ("docs/threat-model.md", model),
        ]));
        assert!(warnings.is_empty(), "{warnings:#?}");
        assert!(!problems.is_empty(), "{problems:#?}");
        assert!(
            problems
                .iter()
                .all(|problem| !problem.contains("warns until")),
            "{problems:#?}"
        );
        let (problems, warnings) = found(&repository(&[
            ("docs/requirements/vault.md", AREA),
            ("docs/threat-model.md", model),
        ]));
        assert!(problems.is_empty(), "{problems:#?}");
        assert!(!warnings.is_empty(), "{warnings:#?}");
        assert!(
            warnings
                .iter()
                .all(|warning| warning.ends_with("This warns until v0.6.0, then fails.")),
            "{warnings:#?}"
        );
    }

    #[test]
    fn placeholders_fail_in_every_drafted_document() {
        let text = "---\nreviewed: (to be written: a date)\n---\n\n# Inventory\n\nKept (to be written: where) and (to be written: how).\n\nIn code `(to be written` is quoted.\n\n```text\n(to be written: an example)\n```\n\n    (to be written: indented)\n";
        assert_eq!(placeholder_lines(text), [2, 7]);
        let drafted = "# Draft\n\n(to be written: all of it)\n";
        let dir = repository(&[
            (
                "docs/requirements/vault.md",
                &AREA.replace("The vault keeps secrets.", "(to be written: its purpose)"),
            ),
            ("docs/requirements/README.md", drafted),
            ("docs/requirements/_template.md", drafted),
            ("docs/threat-model.md", drafted),
            ("docs/data-inventory.md", drafted),
            ("AI-DECLARATION.md", drafted),
            ("docs/design.md", drafted),
        ]);
        let outcome = crate::tend::check(&dir, &Inputs::default()).unwrap();
        let placeholders: Vec<String> = messages(&outcome.problems)
            .into_iter()
            .filter(|warning| warning.contains("left for a person to write"))
            .map(|warning| warning.split(": ").next().unwrap().to_string())
            .collect();
        assert_eq!(
            placeholders,
            [
                "AI-DECLARATION.md:3",
                "docs/data-inventory.md:3",
                "docs/requirements/vault.md:13",
                "docs/threat-model.md:3",
            ]
        );
    }
    #[test]
    fn an_audited_record_names_the_day_it_was_adopted() {
        let adopted = |line: Option<&str>| {
            let record = match line {
                Some(line) => RECORD.replace("adopted: 2026-12-21", line),
                None => RECORD.replace("adopted: 2026-12-21\n", ""),
            };
            let dir = repository(&[(AUDITED, &record)]);
            messages(
                &crate::tend::check(&dir, &Inputs::default())
                    .unwrap()
                    .problems,
            )
            .into_iter()
            .filter(|problem| problem.contains("adopted"))
            .collect::<Vec<_>>()
        };
        assert_eq!(adopted(Some("adopted: 2026-12-21")), Vec::<String>::new());
        assert_eq!(
            adopted(None),
            [
                "docs/decisions/audited.md:1: the repository is audited, but audited.md has no \
              `adopted`; add `adopted: YYYY-MM-DD`, the first day releases owe evidence."
            ]
        );
        assert_eq!(
            adopted(Some("adopted: 2026-02-30")),
            [
                "docs/decisions/audited.md:6: adopted is \"2026-02-30\"; it is a real date, written \
              YYYY-MM-DD, the first day releases owe evidence."
            ]
        );
        // Outside the profile, `adopted` is neither read nor reported.
        let dir = repository(&[(
            AUDITED,
            &RECORD
                .replace("accepted", "proposed")
                .replace("adopted: 2026-12-21\n", ""),
        )]);
        assert!(
            !messages(
                &crate::tend::check(&dir, &Inputs::default())
                    .unwrap()
                    .problems
            )
            .iter()
            .any(|problem| problem.contains("adopted")),
        );
    }
}
