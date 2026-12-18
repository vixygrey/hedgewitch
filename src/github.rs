//! What Hedgewitch reads about a repository itself, rather than its files, through `gh`
//! (decisions/reading-repositories.md).

use crate::gh::{self, Gh};

/// A repository's settings, as the checks need them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repository {
    /// Its GitHub description, or `None` when it has none.
    pub description: Option<String>,
    /// The branch the checks judge.
    pub default_branch: String,
    /// Whether it is archived, and so read-only.
    pub archived: bool,
}

/// Reads `owner/repo` through `gh`.
pub fn repository(gh: &Gh, owner: &str, repo: &str) -> Result<Repository, gh::Error> {
    let endpoint = format!("repos/{owner}/{repo}");
    let text = gh.api(&[&endpoint])?;
    #[derive(serde::Deserialize)]
    struct Answer {
        description: Option<String>,
        default_branch: String,
        archived: bool,
    }
    serde_json::from_str::<Answer>(&text)
        .map(|answer| Repository {
            description: answer.description.filter(|d| !d.trim().is_empty()),
            default_branch: answer.default_branch,
            archived: answer.archived,
        })
        .map_err(|error| gh::Error::Failed {
            request: format!("gh api {endpoint}"),
            detail: format!("GitHub's answer wasn't the expected shape: {error}"),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::{fake_gh, temp_dir};

    #[test]
    fn repositories_are_read_through_gh() {
        let dir = temp_dir("github-repository");
        let gh = |stdout: &str, stderr: &str, status: i32| {
            Gh::new(fake_gh(&dir, stdout, stderr, status).to_string_lossy())
        };
        assert_eq!(
            repository(
                &gh(
                    r#"{"description":"🔮 Wards","default_branch":"main","archived":false}"#,
                    "",
                    0
                ),
                "o",
                "r"
            )
            .unwrap(),
            Repository {
                description: Some("🔮 Wards".into()),
                default_branch: "main".into(),
                archived: false,
            }
        );
        for empty in ["null", r#""  ""#] {
            let answer =
                format!(r#"{{"description":{empty},"default_branch":"trunk","archived":false}}"#);
            assert_eq!(
                repository(&gh(&answer, "", 0), "o", "r")
                    .unwrap()
                    .description,
                None
            );
        }
        assert!(matches!(
            repository(&gh("", "gh: Not Found (HTTP 404)", 1), "o", "r"),
            Err(gh::Error::NotFound { .. })
        ));
        assert!(matches!(
            repository(&gh(r#"{"description":null}"#, "", 0), "o", "r"),
            Err(gh::Error::Failed { .. })
        ));
    }
}
