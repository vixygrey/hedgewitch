//! Drift (#6, #49): a repository whose GitHub description doesn't start with the glyph the
//! grounds file gives it, that has no masthead where the grounds file says mastheads go, or
//! whose shared files have wandered from the baseline's copies (decisions/walk-report.md,
//! decisions/shared-files.md).

use crate::grounds::{Baseline, Compare, Drift, Repo, Shared};
use crate::report::{DriftKind, Finding, SharedState};

/// Where a masthead is when the grounds file doesn't say: the estate's convention, a PNG
/// rendered from `<repo>-masthead.svg`.
pub const DEFAULT_MASTHEAD: &str = ".assets/{repo}-masthead.png";

/// Where `repo`'s masthead should be: the grounds file's template, or the default, with
/// `{repo}` replaced by the repository's name.
pub fn masthead_path(drift: &Drift, repo: &str) -> String {
    drift
        .masthead
        .as_deref()
        .unwrap_or(DEFAULT_MASTHEAD)
        .replace("{repo}", repo)
}

/// The drift findings for `repo`, whose default branch has `files` and whose GitHub
/// description is `description` (`None` when it has none). The glyph is checked only where
/// the grounds file gives one; the masthead, always.
pub fn check(
    repo: &Repo,
    drift: &Drift,
    description: Option<&str>,
    files: &[String],
) -> Vec<Finding> {
    let mut findings = Vec::new();
    if let Some(glyph) = &repo.glyph
        && !description.is_some_and(|d| starts_with_glyph(d, glyph))
    {
        findings.push(Finding::Drift {
            drift: DriftKind::Glyph,
            expected: glyph.clone(),
            found: description.map(str::to_string),
            fix: format!(
                "Start the repository's description with {glyph}, in its About settings on \
                 GitHub."
            ),
        });
    }
    let masthead = masthead_path(drift, &repo.name);
    if !files.contains(&masthead) {
        findings.push(Finding::Drift {
            drift: DriftKind::Masthead,
            fix: format!("Add the repository's masthead at {masthead}."),
            expected: masthead,
            found: None,
        });
    }
    findings
}

/// Where the baseline keeps its copy of the shared file at `path`: in the baseline's
/// directory, with `dot-` in place of the `.` that starts any part of the path, as
/// Quickening names its templates, so `.github/dependabot.yml` is
/// `dot-github/dependabot.yml`.
pub fn baseline_path(baseline: &Baseline, path: &str) -> String {
    let named: Vec<String> = path
        .split('/')
        .map(|part| match part.strip_prefix('.') {
            Some(rest) => format!("dot-{rest}"),
            None => part.to_string(),
        })
        .collect();
    let named = named.join("/");
    if baseline.path.is_empty() {
        named
    } else {
        format!("{}/{named}", baseline.path)
    }
}

/// The baseline's copy of one shared file, read once for every repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaselineCopy {
    pub shared: Shared,
    /// Where the copy is, as `owner/repository:path`.
    pub source: String,
    pub bytes: Vec<u8>,
}

/// The drift finding for a repository's copy of a shared file, `room` (`None` when the
/// repository has no such file), compared with the baseline's, or `None` when it matches.
pub fn compare(copy: &BaselineCopy, room: Option<&[u8]>) -> Option<Finding> {
    let path = &copy.shared.path;
    let source = &copy.source;
    let finding = |state, sections, fix| Finding::SharedFile {
        path: path.clone(),
        baseline: source.clone(),
        state,
        sections,
        fix,
    };
    let Some(room) = room else {
        return Some(finding(
            SharedState::Missing,
            Vec::new(),
            format!("Add {path}, starting from {source}."),
        ));
    };
    match copy.shared.compare {
        Compare::Bytes => (room != copy.bytes.as_slice()).then(|| {
            finding(
                SharedState::Differs,
                Vec::new(),
                format!("Make {path} match {source}, or change the baseline first if it's wrong."),
            )
        }),
        Compare::Sections => {
            let present = headings(room);
            let mut missing: Vec<String> = Vec::new();
            for heading in headings(&copy.bytes) {
                if !present.contains(&heading) && !missing.contains(&heading) {
                    missing.push(heading);
                }
            }
            (!missing.is_empty()).then(|| {
                finding(
                    SharedState::MissingSections,
                    missing,
                    format!("Add the missing sections to {path}, from {source}."),
                )
            })
        }
    }
}

