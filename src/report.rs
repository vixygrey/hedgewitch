//! The walk report: what Hedgewitch found in each repository, for people and for
//! `--json` (decisions/walk-report.md).
//!
//! The JSON form is described by `schema/walk-report-v1.json`. Adding a field updates that
//! file in the same change; removing, renaming, or changing what a field means increments
//! [`SCHEMA_VERSION`] and adds a new schema file.

use serde::Serialize;

use crate::grounds::{Overgrowth, SlowRoots};

/// The version of the JSON report's shape (decisions/walk-report.md).
pub const SCHEMA_VERSION: u32 = 1;

/// Everything one walk found.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub schema_version: u32,
    /// The account or organization that owns the repositories.
    pub owner: String,
    /// The thresholds the walk judged by.
    pub settings: Settings,
    /// One entry per repository in the grounds file, in its order.
    pub repos: Vec<RepoReport>,
}

/// The thresholds a walk judged by, so a reader knows what produced each finding.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Settings {
    pub slow_roots: SlowRoots,
    pub overgrowth: Overgrowth,
}

/// What a walk found in one repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepoReport {
    pub name: String,
    pub findings: Vec<Finding>,
    /// Why parts of this repository couldn't be walked, such as a missing permission.
    pub errors: Vec<String>,
    /// What wasn't judged and why, such as a workflow with too few runs. Notes aren't
    /// errors: they don't change the exit status.
    pub notes: Vec<String>,
    /// What an audited repository's releases lack (decisions/walk-document-reports.md).
    pub release_evidence: Vec<ReleaseEvidence>,
    /// Documents and Accepted threats past their review.
    pub overdue_reviews: Vec<OverdueReview>,
    /// Design markers whose issue no longer tracks the work.
    pub stale_markers: Vec<StaleMarker>,
}

impl RepoReport {
    /// A report for the repository `name` with nothing in it yet.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            findings: Vec::new(),
            errors: Vec::new(),
            notes: Vec::new(),
            release_evidence: Vec::new(),
            overdue_reviews: Vec::new(),
            stale_markers: Vec::new(),
        }
    }

    /// How many findings it holds, the document reports among them.
    pub fn finding_count(&self) -> usize {
        self.findings.len()
            + self.release_evidence.len()
            + self.overdue_reviews.len()
            + self.stale_markers.len()
    }
}

/// One thing a checked release lacks (WALKDOCS-5 to WALKDOCS-8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReleaseEvidence {
    pub tag: String,
    /// The asset's name, the glob no asset matched, or `matrix.md or matrix.csv`.
    pub asset: String,
    pub missing: EvidenceGap,
}

/// What a release's asset lacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceGap {
    /// No asset has the name.
    Asset,
    /// No `https://slsa.dev/provenance/v1` attestation covers the asset's digest.
    Provenance,
    /// No `https://cyclonedx.org/bom` attestation covers the asset's digest.
    Sbom,
}

/// A document or Accepted threat past its review (WALKDOCS-10, WALKDOCS-11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OverdueReview {
    /// The document, from the repository's root.
    pub path: String,
    /// The Accepted threat's ID, or none for the document's `reviewed` date.
    pub threat: Option<String>,
    /// The `reviewed` or review-by date, as `YYYY-MM-DD`.
    pub date: String,
}

/// A design marker whose issue no longer tracks the work (WALKDOCS-12).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StaleMarker {
    /// The design file, from the repository's root.
    pub path: String,
    pub line: usize,
    /// The issue, as `owner/repo#N`.
    pub issue: String,
    pub state: MarkerState,
}

/// Why a marker is stale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkerState {
    Closed,
    PullRequest,
    NotFound,
}

