//! The walk report as people read it in a terminal (#7).
//!
//! It follows the estate's Theme rules: every finding is a plain sentence saying what is
//! wrong and what to do, each themed label is explained above the findings, and colour is
//! decoration only. The one colour is the estate palette's Crimson accent, on the labels,
//! because the palette's pale tones can't be read on a light terminal; repository names
//! are bold. Colour is used only when [`use_colour`] says so.

use std::fmt;

use crate::report::{Commit, DriftKind, Finding, Missing, Report};

/// The estate palette's Crimson, `#C2185B`.
const CRIMSON_RGB: (u8, u8, u8) = (0xC2, 0x18, 0x5B);
/// The nearest of the 256 xterm colours to Crimson, `#D7005F`, for terminals without
/// 24-bit colour.
const CRIMSON_256: u8 = 161;

/// How the report may use colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Colour {
    /// No escape codes at all.
    None,
    /// The 256-colour palette.
    Ansi256,
    /// 24-bit colour.
    TrueColour,
}

/// Whether to colour the report: never when `NO_COLOR` is set to anything but the empty
/// string (<https://no-color.org>) or when the output isn't a terminal, and in 24-bit
/// colour only when `COLORTERM` says the terminal has it. `env` reads the environment, so
/// tests can supply their own.
pub fn use_colour(is_terminal: bool, env: impl Fn(&str) -> Option<String>) -> Colour {
    if !is_terminal || env("NO_COLOR").is_some_and(|value| !value.is_empty()) {
        return Colour::None;
    }
    match env("COLORTERM").as_deref() {
        Some("truecolor" | "24bit") => Colour::TrueColour,
        _ => Colour::Ansi256,
    }
}

/// The report as text for a terminal.
pub fn render(report: &Report, colour: Colour) -> String {
    Rendered {
        report,
        style: Style(colour),
    }
    .to_string()
}

struct Rendered<'a> {
    report: &'a Report,
    style: Style,
}

impl fmt::Display for Rendered<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let report = self.report;
        let findings: usize = report.repos.iter().map(|r| r.findings.len()).sum();
        let errors: usize = report.repos.iter().map(|r| r.errors.len()).sum();
        writeln!(
            f,
            "Walked {} owned by {}: {}, {}.",
            count(report.repos.len(), "repository", "repositories"),
            report.owner,
            count(findings, "finding", "findings"),
            count(errors, "error", "errors"),
        )?;
        if findings > 0 {
            writeln!(
                f,
                "Leavings are files left over from past work, drift is a departure from the \
                 house style, and bare soil is something every repository should have that's \
                 missing."
            )?;
        }
        for repo in &report.repos {
            writeln!(f, "\n{}", self.style.bold(&repo.name))?;
            if repo.findings.is_empty() && repo.errors.is_empty() {
                writeln!(f, "  Nothing to tend.")?;
            }
            for finding in &repo.findings {
                let (label, lines) = describe(finding);
                self.entry(f, label, &lines)?;
            }
            for error in &repo.errors {
                self.entry(f, "error", std::slice::from_ref(error))?;
            }
        }
        Ok(())
    }
}

/// The width labels are padded to, so findings line up.
const LABEL_WIDTH: usize = "bare soil".len();

impl Rendered<'_> {
    fn entry(&self, f: &mut fmt::Formatter<'_>, label: &str, lines: &[String]) -> fmt::Result {
        let padding = " ".repeat(LABEL_WIDTH - label.len());
        let indent = " ".repeat(LABEL_WIDTH + 2);
        for (i, line) in lines.iter().enumerate() {
            if i == 0 {
                writeln!(f, "  {}{padding}  {line}", self.style.accent(label))?;
            } else {
                writeln!(f, "  {indent}{line}")?;
            }
        }
        Ok(())
    }
}

/// A finding's label and its lines: what is wrong, then what to do.
fn describe(finding: &Finding) -> (&'static str, Vec<String>) {
    match finding {
        Finding::Leaving {
            path,
            pattern,
            files,
            last_commit,
        } => (
            "leavings",
            vec![format!(
                "{path}: {} matching `{pattern}`, last changed {}.",
                count(*files, "file", "files"),
                cited(last_commit),
            )],
        ),
        Finding::Drift {
            drift,
            expected,
            found,
            fix,
        } => {
            let problem = match (drift, found) {
                (DriftKind::Glyph, Some(description)) => {
                    format!("The description doesn't start with {expected}: \"{description}\".")
                }
                (DriftKind::Glyph, None) => {
                    format!("The repository has no description to start with {expected}.")
                }
                (DriftKind::Masthead, _) => "No masthead.".to_string(),
            };
            ("drift", vec![problem, fix.clone()])
        }
        Finding::BareSoil { missing, fix } => {
            let problem = match missing {
                Missing::Licence => "No licence.",
                Missing::Readme => "No README.",
                Missing::SecurityPolicy => "No security policy.",
                Missing::PrivateVulnerabilityReporting => "Private vulnerability reporting is off.",
            };
            ("bare soil", vec![problem.to_string(), fix.clone()])
        }
    }
}