/// The text of every `##` heading in the Markdown `text`, in order, outside fenced code
/// blocks, without its closing `#`s.
fn headings(text: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(text);
    let mut found = Vec::new();
    // The fence that opened the code block we're in: its character and length.
    let mut fence: Option<(char, usize)> = None;
    for line in text.lines() {
        let indent = line.len() - line.trim_start_matches(' ').len();
        if indent > 3 {
            continue;
        }
        let line = line.trim();
        let run = |c: char| line.chars().take_while(|&x| x == c).count();
        if let Some((c, length)) = fence {
            if run(c) >= length && line.trim_start_matches(c).trim().is_empty() {
                fence = None;
            }
            continue;
        }
        if let Some(c) = ['`', '~'].into_iter().find(|&c| run(c) >= 3) {
            fence = Some((c, run(c)));
            continue;
        }
        let Some(rest) = line.strip_prefix("##") else {
            continue;
        };
        if !(rest.is_empty() || rest.starts_with(' ')) {
            continue;
        }
        let rest = rest.trim();
        let closed = rest.trim_end_matches('#');
        let heading = if closed.is_empty() || closed.ends_with(' ') {
            closed.trim()
        } else {
            rest
        };
        if !heading.is_empty() {
            found.push(heading.to_string());
        }
    }
    found
}

