//! Drift (#6): a repository whose GitHub description doesn't start with the glyph the
//! grounds file gives it, or that has no masthead where the grounds file says mastheads
//! go (ADR-0009).
//!
//! Reading `BRAND.md` and Gildframe's palette to judge the art itself comes later.

use crate::gh::{self, Gh};
use crate::grounds::{Drift, Repo};
use crate::report::{DriftKind, Finding};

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

/// The GitHub description of `owner/repo`, read through `gh`, or `None` when it has none.
pub fn description(gh: &Gh, owner: &str, repo: &str) -> Result<Option<String>, gh::Error> {
    let endpoint = format!("repos/{owner}/{repo}");
    let text = gh.api(&[&endpoint])?;
    #[derive(serde::Deserialize)]
    struct Repository {
        description: Option<String>,
    }
    serde_json::from_str::<Repository>(&text)
        .map(|r| r.description.filter(|d| !d.trim().is_empty()))
        .map_err(|error| gh::Error::Failed {
            request: format!("gh api {endpoint}"),
            detail: format!("GitHub's answer wasn't the expected shape: {error}"),
        })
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
            brand: None,
            masthead: Some("art/{repo}.svg".into()),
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

    #[test]
    fn descriptions_are_read_through_gh() {
        use crate::gh::tests::{fake_gh, temp_dir};
        let dir = temp_dir("drift-description");
        let gh = |stdout: &str, stderr: &str, status: i32| {
            Gh::new(fake_gh(&dir, stdout, stderr, status).to_string_lossy())
        };
        assert_eq!(
            description(&gh(r#"{"description":"🔮 Wards"}"#, "", 0), "o", "r").unwrap(),
            Some("🔮 Wards".into())
        );
        assert_eq!(
            description(&gh(r#"{"description":null}"#, "", 0), "o", "r").unwrap(),
            None
        );
        assert_eq!(
            description(&gh(r#"{"description":"  "}"#, "", 0), "o", "r").unwrap(),
            None
        );
        assert!(matches!(
            description(&gh("", "gh: Not Found (HTTP 404)", 1), "o", "r"),
            Err(gh::Error::NotFound { .. })
        ));
        assert!(matches!(
            description(&gh("[]", "", 0), "o", "r"),
            Err(gh::Error::Failed { .. })
        ));
    }
}
