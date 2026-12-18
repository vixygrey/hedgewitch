//! Every GitHub request goes through the `gh` CLI, so Hedgewitch never handles a token
//! (decisions/reading-repositories.md). This module runs `gh` and turns its failures into errors that say what to do.

use std::fmt;
use std::io;
use std::process::Command;

/// Runs the GitHub CLI.
#[derive(Debug, Clone)]
pub struct Gh {
    program: String,
}

impl Default for Gh {
    fn default() -> Self {
        Self::new("gh")
    }
}

/// Why a `gh` command failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `gh` isn't installed, or isn't on `PATH`.
    NotInstalled { program: String },
    /// `gh` has no credentials, or they were rejected.
    NotAuthenticated { request: String },
    /// The credentials can't do what was asked.
    Forbidden { request: String, detail: String },
    /// GitHub says the thing doesn't exist, which is also what it says when the
    /// credentials can't see a private repository.
    NotFound { request: String },
    /// Anything else `gh` reported.
    Failed { request: String, detail: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const PERMISSIONS: &str = "The README's Permissions section lists what each rite needs.";
        match self {
            Error::NotInstalled { program } => write!(
                f,
                "Could not run `{program}`: the GitHub CLI isn't installed or isn't on PATH. \
                 Install it from https://cli.github.com, then run `gh auth login`."
            ),
            Error::NotAuthenticated { request } => write!(
                f,
                "`{request}` failed because gh has no GitHub credentials, or they were \
                 rejected. Run `gh auth login`, or set GH_TOKEN or GITHUB_TOKEN to a valid \
                 token."
            ),
            Error::Forbidden { request, detail } => write!(
                f,
                "`{request}` was refused: the token gh is using doesn't have permission \
                 ({detail}). {PERMISSIONS}"
            ),
            Error::NotFound { request } => write!(
                f,
                "`{request}` found nothing. Check the owner and repository names; if the \
                 repository is private, the token gh is using may not be able to see it. \
                 {PERMISSIONS}"
            ),
            Error::Failed { request, detail } => write!(f, "`{request}` failed: {detail}"),
        }
    }
}

impl std::error::Error for Error {}

impl Gh {
    /// A `gh` found as `program`, by path or on `PATH`.
    pub fn new(program: impl Into<String>) -> Self {
        Self {
            program: program.into(),
        }
    }

    /// The program this runs, for configuring git's credential helper.
    pub fn program(&self) -> &str {
        &self.program
    }

    /// Runs `gh` with `args` and returns what it printed.
    pub fn run(&self, args: &[&str]) -> Result<String, Error> {
        let request = format!("gh {}", args.join(" "));
        let output =
            Command::new(&self.program)
                .args(args)
                .output()
                .map_err(|error| match error.kind() {
                    io::ErrorKind::NotFound => Error::NotInstalled {
                        program: self.program.clone(),
                    },
                    _ => Error::Failed {
                        request: request.clone(),
                        detail: error.to_string(),
                    },
                })?;
        if output.status.success() {
            return String::from_utf8(output.stdout).map_err(|_| Error::Failed {
                request,
                detail: "it printed text that isn't UTF-8".into(),
            });
        }
        Err(classify(
            request,
            String::from_utf8_lossy(&output.stderr).trim(),
        ))
    }

    /// `gh api` with `args`, such as an endpoint and flags.
    pub fn api(&self, args: &[&str]) -> Result<String, Error> {
        let mut all = vec!["api"];
        all.extend_from_slice(args);
        self.run(&all)
    }
}

/// Turns what `gh` printed on failure into an error.
fn classify(request: String, stderr: &str) -> Error {
    let detail = stderr.lines().last().unwrap_or("no details").to_string();
    if stderr.contains("HTTP 401")
        || stderr.contains("gh auth login")
        || stderr.contains("Bad credentials")
    {
        Error::NotAuthenticated { request }
    } else if stderr.contains("HTTP 403") || stderr.contains("Resource not accessible") {
        Error::Forbidden { request, detail }
    } else if stderr.contains("HTTP 404") {
        Error::NotFound { request }
    } else {
        Error::Failed { request, detail }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    /// A fake `gh` in `dir` that prints `stdout` and `stderr` and exits with `status`.
    ///
    /// It links to the static `testdata/fake-gh` and writes only the plain files that script
    /// reads, never an executable: Linux refuses to run a file that another thread's
    /// freshly forked child still holds open for writing, which made tests fail now and
    /// then (#31).
    pub(crate) fn fake_gh(dir: &Path, stdout: &str, stderr: &str, status: i32) -> PathBuf {
        std::fs::write(dir.join("stdout"), stdout).unwrap();
        std::fs::write(dir.join("stderr"), stderr).unwrap();
        std::fs::write(dir.join("status"), status.to_string()).unwrap();
        let link = dir.join("gh");
        if link.symlink_metadata().is_ok() {
            std::fs::remove_file(&link).unwrap();
        }
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/fake-gh");
        std::os::unix::fs::symlink(script, &link).unwrap();
        link
    }

    pub(crate) fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hedgewitch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn success_returns_what_gh_printed() {
        let dir = temp_dir("gh-ok");
        let gh = Gh::new(fake_gh(&dir, "{}", "", 0).to_string_lossy());
        assert_eq!(gh.api(&["user"]).unwrap(), "{}");
    }

    #[test]
    fn failures_say_what_to_do() {
        let dir = temp_dir("gh-fail");
        for (stderr, expected) in [
            ("gh: Bad credentials (HTTP 401)", "Run `gh auth login`"),
            (
                "To get started with GitHub CLI, please run:  gh auth login",
                "Run `gh auth login`",
            ),
            (
                "gh: Resource not accessible by personal access token (HTTP 403)",
                "doesn't have permission",
            ),
            ("gh: Not Found (HTTP 404)", "may not be able to see it"),
            ("gh: something else", "failed: gh: something else"),
        ] {
            let gh = Gh::new(fake_gh(&dir, "", stderr, 1).to_string_lossy());
            let message = gh.api(&["repos/o/r"]).unwrap_err().to_string();
            assert!(message.contains(expected), "{stderr}: {message}");
        }
    }

    #[test]
    fn a_missing_gh_says_how_to_install_it() {
        let gh = Gh::new("/nonexistent/hedgewitch-test-gh");
        let error = gh.api(&["user"]).unwrap_err();
        assert!(matches!(error, Error::NotInstalled { .. }));
        assert!(error.to_string().contains("https://cli.github.com"));
    }
}