/// Whether `description`, after any leading spaces, starts with `glyph`. Emoji variation
/// selectors (U+FE0E text, U+FE0F emoji) are ignored on both sides: they choose how one
/// glyph is drawn, and descriptions typed on different keyboards differ in them.
fn starts_with_glyph(description: &str, glyph: &str) -> bool {
    let plain = |text: &str| -> String {
        text.chars()
            .filter(|c| !matches!(c, '\u{FE0E}' | '\u{FE0F}'))
            .collect()
    };
    let glyph = plain(glyph);
    !glyph.is_empty() && plain(description.trim_start()).starts_with(&glyph)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(name: &str, glyph: Option<&str>) -> Repo {
        Repo {
            name: name.into(),
            glyph: glyph.map(str::to_string),
        }
    }

    fn with_masthead(repo: &str) -> Vec<String> {
        vec![format!(".assets/{repo}-masthead.png"), "README.md".into()]
    }

    fn kinds(findings: &[Finding]) -> Vec<DriftKind> {
        findings
            .iter()
            .filter_map(|finding| match finding {
                Finding::Drift { drift, .. } => Some(*drift),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_tended_repository_has_no_drift() {
        let findings = check(
            &repo("briarcrypt", Some("🗝️")),
            &Drift::default(),
            Some("🗝️ A local-first password manager"),
            &with_masthead("briarcrypt"),
        );
        assert_eq!(findings, []);
    }

    #[test]
    fn a_wrong_or_missing_glyph_is_drift() {
        let drift = Drift::default();
        let files = with_masthead("hexward-mcp");
        let wrong = check(
            &repo("hexward-mcp", Some("🔮")),
            &drift,
            Some("🍄 Wards"),
            &files,
        );
        assert_eq!(
            wrong,
            [Finding::Drift {
                drift: DriftKind::Glyph,
                expected: "🔮".into(),
                found: Some("🍄 Wards".into()),
                fix: "Start the repository's description with 🔮, in its About settings on \
                      GitHub."
                    .into(),
            }]
        );
        let glyph_later = check(
            &repo("hexward-mcp", Some("🔮")),
            &drift,
            Some("Wards 🔮"),
            &files,
        );
        assert_eq!(kinds(&glyph_later), [DriftKind::Glyph]);
        let none = check(&repo("hexward-mcp", Some("🔮")), &drift, None, &files);
        let [Finding::Drift { found, .. }] = none.as_slice() else {
            panic!("one glyph finding: {none:?}");
        };
        assert_eq!(found, &None);
    }

    #[test]
    fn repositories_with_no_glyph_configured_are_not_judged_on_one() {
        let findings = check(
            &repo("wyrdleaf", None),
            &Drift::default(),
            Some("Anything at all"),
            &with_masthead("wyrdleaf"),
        );
        assert_eq!(findings, []);
    }

    #[test]
    fn variation_selectors_and_leading_spaces_dont_count_as_drift() {
        assert!(starts_with_glyph("⚖ Malefica", "⚖️"));
        assert!(starts_with_glyph("⚖️ Malefica", "⚖"));
        assert!(starts_with_glyph("  🕯️ Hallow", "🕯️"));
        assert!(!starts_with_glyph("Hallow", "🕯️"));
        assert!(
            !starts_with_glyph("Hallow", "\u{FE0F}"),
            "an empty glyph never matches"
        );
    }

    #[test]
    fn every_repository_is_checked_for_a_masthead() {
        let findings = check(
            &repo("gildframe", None),
            &Drift::default(),
            None,
            &["README.md".into(), ".assets/masthead.svg".into()],
        );
        assert_eq!(
            findings,
            [Finding::Drift {
                drift: DriftKind::Masthead,
                expected: ".assets/gildframe-masthead.png".into(),
                found: None,
                fix: "Add the repository's masthead at .assets/gildframe-masthead.png.".into(),
            }]
        );
    }

    #[test]
    fn the_grounds_file_can_move_mastheads() {
        let drift = Drift {
            masthead: Some("art/{repo}.svg".into()),
            ..Drift::default()
        };
        assert_eq!(masthead_path(&drift, "wychhollow"), "art/wychhollow.svg");
        let findings = check(
            &repo("wychhollow", None),
            &drift,
            None,
            &["art/wychhollow.svg".into()],
        );
        assert_eq!(findings, []);
        assert_eq!(
            masthead_path(&Drift::default(), "wychhollow"),
            ".assets/wychhollow-masthead.png"
        );
    }

    fn quickening(path: &str) -> Baseline {
        Baseline {
            owner: "vixygrey".into(),
            repo: "quickening".into(),
            path: path.into(),
        }
    }

    fn copy(path: &str, compare: Compare, bytes: &str) -> BaselineCopy {
        BaselineCopy {
            shared: Shared {
                path: path.into(),
                compare,
            },
            source: format!("vixygrey/quickening:{path}"),
            bytes: bytes.as_bytes().to_vec(),
        }
    }

    #[test]
    fn baseline_copies_are_named_as_quickening_names_its_templates() {
        let base = quickening("templates/base");
        assert_eq!(
            baseline_path(&base, ".editorconfig"),
            "templates/base/dot-editorconfig"
        );
        assert_eq!(
            baseline_path(&base, ".github/ISSUE_TEMPLATE/writ.yml"),
            "templates/base/dot-github/ISSUE_TEMPLATE/writ.yml"
        );
        assert_eq!(
            baseline_path(&base, "AGENTS.md"),
            "templates/base/AGENTS.md"
        );
        assert_eq!(
            baseline_path(&quickening(""), ".gitignore"),
            "dot-gitignore"
        );
    }

    #[test]
    fn a_file_compared_byte_for_byte_must_match_exactly() {
        let editorconfig = copy(".editorconfig", Compare::Bytes, "root = true\n");
        assert_eq!(compare(&editorconfig, Some(b"root = true\n")), None);
        let Some(Finding::SharedFile {
            path,
            baseline,
            state,
            sections,
            fix,
        }) = compare(&editorconfig, Some(b"root = true\r\n"))
        else {
            panic!("a changed line ending is drift");
        };
        assert_eq!(path, ".editorconfig");
        assert_eq!(baseline, "vixygrey/quickening:.editorconfig");
        assert_eq!(state, SharedState::Differs);
        assert_eq!(sections, Vec::<String>::new());
        assert_eq!(
            fix,
            "Make .editorconfig match vixygrey/quickening:.editorconfig, or change the baseline \
             first if it's wrong."
        );
    }

    #[test]
    fn a_missing_shared_file_is_drift_however_it_is_compared() {
        for compare_by in [Compare::Bytes, Compare::Sections] {
            let found = compare(&copy("AGENTS.md", compare_by, "## One\n"), None);
            assert!(
                matches!(
                    found,
                    Some(Finding::SharedFile {
                        state: SharedState::Missing,
                        ..
                    })
                ),
                "{found:?}"
            );
        }
    }

    #[test]
    fn a_file_compared_by_sections_needs_every_baseline_heading_and_may_add_its_own() {
        let agents = copy(
            "AGENTS.md",
            Compare::Sections,
            "# AGENTS.md\n\n## What this project is\n\n## Version control\n\n### Commands\n\n## Theme rules ##\n",
        );
        let room =
            "# AGENTS.md\n\n## What this project is\n\nOurs.\n\n## Rust checks\n\n## Theme rules\n";
        let Some(Finding::SharedFile {
            state, sections, ..
        }) = compare(&agents, Some(room.as_bytes()))
        else {
            panic!("a missing section is drift");
        };
        assert_eq!(state, SharedState::MissingSections);
        assert_eq!(sections, ["Version control"]);
        let whole = format!("{room}## Version control\n");
        assert_eq!(compare(&agents, Some(whole.as_bytes())), None);
    }

    #[test]
    fn headings_in_fenced_code_and_deeper_levels_are_not_sections() {
        let text = "## Real\n\n````markdown\n## In a fence\n```\n## Still in it\n````\n\n~~~\n## Tilde fence\n~~~\n\n### Deeper\n##Not a heading\n    ## Indented code\n  ## Indented ##\n## C# ##\n##\n";
        assert_eq!(headings(text.as_bytes()), ["Real", "Indented", "C#"]);
    }
}