/// A commit as a finding cites it: its date, short hash, and subject.
fn cited(commit: &Commit) -> String {
    let date = commit.date.get(..10).unwrap_or(&commit.date);
    let sha = commit.sha.get(..7).unwrap_or(&commit.sha);
    format!("{date} in {sha} ({})", commit.subject)
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

struct Style(Colour);

impl Style {
    fn bold(&self, text: &str) -> String {
        match self.0 {
            Colour::None => text.to_string(),
            _ => format!("\x1b[1m{text}\x1b[0m"),
        }
    }

    fn accent(&self, text: &str) -> String {
        let (r, g, b) = CRIMSON_RGB;
        match self.0 {
            Colour::None => text.to_string(),
            Colour::Ansi256 => format!("\x1b[38;5;{CRIMSON_256}m{text}\x1b[0m"),
            Colour::TrueColour => format!("\x1b[38;2;{r};{g};{b}m{text}\x1b[0m"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::RepoReport;
    use crate::report::tests::every_kind;

    fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_string())
        }
    }

    #[test]
    fn colour_follows_the_terminal_and_no_color() {
        assert_eq!(use_colour(false, env(&[])), Colour::None);
        assert_eq!(
            use_colour(false, env(&[("COLORTERM", "truecolor")])),
            Colour::None
        );
        assert_eq!(use_colour(true, env(&[("NO_COLOR", "1")])), Colour::None);
        assert_eq!(
            use_colour(true, env(&[("NO_COLOR", "")])),
            Colour::Ansi256,
            "an empty NO_COLOR doesn't count, as no-color.org says"
        );
        assert_eq!(use_colour(true, env(&[])), Colour::Ansi256);
        assert_eq!(
            use_colour(true, env(&[("COLORTERM", "24bit")])),
            Colour::TrueColour
        );
    }

    #[test]
    fn every_finding_is_a_plain_sentence_with_what_to_do() {
        let text = render(&every_kind(), Colour::None);
        assert_eq!(
            text,
            "\
Walked 2 repositories owned by vixygrey: 7 findings, 1 error.
Leavings are files left over from past work, drift is a departure from the house style, and bare soil is something every repository should have that's missing.

hedgewitch
  bare soil  No licence.
             add it
  bare soil  No README.
             add it
  bare soil  No security policy.
             add it
  bare soil  Private vulnerability reporting is off.
             add it
  leavings   .agent: 3 files matching `.agent/`, last changed 2026-12-13 in 0123456 (chore: scaffold).
  drift      The description doesn't start with 🌿: \"A walker of grounds\".
             start the description with it
  drift      No masthead.
             add it

gone
  error      could not read it
"
        );
    }

    #[test]
    fn a_tended_repository_says_so_and_the_legend_appears_only_with_findings() {
        let mut report = Report::new("o");
        report.repos.push(RepoReport {
            name: "tidy".into(),
            findings: vec![],
            errors: vec![],
        });
        assert_eq!(
            render(&report, Colour::None),
            "Walked 1 repository owned by o: 0 findings, 0 errors.\n\ntidy\n  Nothing to tend.\n"
        );
    }

    #[test]
    fn colour_decorates_without_replacing_words() {
        let plain = render(&every_kind(), Colour::None);
        for colour in [Colour::Ansi256, Colour::TrueColour] {
            let coloured = render(&every_kind(), colour);
            assert!(coloured.contains('\x1b'));
            let stripped = strip_escapes(&coloured);
            assert_eq!(stripped, plain, "colour changed the words");
        }
        assert!(render(&every_kind(), Colour::TrueColour).contains("\x1b[38;2;194;24;91m"));
        assert!(render(&every_kind(), Colour::Ansi256).contains("\x1b[38;5;161m"));
    }

    fn strip_escapes(text: &str) -> String {
        let mut out = String::new();
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            if c == '\x1b' {
                for c in chars.by_ref() {
                    if c == 'm' {
                        break;
                    }
                }
            } else {
                out.push(c);
            }
        }
        out
    }
}
