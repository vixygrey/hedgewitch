//! The walk report as people read it in a terminal (#7).
//!
//! It follows the estate's Theme rules: every finding is a plain sentence saying what is
//! wrong and what to do, each themed label is explained above the findings, and colour is
//! decoration only. The labels are the estate palette's Leaf accent: Ink text on a Leaf
//! background, because Leaf is a light colour and Leaf text alone can't be read on a light
//! terminal, while Ink on Leaf carries its own contrast on any background. Repository names
//! are bold. Colour is used only when [`use_colour`] says so.

use std::fmt;

use crate::report::{
    Commit, DependencyKind, DriftKind, Ecosystem, EvidenceGap, Finding, MarkerState, Missing,
    OverdueReview, ReleaseEvidence, RepoReport, Report, SharedState, StaleMarker, UnusedMethod,
};

/// The estate palette's Leaf, `#A8E88F`, its one saturated accent: the labels' background.
const LEAF_RGB: (u8, u8, u8) = (0xA8, 0xE8, 0x8F);
/// The nearest of the 256 xterm colours to Leaf, `#AFD787`, for terminals without 24-bit
/// colour.
const LEAF_256: u8 = 150;
/// The estate palette's Ink, `#161A19`: the labels' text, dark enough to read on Leaf.
const INK_RGB: (u8, u8, u8) = (0x16, 0x1A, 0x19);
/// The nearest of the 256 xterm colours to Ink, `#1C1C1C`.
const INK_256: u8 = 234;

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
        let findings: usize = report.repos.iter().map(RepoReport::finding_count).sum();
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
            let slow = &report.settings.slow_roots;
            writeln!(
                f,
                "Leavings are files left over from past work, merged branches are branches \
                 whose work is already on the default branch, drift is a departure from the \
                 house style, overgrowth is dependencies that are behind or possibly unused, \
                 slow roots are CI jobs whose median time over the last {} \
                 successful runs is at least {} times their workflow's other jobs' and at \
                 least {}, and bare soil is something every repository should have that's \
                 missing.",
                slow.runs,
                slow.ratio,
                duration(slow.floor_seconds),
            )?;
        }
        for repo in &report.repos {
            writeln!(f, "\n{}", self.style.bold(&repo.name))?;
            if repo.finding_count() == 0 && repo.errors.is_empty() {
                writeln!(f, "  Nothing to tend.")?;
            }
            for finding in &repo.findings {
                let (label, lines) = describe(finding);
                self.entry(f, label, &lines)?;
            }
            for gap in &repo.release_evidence {
                self.entry(f, "evidence", &evidence(gap))?;
            }
            for review in &repo.overdue_reviews {
                self.entry(f, "review", &overdue(review))?;
            }
            for marker in &repo.stale_markers {
                self.entry(f, "marker", &stale(marker))?;
            }
            for error in &repo.errors {
                self.entry(f, "error", std::slice::from_ref(error))?;
            }
            for note in &repo.notes {
                self.entry(f, "note", std::slice::from_ref(note))?;
            }
        }
        Ok(())
    }
}

/// The width labels are padded to, so findings line up.
const LABEL_WIDTH: usize = "slow roots".len();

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

/// What a release lacks, then what to do (WALKDOCS-5 to WALKDOCS-8).
fn evidence(gap: &ReleaseEvidence) -> Vec<String> {
    let ReleaseEvidence {
        tag,
        asset,
        missing,
    } = gap;
    match missing {
        EvidenceGap::Asset => vec![
            format!("{tag} has no {asset}."),
            "Attach it in the release workflow, as Muniment's release-evidence sets out.".into(),
        ],
        EvidenceGap::Provenance => vec![
            format!("{tag}'s {asset} has no SLSA provenance attestation."),
            "Attest its build provenance in the release workflow.".into(),
        ],
        EvidenceGap::Sbom => vec![
            format!("{tag}'s {asset} has no CycloneDX SBOM attestation."),
            "Attest its SBOM in the release workflow.".into(),
        ],
    }
}

