//! Bare soil (#23): a licence, a README, and a security policy every repository should
//! have, and private vulnerability reporting turned on.

use crate::gh::{self, Gh};
use crate::report::{Finding, Missing};

/// Directories GitHub looks in for a README and a security policy, besides the root.
const COMMUNITY_DIRS: &[&str] = &["", ".github/", "docs/"];

/// What `files`, every path on the default branch, lacks, and whether private
/// vulnerability reporting is off. `reporting` is `None` when it couldn't be checked; the
/// caller reports why.
pub fn check(files: &[String], reporting: Option<bool>) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut missing = |missing: Missing, fix: &str| {
        findings.push(Finding::BareSoil {
            missing,
            fix: fix.to_string(),
        });
    };
    if !files.iter().any(|path| is_licence(path)) {
        missing(
            Missing::Licence,
            "Add a licence file, such as LICENSE, at the repository's root.",
        );
    }
    if !files.iter().any(|path| in_community_dir(path, "readme")) {
        missing(
            Missing::Readme,
            "Add a README.md at the repository's root, in .github/, or in docs/.",
        );
    }
    if !files.iter().any(|path| in_community_dir(path, "security")) {
        missing(
            Missing::SecurityPolicy,
            "Add a SECURITY.md at the repository's root, in .github/, or in docs/, saying how to report a vulnerability privately.",
        );
    }
    if reporting == Some(false) {
        missing(
            Missing::PrivateVulnerabilityReporting,
            "Turn on private vulnerability reporting in the repository's Settings, under Advanced Security.",
        );
    }
    findings
}

/// Whether private vulnerability reporting is on for `owner/repo`, read through `gh`. GitHub
/// answers only to a token with Administration: read (see the README's Permissions).
pub fn private_reporting(gh: &Gh, owner: &str, repo: &str) -> Result<bool, gh::Error> {
    let endpoint = format!("repos/{owner}/{repo}/private-vulnerability-reporting");
    let text = gh.api(&[&endpoint])?;
    #[derive(serde::Deserialize)]
    struct Status {
        enabled: bool,
    }
    serde_json::from_str::<Status>(&text)
        .map(|status| status.enabled)
        .map_err(|error| gh::Error::Failed {
            request: format!("gh api {endpoint}"),
            detail: format!("GitHub's answer wasn't the expected shape: {error}"),
        })
}

/// A licence file at the root, as GitHub recognises one: LICENSE, LICENCE, COPYING, or
/// UNLICENSE, with any extension, in any case.
fn is_licence(path: &str) -> bool {
    if path.contains('/') {
        return false;
    }
    let stem = path.split('.').next().unwrap_or(path).to_ascii_lowercase();
    matches!(
        stem.as_str(),
        "license" | "licence" | "copying" | "unlicense"
    ) || stem.starts_with("license-")
        || stem.starts_with("licence-")
}

/// A file named `stem` (with any extension, in any case) at the root, in `.github/`, or in
/// `docs/`.
fn in_community_dir(path: &str, stem: &str) -> bool {
    COMMUNITY_DIRS.iter().any(|dir| {
        path.strip_prefix(dir).is_some_and(|name| {
            !name.contains('/')
                && name
                    .split('.')
                    .next()
                    .unwrap_or(name)
                    .eq_ignore_ascii_case(stem)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|p| (*p).to_string()).collect()
    }

    fn missing(findings: &[Finding]) -> Vec<Missing> {
        findings
            .iter()
            .filter_map(|finding| match finding {
                Finding::BareSoil { missing, .. } => Some(*missing),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_tended_repository_has_no_bare_soil() {
        let tended = files(&["LICENSE", "README.md", ".github/SECURITY.md", "src/main.rs"]);
        assert!(check(&tended, Some(true)).is_empty());
    }

    #[test]
    fn each_missing_thing_is_reported_with_what_to_add() {
        let findings = check(&files(&["src/main.rs"]), Some(false));
        assert_eq!(
            missing(&findings),
            [
                Missing::Licence,
                Missing::Readme,
                Missing::SecurityPolicy,
                Missing::PrivateVulnerabilityReporting
            ]
        );
        for finding in &findings {
            let Finding::BareSoil { fix, .. } = finding else {
                panic!("bare soil reports only bare soil: {finding:?}");
            };
            assert!(
                fix.starts_with("Add") || fix.starts_with("Turn on"),
                "{fix}"
            );
        }
    }

    #[test]
    fn licences_are_recognised_as_github_does() {
        for name in [
            "LICENSE",
            "LICENSE.md",
            "licence.txt",
            "COPYING",
            "UNLICENSE",
            "LICENSE-MIT",
        ] {
            assert!(is_licence(name), "{name}");
        }
        for name in [
            "docs/LICENSE",
            "LICENSES/MIT.txt",
            "license_notes.md",
            "README.md",
        ] {
            assert!(!is_licence(name), "{name}");
        }
    }

    #[test]
    fn readmes_and_policies_count_in_the_places_github_looks() {
        for path in [
            "README.md",
            "readme",
            ".github/README.md",
            "docs/Readme.rst",
        ] {
            assert!(in_community_dir(path, "readme"), "{path}");
        }
        for path in ["src/README.md", "docs/guide/README.md", "READMEFIRST.md"] {
            assert!(!in_community_dir(path, "readme"), "{path}");
        }
        assert!(in_community_dir("docs/SECURITY.md", "security"));
    }

    #[test]
    fn private_reporting_is_read_through_gh() {
        use crate::gh::tests::{fake_gh, temp_dir};
        let dir = temp_dir("bare-soil-reporting");
        let gh = |stdout: &str, stderr: &str, status: i32| {
            Gh::new(fake_gh(&dir, stdout, stderr, status).to_string_lossy())
        };
        assert!(private_reporting(&gh(r#"{"enabled":true}"#, "", 0), "o", "r").unwrap());
        assert!(!private_reporting(&gh(r#"{"enabled":false}"#, "", 0), "o", "r").unwrap());
        assert!(matches!(
            private_reporting(
                &gh("", "gh: Resource not accessible (HTTP 403)", 1),
                "o",
                "r"
            ),
            Err(gh::Error::Forbidden { .. })
        ));
        assert!(matches!(
            private_reporting(&gh("{}", "", 0), "o", "r"),
            Err(gh::Error::Failed { .. })
        ));
    }

    #[test]
    fn reporting_that_couldnt_be_checked_isnt_reported_as_off() {
        let tended = files(&["LICENSE", "README.md", "SECURITY.md"]);
        assert!(check(&tended, None).is_empty());
    }
}
