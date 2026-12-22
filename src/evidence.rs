//! Release evidence for audited repositories: the assets each release since the profile was
//! adopted should carry, and the attestations covering the rest (decisions/walk-document-reports.md,
//! WALKDOCS-2 to WALKDOCS-9).

use crate::gh::{self, Gh};
use crate::report::{EvidenceGap, ReleaseEvidence};
use crate::tend::{is_date, split_frontmatter};

/// The predicate type of a build provenance attestation.
pub const PROVENANCE: &str = "https://slsa.dev/provenance/v1";
/// The predicate type of a CycloneDX SBOM attestation.
pub const SBOM: &str = "https://cyclonedx.org/bom";

/// The evidence assets each release carries, as case-sensitive globs, one finding each (WALKDOCS-5).
const ASSETS: [&str; 4] = ["SHA256SUMS", "tend.txt", "junit*.xml", "*.cdx.json"];
/// The traceability matrix, in either form, one finding for both (WALKDOCS-6).
const MATRIX: [&str; 2] = ["matrix.md", "matrix.csv"];

/// A release, as the checks need it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct Release {
    #[serde(rename = "tag_name")]
    pub tag: String,
    #[serde(default)]
    pub draft: bool,
    /// When it was published, in ISO 8601; none for a draft.
    pub published_at: Option<String>,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

/// A release asset.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct Asset {
    pub name: String,
    /// GitHub's digest of it, such as `sha256:…`, when GitHub gives one.
    pub digest: Option<String>,
}

/// Whether `audited.md`'s text makes the repository audited, as AUDITED-1 reads it, and if so
/// its `adopted` when that is a `YYYY-MM-DD` date: `None` when not audited, `Some(None)` when
/// audited with no readable date, so no release is checked (WALKDOCS-2, WALKDOCS-4).
pub fn since(audited: &str) -> Option<Option<String>> {
    let (front, ..) = split_frontmatter(audited)?;
    let value = |key: &str| {
        front.lines().find_map(|line| {
            line.split_once(':')
                .filter(|(found, _)| *found == key)
                .map(|(_, value)| value.trim())
        })
    };
    (value("status") == Some("accepted") && value("scope") == Some("repo")).then(|| {
        value("adopted")
            .filter(|date| is_date(date))
            .map(str::to_string)
    })
}

/// The releases checked against `since`: not drafts, published, prereleases included, on or
/// after that UTC date (WALKDOCS-3).
pub fn checked<'a>(releases: &'a [Release], since: &str) -> Vec<&'a Release> {
    releases
        .iter()
        .filter(|release| !release.draft)
        .filter(|release| {
            release
                .published_at
                .as_deref()
                .and_then(|at| at.get(..10))
                .is_some_and(|date| date >= since)
        })
        .collect()
}

/// What each checked release lacks: the evidence assets, then, for every other asset, the
/// attestations `attested(digest, predicate type)` can't find. A failed lookup stops the check,
/// so the repository is reported as unreadable rather than as lacking evidence (WALKDOCS-9).
pub fn check(
    releases: &[Release],
    since: &str,
    mut attested: impl FnMut(&str, &str) -> Result<bool, gh::Error>,
) -> Result<Vec<ReleaseEvidence>, gh::Error> {
    let mut found = Vec::new();
    for release in checked(releases, since) {
        let gap = |asset: &str, missing| ReleaseEvidence {
            tag: release.tag.clone(),
            asset: asset.to_string(),
            missing,
        };
        let has = |glob: &str| {
            release
                .assets
                .iter()
                .any(|asset| matches(glob, &asset.name))
        };
        for glob in ASSETS {
            if !has(glob) {
                found.push(gap(glob, EvidenceGap::Asset));
            }
        }
        if !MATRIX.iter().any(|name| has(name)) {
            found.push(gap(&MATRIX.join(" or "), EvidenceGap::Asset));
        }
        for asset in &release.assets {
            if ASSETS
                .iter()
                .chain(&MATRIX)
                .any(|glob| matches(glob, &asset.name))
            {
                continue;
            }
            for (predicate, missing) in [
                (PROVENANCE, EvidenceGap::Provenance),
                (SBOM, EvidenceGap::Sbom),
            ] {
                let covered = match &asset.digest {
                    Some(digest) => attested(digest, predicate)?,
                    None => false,
                };
                if !covered {
                    found.push(gap(&asset.name, missing));
                }
            }
        }
    }
    Ok(found)
}

/// Whether `name` matches `glob`, where `*` stands for any run of characters, case-sensitively.
fn matches(glob: &str, name: &str) -> bool {
    match glob.split_once('*') {
        None => glob == name,
        Some((head, tail)) => {
            name.len() >= head.len() + tail.len() && name.starts_with(head) && name.ends_with(tail)
        }
    }
}