/// One thing that needs tending.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Finding {
    /// Something every repository should have is missing (#23).
    BareSoil {
        missing: Missing,
        /// What to add, in plain words.
        fix: String,
    },
    /// Debris from past work, matched by a leavings pattern (#4).
    Leaving {
        /// The matched file, or the highest matched directory, from the repository's root.
        path: String,
        /// The pattern that matched, as written.
        pattern: String,
        /// How many files the match covers: 1 for a file.
        files: usize,
        /// The last commit on the default branch that touched the path.
        last_commit: Commit,
    },
    /// A branch whose work is already on the default branch (#48,
    /// decisions/merged-branches.md).
    MergedBranch {
        branch: String,
        /// The commit at the branch's tip.
        last_commit: Commit,
    },
    /// Something has wandered from the house style the grounds file sets (#6).
    Drift {
        drift: DriftKind,
        /// What the grounds file asks for: the glyph, or the masthead's path.
        expected: String,
        /// What the repository has instead: its description, or nothing.
        found: Option<String>,
        /// What to change, in plain words.
        fix: String,
    },
    /// A shared file that has wandered from the baseline's copy (#49,
    /// decisions/shared-files.md).
    SharedFile {
        /// The file, from the repository's root.
        path: String,
        /// The baseline's copy, as `owner/repository:path`.
        baseline: String,
        state: SharedState,
        /// The baseline's `##` headings the file lacks, when `state` is
        /// `missing_sections`; empty otherwise.
        sections: Vec<String>,
        /// What to change, in plain words.
        fix: String,
    },
    /// A CI job far slower than the other jobs of its workflow (#22, decisions/slow-roots.md).
    SlowRoot {
        /// The workflow file, such as `.github/workflows/ci.yml`.
        workflow: String,
        /// The job's name, as GitHub shows it.
        job: String,
        /// The job's median duration over `runs` successful runs, in seconds.
        median_seconds: u64,
        /// The median of the workflow's other jobs' medians, in seconds.
        siblings_median_seconds: u64,
        /// How many successful runs the job's median covers.
        runs: usize,
    },
    /// A direct dependency behind its newest release (#5, #35, decisions/cargo-overgrowth.md, decisions/javascript-overgrowth.md).
    Outdated {
        ecosystem: Ecosystem,
        /// The Cargo project's directory, from the repository's root: `.` for the root.
        project: String,
        /// The crate, as Cargo.toml names it.
        dependency: String,
        /// The version in Cargo.lock.
        current: String,
        /// The version `cargo update` would move it to, when it would move.
        update: Option<String>,
        /// The newest release, when `cargo update` can't reach it without a change to
        /// Cargo.toml.
        newest: Option<String>,
    },
    /// A flake input whose locked revision is older than the grounds file allows (#36,
    /// decisions/stale-flake-inputs.md).
    StaleInput {
        /// The flake's directory, from the repository's root: `.` for the root.
        project: String,
        /// The input's name in the flake.
        input: String,
        /// Where it is locked to, such as `github:NixOS/nixpkgs`.
        source: String,
        /// The locked revision, when the source has one.
        revision: Option<String>,
        /// The locked revision's date, as `YYYY-MM-DD`.
        date: String,
        /// How many days before the walk that was.
        age_days: u64,
    },
    /// A direct dependency its package's files don't name (#5, #35, decisions/cargo-overgrowth.md, decisions/javascript-overgrowth.md).
    PossiblyUnused {
        ecosystem: Ecosystem,
        /// The Cargo project's directory, from the repository's root: `.` for the root.
        project: String,
        /// The package that depends on it.
        package: String,
        /// The dependency, as the package's Cargo.toml names it.
        dependency: String,
        dependency_kind: DependencyKind,
        /// How it was found, so false positives can be judged.
        method: UnusedMethod,
    },
}

/// Which package registry a dependency comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ecosystem {
    /// Cargo and crates.io.
    Cargo,
    /// The npm registry, through pnpm or npm.
    Npm,
}

/// Which list of a manifest a dependency is in: Cargo.toml's tables, or package.json's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DependencyKind {
    /// `[dependencies]`.
    Normal,
    /// `[dev-dependencies]`.
    Dev,
    /// `[build-dependencies]`.
    Build,
    /// package.json's `optionalDependencies`.
    Optional,
}

/// How a possibly unused dependency was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UnusedMethod {
    /// Its name, as Rust writes it, appears as a whole word in none of the package's `.rs`
    /// files. A crate used under another library name, or only through a re-export, is
    /// flagged although it is used.
    StaticScan,
    /// Its name appears in none of its JavaScript project's text files or file names,
    /// other than package.json's dependency lists and the lockfiles (decisions/javascript-overgrowth.md).
    NameScan,
    /// No unit of its package that receives it uses it, by rustc's
    /// `unused_crate_dependencies` lint, from `walk --build` (decisions/cargo-overgrowth.md).
    Compiler,
}

/// A commit, as findings cite them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Commit {
    pub sha: String,
    /// The committer date, in ISO 8601.
    pub date: String,
    /// The first line of the message.
    pub subject: String,
}