/// What is past its review, then what to do (WALKDOCS-10, WALKDOCS-11).
fn overdue(review: &OverdueReview) -> Vec<String> {
    match &review.threat {
        None => vec![
            format!(
                "{} was last reviewed {}, more than 12 months ago.",
                review.path, review.date
            ),
            "Review it against the code, then update `reviewed`.".into(),
        ],
        Some(threat) => vec![
            format!(
                "{threat} in {} is accepted until {}, which has passed.",
                review.path, review.date
            ),
            "Review the risk, then counter it or set a new review-by date.".into(),
        ],
    }
}

/// Which marker is stale and why, then what to do (WALKDOCS-12).
fn stale(marker: &StaleMarker) -> Vec<String> {
    let why = match marker.state {
        MarkerState::Closed => "is closed",
        MarkerState::PullRequest => "is a pull request",
        MarkerState::NotFound => "can't be found",
    };
    vec![
        format!(
            "{}:{} marks design not built for {}, which {why}.",
            marker.path, marker.line, marker.issue
        ),
        "Remove the marker if the design is built, or point it at an open issue.".into(),
    ]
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
        Finding::MergedBranch {
            branch,
            last_commit,
        } => (
            "merged",
            vec![format!(
                "{branch}: its work is on the default branch, last changed {}.",
                cited(last_commit)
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
        Finding::SharedFile {
            path,
            state,
            sections,
            fix,
            ..
        } => {
            let problem = match state {
                SharedState::Missing => format!("{path} is missing."),
                SharedState::Differs => format!("{path} differs from the baseline's copy."),
                SharedState::MissingSections => format!(
                    "{path} lacks the baseline's {}: {}.",
                    if sections.len() == 1 {
                        "section"
                    } else {
                        "sections"
                    },
                    sections.join(", ")
                ),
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
        Finding::SlowRoot {
            workflow,
            job,
            median_seconds,
            siblings_median_seconds,
            runs,
        } => {
            let compared = if *siblings_median_seconds == 0 {
                "while its other jobs take 0s".to_string()
            } else {
                format!(
                    "{:.1} times its other jobs' {}",
                    *median_seconds as f64 / *siblings_median_seconds as f64,
                    duration(*siblings_median_seconds)
                )
            };
            (
                "slow roots",
                vec![format!(
                    "{workflow}: `{job}` takes {} (median of {runs} runs), {compared}.",
                    duration(*median_seconds)
                )],
            )
        }
        Finding::Outdated {
            ecosystem: Ecosystem::Npm,
            project,
            dependency,
            current,
            newest,
            ..
        } => {
            let place = in_project(project);
            let line = match newest {
                Some(newest) => format!("{place}{dependency} {current} is behind {newest}."),
                None => format!("{place}{dependency} {current} is behind."),
            };
            ("overgrowth", vec![line])
        }
        Finding::Outdated {
            ecosystem: Ecosystem::Cargo,
            project,
            dependency,
            current,
            update,
            newest,
        } => {
            let place = in_project(project);
            let line = match (update, newest) {
                (Some(update), None) => format!(
                    "{place}{dependency} {current} can be updated to {update} with `cargo update`."
                ),
                (Some(update), Some(newest)) => format!(
                    "{place}{dependency} {current} can be updated to {update} with `cargo \
                     update`; {newest}, the newest, needs a change to Cargo.toml."
                ),
                (None, Some(newest)) => format!(
                    "{place}{dependency} {current} is behind {newest}, which needs a change to \
                     Cargo.toml."
                ),
                (None, None) => format!("{place}{dependency} {current} is behind."),
            };
            ("overgrowth", vec![line])
        }
        Finding::StaleInput {
            project,
            input,
            source,
            revision,
            date,
            age_days,
        } => {
            let at = revision
                .as_deref()
                .map_or_else(String::new, |r| format!(" at {r}"));
            (
                "overgrowth",
                vec![
                    format!(
                        "{}flake input `{input}` is locked to {source}{at} from {date}, \
                         {age_days} days ago.",
                        in_project(project)
                    ),
                    format!("Update it with `nix flake update {input}`."),
                ],
            )
        }
        Finding::PossiblyUnused {
            project,
            package,
            dependency,
            dependency_kind,
            method: UnusedMethod::NameScan,
            ..
        } => {
            let list = match dependency_kind {
                DependencyKind::Dev => "devDependency",
                DependencyKind::Optional => "optionalDependency",
                DependencyKind::Normal | DependencyKind::Build => "dependency",
            };
            (
                "overgrowth",
                vec![format!(
                    "{}{package}'s {list} {dependency} is possibly unused: no file in the project \
                     names it.",
                    in_project(project),
                )],
            )
        }
        Finding::PossiblyUnused {
            project,
            package,
            dependency,
            dependency_kind,
            method: UnusedMethod::Compiler,
            ..
        } => {
            let table = match dependency_kind {
                DependencyKind::Normal | DependencyKind::Optional => "dependency",
                DependencyKind::Dev => "dev-dependency",
                DependencyKind::Build => "build-dependency",
            };
            (
                "overgrowth",
                vec![format!(
                    "{}{package}'s {table} {dependency} is unused: the compiler found no unit \
                     of the package that uses it.",
                    in_project(project),
                )],
            )
        }
        Finding::PossiblyUnused {
            project,
            package,
            dependency,
            dependency_kind,
            method: UnusedMethod::StaticScan,
            ..
        } => {
            let table = match dependency_kind {
                DependencyKind::Normal | DependencyKind::Optional => "dependency",
                DependencyKind::Dev => "dev-dependency",
                DependencyKind::Build => "build-dependency",
            };
            (
                "overgrowth",
                vec![format!(
                    "{}{package}'s {table} {dependency} is possibly unused: no Rust file in the \
                     package names `{}`.",
                    in_project(project),
                    dependency.replace('-', "_"),
                )],
            )
        }
    }
}

/// `In <project>: ` for a project below the repository's root, or nothing for the root.
fn in_project(project: &str) -> String {
    if project == "." {
        String::new()
    } else {
        format!("In {project}: ")
    }
}

/// A duration as hours, minutes, and seconds, such as `1h 2m 5s` or `45s`.
fn duration(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3_600, seconds % 3_600 / 60, seconds % 60);
    match (h, m) {
        (0, 0) => format!("{s}s"),
        (0, _) => format!("{m}m {s}s"),
        _ => format!("{h}h {m}m {s}s"),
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

    /// Ink text on a Leaf background.
    fn accent(&self, text: &str) -> String {
        let (fr, fg, fb) = INK_RGB;
        let (br, bg, bb) = LEAF_RGB;
        match self.0 {
            Colour::None => text.to_string(),
            Colour::Ansi256 => format!("\x1b[38;5;{INK_256};48;5;{LEAF_256}m{text}\x1b[0m"),
            Colour::TrueColour => {
                format!("\x1b[38;2;{fr};{fg};{fb};48;2;{br};{bg};{bb}m{text}\x1b[0m")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grounds::{Overgrowth, SlowRoots};
    use crate::report::tests::every_kind;
    use crate::report::{RepoReport, Settings};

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
Walked 2 repositories owned by vixygrey: 26 findings, 1 error.
Leavings are files left over from past work, merged branches are branches whose work is already on the default branch, drift is a departure from the house style, overgrowth is dependencies that are behind or possibly unused, slow roots are CI jobs whose median time over the last 10 successful runs is at least 3 times their workflow's other jobs' and at least 2m 0s, and bare soil is something every repository should have that's missing.

hedgewitch
  bare soil   No licence.
              add it
  bare soil   No README.
              add it
  bare soil   No security policy.
              add it
  bare soil   Private vulnerability reporting is off.
              add it
  leavings    .agent: 3 files matching `.agent/`, last changed 2026-12-13 in 0123456 (chore: scaffold).
  merged      chore/12-prune-leavings: its work is on the default branch, last changed 2026-12-14 in 89abcde (chore: remove leftover files).
  drift       The description doesn't start with 🌿: \"A walker of grounds\".
              start the description with it
  drift       No masthead.
              add it
  drift       .editorconfig differs from the baseline's copy.
              make it match
  drift       AGENTS.md lacks the baseline's sections: Version control, Theme rules.
              add them
  drift       .gitattributes is missing.
              add it
  slow roots  .github/workflows/ci.yml: `test (ubuntu-latest)` takes 12m 30s (median of 10 runs), 4.2 times its other jobs' 3m 0s.
  overgrowth  clap 4.5.0 can be updated to 4.5.20 with `cargo update`.
  overgrowth  In runtime: sha2 0.10.9 is behind 0.11.3, which needs a change to Cargo.toml.
  overgrowth  flake input `nixpkgs` is locked to github:NixOS/nixpkgs at ff8c1669a92f from 2026-08-01, 136 days ago.
              Update it with `nix flake update nixpkgs`.
  overgrowth  hedgewitch's dev-dependency tempfile is possibly unused: no Rust file in the package names `tempfile`.
  overgrowth  In site: astro 5.1.0 is behind 5.2.0.
  overgrowth  In site: site's optionalDependency left-pad is possibly unused: no file in the project names it.
  evidence    v0.4.0 has no SHA256SUMS.
              Attach it in the release workflow, as Muniment's release-evidence sets out.
  evidence    v0.4.0's hedgewitch-x86_64-unknown-linux-musl has no SLSA provenance attestation.
              Attest its build provenance in the release workflow.
  evidence    v0.4.0's hedgewitch-x86_64-unknown-linux-musl has no CycloneDX SBOM attestation.
              Attest its SBOM in the release workflow.
  review      docs/threat-model.md was last reviewed 2025-11-30, more than 12 months ago.
              Review it against the code, then update `reviewed`.
  review      THREAT-3 in docs/threat-model.md is accepted until 2026-12-01, which has passed.
              Review the risk, then counter it or set a new review-by date.
  marker      docs/design.md:9 marks design not built for vixygrey/hedgewitch#40, which is closed.
              Remove the marker if the design is built, or point it at an open issue.
  marker      docs/design.md:10 marks design not built for vixygrey/hedgewitch#41, which is a pull request.
              Remove the marker if the design is built, or point it at an open issue.
  marker      docs/design.md:11 marks design not built for vixygrey/hedgewitch#42, which can't be found.
              Remove the marker if the design is built, or point it at an open issue.
  note        a workflow had too few runs

gone
  error       could not read it
"
        );
    }

    #[test]
    fn a_tended_repository_says_so_and_the_legend_appears_only_with_findings() {
        let mut report = Report::new(
            "o",
            Settings {
                slow_roots: SlowRoots::default(),
                overgrowth: Overgrowth::default(),
            },
        );
        report.repos.push(RepoReport::new("tidy"));
        assert_eq!(
            render(&report, Colour::None),
            "Walked 1 repository owned by o: 0 findings, 0 errors.\n\ntidy\n  Nothing to tend.\n"
        );
    }

    #[test]
    fn durations_read_as_hours_minutes_and_seconds() {
        assert_eq!(duration(45), "45s");
        assert_eq!(duration(120), "2m 0s");
        assert_eq!(duration(3_725), "1h 2m 5s");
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
        assert!(
            render(&every_kind(), Colour::TrueColour)
                .contains("\x1b[38;2;22;26;25;48;2;168;232;143mleavings\x1b[0m"),
            "labels are Ink on Leaf in 24-bit colour"
        );
        assert!(
            render(&every_kind(), Colour::Ansi256)
                .contains("\x1b[38;5;234;48;5;150mleavings\x1b[0m"),
            "labels are xterm 234 on xterm 150 in 256 colours"
        );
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