/// Every release of `owner/repo`, read through `gh`.
pub fn releases(gh: &Gh, owner: &str, repo: &str) -> Result<Vec<Release>, gh::Error> {
    let endpoint = format!("repos/{owner}/{repo}/releases");
    let text = gh.api(&[&endpoint, "--paginate", "--jq", ".[]"])?;
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            serde_json::from_str(line).map_err(|error| gh::Error::Failed {
                request: format!("gh api {endpoint}"),
                detail: format!("GitHub's answer wasn't the expected shape: {error}"),
            })
        })
        .collect()
}

/// Whether `owner/repo`'s attestation store holds an attestation of `predicate` for `digest`.
/// GitHub answers 404 when it holds none.
pub fn attested(
    gh: &Gh,
    owner: &str,
    repo: &str,
    digest: &str,
    predicate: &str,
) -> Result<bool, gh::Error> {
    let endpoint = format!("repos/{owner}/{repo}/attestations/{digest}");
    let field = format!("predicate_type={predicate}");
    match gh.api(&[
        &endpoint,
        "-X",
        "GET",
        "-f",
        &field,
        "--jq",
        ".attestations | length",
    ]) {
        Ok(count) => Ok(count.trim().parse::<u64>().is_ok_and(|count| count > 0)),
        Err(gh::Error::NotFound { .. }) => Ok(false),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::{RepoReport, Report, Settings};

    const AUDITED: &str = "---\nstatus: accepted\narea: profile\nscope: repo\nadopted: 2026-12-01\n---\n\n# Audited\n";

    fn release(tag: &str, published: Option<&str>, assets: &[(&str, Option<&str>)]) -> Release {
        Release {
            tag: tag.into(),
            draft: published.is_none(),
            published_at: published.map(str::to_string),
            assets: assets
                .iter()
                .map(|(name, digest)| Asset {
                    name: (*name).into(),
                    digest: digest.map(str::to_string),
                })
                .collect(),
        }
    }

    /// Every evidence asset, so only what a test adds is reported.
    const EVIDENCE: [(&str, Option<&str>); 5] = [
        ("SHA256SUMS", Some("sha256:1")),
        ("tend.txt", Some("sha256:2")),
        ("junit-unit.xml", Some("sha256:3")),
        ("hedgewitch.cdx.json", Some("sha256:4")),
        ("matrix.csv", Some("sha256:5")),
    ];

    fn none_attested(_: &str, _: &str) -> Result<bool, gh::Error> {
        Ok(false)
    }

    #[test]
    fn only_audited_repositories_are_checked() {
        assert_eq!(since(AUDITED), Some(Some("2026-12-01".to_string())));
        assert_eq!(since(&AUDITED.replace("accepted", "proposed")), None);
        assert_eq!(
            since(&AUDITED.replace("scope: repo", "scope: estate")),
            None
        );
        assert_eq!(since("# Audited\n"), None);
    }

    #[test]
    fn releases_since_the_adopted_date_are_checked() {
        let releases = [
            release("v0.1.0", Some("2026-11-30T23:59:59Z"), &[]),
            release("v0.2.0", Some("2026-12-01T00:00:00Z"), &[]),
            release("v0.3.0-rc.1", Some("2026-12-10T08:00:00Z"), &[]),
            release("v0.3.0", None, &[]),
        ];
        let tags: Vec<&str> = checked(&releases, "2026-12-01")
            .iter()
            .map(|release| release.tag.as_str())
            .collect();
        assert_eq!(tags, ["v0.2.0", "v0.3.0-rc.1"]);
        assert_eq!(
            since(&AUDITED.replace("2026-12-01", "December")),
            Some(None)
        );
        assert_eq!(
            since(&AUDITED.replace("2026-12-01", "2026-02-30")),
            Some(None)
        );
    }

    #[test]
    fn missing_assets_are_reported() {
        let bare = [release(
            "v1.0.0",
            Some("2026-12-02T00:00:00Z"),
            &[
                ("JUnit.xml", Some("sha256:9")),
                ("matrix.txt", Some("sha256:8")),
            ],
        )];
        let found = check(&bare, "2026-12-01", |_, _| Ok(true)).unwrap();
        let missing: Vec<(&str, EvidenceGap)> = found
            .iter()
            .map(|gap| (gap.asset.as_str(), gap.missing))
            .collect();
        assert_eq!(
            missing,
            [
                ("SHA256SUMS", EvidenceGap::Asset),
                ("tend.txt", EvidenceGap::Asset),
                ("junit*.xml", EvidenceGap::Asset),
                ("*.cdx.json", EvidenceGap::Asset),
                ("matrix.md or matrix.csv", EvidenceGap::Asset),
            ]
        );
        assert!(found.iter().all(|gap| gap.tag == "v1.0.0"));
        let whole = [release("v1.0.0", Some("2026-12-02T00:00:00Z"), &EVIDENCE)];
        assert_eq!(check(&whole, "2026-12-01", none_attested).unwrap(), []);
    }

    #[test]
    fn assets_without_attestations_are_reported() {
        let mut assets = EVIDENCE.to_vec();
        assets.extend([
            ("app-linux", Some("sha256:a")),
            ("app-mac", Some("sha256:b")),
            ("app-win", None),
        ]);
        let releases = [release("v1.0.0", Some("2026-12-02T00:00:00Z"), &assets)];
        let mut asked = Vec::new();
        let found = check(&releases, "2026-12-01", |digest, predicate| {
            asked.push(format!("{digest} {predicate}"));
            Ok(digest == "sha256:a" || (digest == "sha256:b" && predicate == PROVENANCE))
        })
        .unwrap();
        let missing: Vec<(&str, EvidenceGap)> = found
            .iter()
            .map(|gap| (gap.asset.as_str(), gap.missing))
            .collect();
        assert_eq!(
            missing,
            [
                ("app-mac", EvidenceGap::Sbom),
                ("app-win", EvidenceGap::Provenance),
                ("app-win", EvidenceGap::Sbom),
            ]
        );
        assert_eq!(
            asked,
            [
                format!("sha256:a {PROVENANCE}"),
                format!("sha256:a {SBOM}"),
                format!("sha256:b {PROVENANCE}"),
                format!("sha256:b {SBOM}"),
            ]
        );
    }

    #[test]
    fn a_failed_lookup_is_an_error_not_a_finding() {
        let mut assets = EVIDENCE.to_vec();
        assets.push(("app-linux", Some("sha256:a")));
        let releases = [release("v1.0.0", Some("2026-12-02T00:00:00Z"), &assets)];
        let failed = check(&releases, "2026-12-01", |_, _| {
            Err(gh::Error::Failed {
                request: "gh api".into(),
                detail: "HTTP 502".into(),
            })
        });
        assert!(matches!(failed, Err(gh::Error::Failed { .. })));
        let dir = crate::gh::tests::temp_dir("evidence-gh");
        let gh = |stdout: &str, stderr: &str, status: i32| {
            Gh::new(crate::gh::tests::fake_gh(&dir, stdout, stderr, status).to_string_lossy())
        };
        assert!(matches!(
            releases_of(&gh("", "gh: Server Error (HTTP 502)", 1)),
            Err(gh::Error::Failed { .. })
        ));
        assert!(matches!(
            releases_of(&gh("{\"oops\":1}\n", "", 0)),
            Err(gh::Error::Failed { .. })
        ));
        assert_eq!(
            releases_of(&gh("{\"tag_name\":\"v1\",\"draft\":false,\"prerelease\":true,\"published_at\":\"2026-12-02T00:00:00Z\",\"assets\":[{\"name\":\"a\",\"digest\":null}]}\n", "", 0)).unwrap(),
            [release("v1", Some("2026-12-02T00:00:00Z"), &[("a", None)])]
        );
        assert!(
            !attested(
                &gh("", "gh: Not Found (HTTP 404)", 1),
                "o",
                "r",
                "sha256:a",
                SBOM
            )
            .unwrap()
        );
        assert!(attested(&gh("2\n", "", 0), "o", "r", "sha256:a", SBOM).unwrap());
        assert!(
            attested(
                &gh("", "gh: Server Error (HTTP 502)", 1),
                "o",
                "r",
                "sha256:a",
                SBOM
            )
            .is_err()
        );
    }

    fn releases_of(gh: &Gh) -> Result<Vec<Release>, gh::Error> {
        releases(gh, "o", "r")
    }

    #[test]
    fn findings_dont_change_the_exit_status() {
        let mut report = Report::new(
            "o",
            Settings {
                slow_roots: Default::default(),
                overgrowth: Default::default(),
            },
        );
        let mut repo = RepoReport::new("r");
        repo.release_evidence = check(
            &[release("v1.0.0", Some("2026-12-02T00:00:00Z"), &[])],
            "2026-12-01",
            none_attested,
        )
        .unwrap();
        repo.overdue_reviews.push(crate::report::OverdueReview {
            path: "docs/threat-model.md".into(),
            threat: None,
            date: "2020-01-01".into(),
        });
        repo.stale_markers.push(crate::report::StaleMarker {
            path: "docs/design.md".into(),
            line: 3,
            issue: "o/r#1".into(),
            state: crate::report::MarkerState::Closed,
        });
        report.repos.push(repo);
        assert_eq!(report.exit_status(), 0);
    }
}