/// What has drifted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DriftKind {
    /// The description doesn't start with the repository's glyph.
    Glyph,
    /// There's no masthead where the grounds file says mastheads go.
    Masthead,
}

/// How a shared file differs from the baseline's copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SharedState {
    /// The repository has no such file.
    Missing,
    /// A file compared byte for byte isn't the same as the baseline's.
    Differs,
    /// A file compared by sections lacks some of the baseline's `##` headings.
    MissingSections,
}

/// What bare soil lacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Missing {
    Licence,
    Readme,
    SecurityPolicy,
    PrivateVulnerabilityReporting,
}

impl Report {
    /// An empty report for `owner`, judged by `settings`.
    pub fn new(owner: impl Into<String>, settings: Settings) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            owner: owner.into(),
            settings,
            repos: Vec::new(),
        }
    }

    /// The report as JSON, for `--json`.
    pub fn to_json(&self) -> String {
        // Serializing these types can't fail: every field is a string, number, list, or
        // one of them, with no maps keyed by anything else.
        serde_json::to_string_pretty(self).expect("the report always serializes")
    }

    /// The exit status the walk-report decision gives a walk that produced this report: 0 when every
    /// repository was walked, whatever was found, and 1 when any couldn't be.
    pub fn exit_status(&self) -> u8 {
        u8::from(self.repos.iter().any(|repo| !repo.errors.is_empty()))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A report with one of every finding kind and an error, for schema tests.
    pub(crate) fn every_kind() -> Report {
        let mut report = Report::new(
            "vixygrey",
            Settings {
                slow_roots: SlowRoots::default(),
                overgrowth: Overgrowth::default(),
            },
        );
        report.repos.push(RepoReport {
            name: "hedgewitch".into(),
            findings: [
                Missing::Licence,
                Missing::Readme,
                Missing::SecurityPolicy,
                Missing::PrivateVulnerabilityReporting,
            ]
            .into_iter()
            .map(|missing| Finding::BareSoil {
                missing,
                fix: "add it".into(),
            })
            .chain([Finding::Leaving {
                path: ".agent".into(),
                pattern: ".agent/".into(),
                files: 3,
                last_commit: Commit {
                    sha: "0123456789abcdef0123456789abcdef01234567".into(),
                    date: "2026-12-13T18:00:00-06:00".into(),
                    subject: "chore: scaffold".into(),
                },
            }])
            .chain([
                Finding::MergedBranch {
                    branch: "chore/12-prune-leavings".into(),
                    last_commit: Commit {
                        sha: "89abcdef0123456789abcdef0123456789abcdef".into(),
                        date: "2026-12-14T09:30:00-06:00".into(),
                        subject: "chore: remove leftover files".into(),
                    },
                },
                Finding::Drift {
                    drift: DriftKind::Glyph,
                    expected: "🌿".into(),
                    found: Some("A walker of grounds".into()),
                    fix: "start the description with it".into(),
                },
                Finding::Drift {
                    drift: DriftKind::Masthead,
                    expected: ".assets/hedgewitch-masthead.png".into(),
                    found: None,
                    fix: "add it".into(),
                },
                Finding::SharedFile {
                    path: ".editorconfig".into(),
                    baseline: "vixygrey/quickening:templates/base/dot-editorconfig".into(),
                    state: SharedState::Differs,
                    sections: vec![],
                    fix: "make it match".into(),
                },
                Finding::SharedFile {
                    path: "AGENTS.md".into(),
                    baseline: "vixygrey/quickening:templates/base/AGENTS.md".into(),
                    state: SharedState::MissingSections,
                    sections: vec!["Version control".into(), "Theme rules".into()],
                    fix: "add them".into(),
                },
                Finding::SharedFile {
                    path: ".gitattributes".into(),
                    baseline: "vixygrey/quickening:templates/base/dot-gitattributes".into(),
                    state: SharedState::Missing,
                    sections: vec![],
                    fix: "add it".into(),
                },
                Finding::SlowRoot {
                    workflow: ".github/workflows/ci.yml".into(),
                    job: "test (ubuntu-latest)".into(),
                    median_seconds: 750,
                    siblings_median_seconds: 180,
                    runs: 10,
                },
                Finding::Outdated {
                    ecosystem: Ecosystem::Cargo,
                    project: ".".into(),
                    dependency: "clap".into(),
                    current: "4.5.0".into(),
                    update: Some("4.5.20".into()),
                    newest: None,
                },
                Finding::Outdated {
                    ecosystem: Ecosystem::Cargo,
                    project: "runtime".into(),
                    dependency: "sha2".into(),
                    current: "0.10.9".into(),
                    update: None,
                    newest: Some("0.11.3".into()),
                },
                Finding::StaleInput {
                    project: ".".into(),
                    input: "nixpkgs".into(),
                    source: "github:NixOS/nixpkgs".into(),
                    revision: Some("ff8c1669a92f".into()),
                    date: "2026-08-01".into(),
                    age_days: 136,
                },
                Finding::PossiblyUnused {
                    ecosystem: Ecosystem::Cargo,
                    project: ".".into(),
                    package: "hedgewitch".into(),
                    dependency: "tempfile".into(),
                    dependency_kind: DependencyKind::Dev,
                    method: UnusedMethod::StaticScan,
                },
                Finding::Outdated {
                    ecosystem: Ecosystem::Npm,
                    project: "site".into(),
                    dependency: "astro".into(),
                    current: "5.1.0".into(),
                    update: None,
                    newest: Some("5.2.0".into()),
                },
                Finding::PossiblyUnused {
                    ecosystem: Ecosystem::Npm,
                    project: "site".into(),
                    package: "site".into(),
                    dependency: "left-pad".into(),
                    dependency_kind: DependencyKind::Optional,
                    method: UnusedMethod::NameScan,
                },
            ])
            .collect(),
            errors: vec![],
            notes: vec!["a workflow had too few runs".into()],
            release_evidence: [
                ("SHA256SUMS", EvidenceGap::Asset),
                (
                    "hedgewitch-x86_64-unknown-linux-musl",
                    EvidenceGap::Provenance,
                ),
                ("hedgewitch-x86_64-unknown-linux-musl", EvidenceGap::Sbom),
            ]
            .into_iter()
            .map(|(asset, missing)| ReleaseEvidence {
                tag: "v0.4.0".into(),
                asset: asset.into(),
                missing,
            })
            .collect(),
            overdue_reviews: vec![
                OverdueReview {
                    path: "docs/threat-model.md".into(),
                    threat: None,
                    date: "2025-11-30".into(),
                },
                OverdueReview {
                    path: "docs/threat-model.md".into(),
                    threat: Some("THREAT-3".into()),
                    date: "2026-12-01".into(),
                },
            ],
            stale_markers: [
                MarkerState::Closed,
                MarkerState::PullRequest,
                MarkerState::NotFound,
            ]
            .into_iter()
            .enumerate()
            .map(|(at, state)| StaleMarker {
                path: "docs/design.md".into(),
                line: 9 + at,
                issue: format!("vixygrey/hedgewitch#{}", 40 + at),
                state,
            })
            .collect(),
        });
        let mut gone = RepoReport::new("gone");
        gone.errors.push("could not read it".into());
        report.repos.push(gone);
        report
    }

    fn schema() -> jsonschema::Validator {
        let schema: serde_json::Value =
            serde_json::from_str(include_str!("../schema/walk-report-v1.json"))
                .expect("the schema is JSON");
        jsonschema::validator_for(&schema).expect("the schema is a valid JSON Schema")
    }

    #[test]
    fn the_report_matches_its_schema() {
        let report: serde_json::Value = serde_json::from_str(&every_kind().to_json()).unwrap();
        let validator = schema();
        let errors: Vec<String> = validator
            .iter_errors(&report)
            .map(|e| e.to_string())
            .collect();
        assert!(errors.is_empty(), "{errors:#?}");
        assert_eq!(report["schema_version"], SCHEMA_VERSION);
    }

    #[test]
    fn the_schema_rejects_fields_it_doesnt_name() {
        let mut report: serde_json::Value = serde_json::from_str(&every_kind().to_json()).unwrap();
        report["repos"][0]["findings"][0]["surprise"] = serde_json::json!(true);
        assert!(!schema().is_valid(&report));
        let mut report: serde_json::Value = serde_json::from_str(&every_kind().to_json()).unwrap();
        report["extra"] = serde_json::json!(1);
        assert!(!schema().is_valid(&report));
    }

    #[test]
    fn the_exit_status_is_nonzero_only_when_a_repository_couldnt_be_walked() {
        let mut report = every_kind();
        assert_eq!(report.exit_status(), 1);
        report.repos.pop();
        assert_eq!(report.exit_status(), 0, "findings alone don't fail a walk");
    }
}
