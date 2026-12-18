//! The clone cache: one bare, partial clone of each repository, refreshed at each run and
//! shared by every rite (decisions/reading-repositories.md).

use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::gh::Gh;

/// The environment variable that names the cache directory.
pub const ENV_VAR: &str = "HEDGEWITCH_CACHE";

/// Why a clone couldn't be made or refreshed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// None of `HEDGEWITCH_CACHE`, `XDG_CACHE_HOME`, and `HOME` is set.
    NoCacheDir,
    /// An owner or repository name that can't be used safely in a path.
    BadName { name: String },
    /// `git` isn't installed, or isn't on `PATH`.
    NoGit,
    /// A `git` command failed.
    Git { command: String, detail: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoCacheDir => write!(
                f,
                "None of {ENV_VAR}, XDG_CACHE_HOME, and HOME is set, so Hedgewitch has nowhere \
                 to keep its clones. Set {ENV_VAR} to a directory."
            ),
            Error::BadName { name } => write!(
                f,
                "`{name}` isn't a GitHub owner or repository name, so Hedgewitch won't use it \
                 in a path. Names use only letters, digits, `-`, `_`, and `.`."
            ),
            Error::NoGit => write!(
                f,
                "Could not run `git`: it isn't installed or isn't on PATH. Install git, then \
                 run Hedgewitch again."
            ),
            Error::Git { command, detail } => write!(
                f,
                "`{command}` failed: {detail}. Hedgewitch's cache is safe to delete if a clone \
                 is damaged; it clones again on the next run."
            ),
        }
    }
}

impl std::error::Error for Error {}

/// Where the cache lives: [`ENV_VAR`], then `$XDG_CACHE_HOME/hedgewitch` when that is
/// absolute, then `~/.cache/hedgewitch`. `env` reads the environment, so tests can supply
/// their own.
pub fn locate(env: impl Fn(&str) -> Option<String>) -> Result<PathBuf, Error> {
    if let Some(dir) = env(ENV_VAR).filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    if let Some(xdg) = env("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        return Ok(xdg.join("hedgewitch"));
    }
    env("HOME")
        .filter(|home| !home.is_empty())
        .map(|home| PathBuf::from(home).join(".cache").join("hedgewitch"))
        .ok_or(Error::NoCacheDir)
}

/// Whether `name` is safe to use as one path component: non-empty, not `.` or `..`, and
/// only the characters GitHub allows in owner and repository names.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// The clone cache.
#[derive(Debug, Clone)]
pub struct Cache {
    root: PathBuf,
    gh: Gh,
    remote_base: String,
}

impl Cache {
    /// A cache in `root`, cloning from GitHub with `gh`'s credentials.
    pub fn new(root: PathBuf, gh: Gh) -> Self {
        Self {
            root,
            gh,
            remote_base: "https://github.com".into(),
        }
    }

    /// A cache in `root` that clones from `remote_base` instead of GitHub, for tests.
    #[cfg(test)]
    pub(crate) fn with_remote(root: PathBuf, gh: Gh, remote_base: String) -> Self {
        Self {
            root,
            gh,
            remote_base,
        }
    }

    /// Where `owner/repo` is cloned, after checking both names are safe.
    pub fn path(&self, owner: &str, repo: &str) -> Result<PathBuf, Error> {
        for name in [owner, repo] {
            if !valid_name(name) {
                return Err(Error::BadName {
                    name: name.to_string(),
                });
            }
        }
        Ok(self.root.join("clones").join(owner).join(repo))
    }

    /// Makes sure `owner/repo` is cloned and up to date, and returns where.
    pub fn clone_or_fetch(&self, owner: &str, repo: &str) -> Result<PathBuf, Error> {
        let path = self.path(owner, repo)?;
        if !path.join("HEAD").is_file() {
            let parent = path.parent().unwrap_or(&self.root);
            std::fs::create_dir_all(parent).map_err(|error| Error::Git {
                command: format!("create {}", parent.display()),
                detail: error.to_string(),
            })?;
            let url = format!("{}/{owner}/{repo}.git", self.remote_base);
            let target = path.to_string_lossy();
            self.git(
                None,
                &[
                    "clone",
                    "--bare",
                    "--filter=blob:none",
                    "--quiet",
                    &url,
                    &target,
                ],
            )?;
        }
        // Branches are kept twice: as local branches, which `HEAD` and the checks read,
        // and as `origin/*`, which tell the push scan what GitHub already has
        // (decisions/prune.md).
        self.git(
            Some(&path),
            &[
                "fetch",
                "--quiet",
                "--prune",
                "--filter=blob:none",
                "origin",
                "+refs/heads/*:refs/heads/*",
                "+refs/heads/*:refs/remotes/origin/*",
                "+refs/tags/*:refs/tags/*",
            ],
        )?;
        Ok(path)
    }

    /// Environment variables that make git authenticate with `gh`, as
    /// the cache's own commands do, without writing it to any configuration (decisions/reading-repositories.md).
    pub fn git_env(&self) -> Vec<(String, String)> {
        vec![
            ("GIT_CONFIG_COUNT".into(), "2".into()),
            ("GIT_CONFIG_KEY_0".into(), "credential.helper".into()),
            ("GIT_CONFIG_VALUE_0".into(), String::new()),
            ("GIT_CONFIG_KEY_1".into(), "credential.helper".into()),
            (
                "GIT_CONFIG_VALUE_1".into(),
                format!("!{} auth git-credential", self.gh.program()),
            ),
            ("GIT_LFS_SKIP_SMUDGE".into(), "1".into()),
        ]
    }

    /// The cache's directory: a working directory no repository controls, for tools such as
    /// Cargo that read configuration from where they run (decisions/cargo-overgrowth.md).
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Runs `work` on a temporary checkout of the default branch of the clone at `clone`,
    /// then removes the checkout (decisions/reading-repositories.md). Checking out fetches the contents of files the
    /// partial clone doesn't have yet.
    pub fn with_checkout<T>(
        &self,
        clone: &Path,
        work: impl FnOnce(&Path) -> T,
    ) -> Result<T, Error> {
        let name = clone
            .file_name()
            .map_or_else(|| "repo".into(), |n| n.to_string_lossy().into_owned());
        // Unique within this process too, so checkouts made at once don't collide.
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let checkout =
            std::env::temp_dir().join(format!("hedgewitch-{}-{n}-{name}", std::process::id()));
        if checkout.exists() {
            std::fs::remove_dir_all(&checkout).map_err(|error| Error::Git {
                command: format!("remove the stale checkout {}", checkout.display()),
                detail: error.to_string(),
            })?;
        }
        // Forget checkouts whose directories are gone, such as one from a run that crashed.
        self.git(Some(clone), &["worktree", "prune"])?;
        let target = checkout.to_string_lossy();
        self.git(
            Some(clone),
            &["worktree", "add", "--detach", "--quiet", &target, "HEAD"],
        )?;
        let result = work(&checkout);
        self.git(Some(clone), &["worktree", "remove", "--force", &target])?;
        Ok(result)
    }

    /// Runs `git` in `dir`, authenticating through `gh auth git-credential` so no token is
    /// stored in git's configuration (decisions/reading-repositories.md).
    fn git(&self, dir: Option<&Path>, args: &[&str]) -> Result<(), Error> {
        self.git_output(dir, args).map(|_| ())
    }

    /// Runs `git` as [`Cache::git`] does, and returns what it printed.
    fn git_output(&self, dir: Option<&Path>, args: &[&str]) -> Result<String, Error> {
        self.git_bytes(dir, args)
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Runs `git` as [`Cache::git`] does, and returns the bytes it printed, unchanged.
    fn git_bytes(&self, dir: Option<&Path>, args: &[&str]) -> Result<Vec<u8>, Error> {
        let helper = format!(
            "credential.helper=!{} auth git-credential",
            self.gh.program()
        );
        let mut command = Command::new("git");
        if let Some(dir) = dir {
            command.arg("-C").arg(dir);
        }
        command
            .args(["-c", "credential.helper=", "-c", &helper])
            .args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            // Checkouts are read, never built, so large files stored with Git LFS stay as
            // their small pointer files.
            .env("GIT_LFS_SKIP_SMUDGE", "1");
        let shown = format!("git {}", args.join(" "));
        let output = command.output().map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => Error::NoGit,
            _ => Error::Git {
                command: shown.clone(),
                detail: error.to_string(),
            },
        })?;
        if output.status.success() {
            Ok(output.stdout)
        } else {
            Err(Error::Git {
                command: shown,
                detail: String::from_utf8_lossy(&output.stderr).trim().to_string(),
            })
        }
    }

    /// The commit `name` (a branch, a tag, or `refs/...`) names in the clone at `clone`, or
    /// `None` when it names nothing.
    pub fn commit_of(&self, clone: &Path, name: &str) -> Result<Option<String>, Error> {
        let listed = self.git_output(
            Some(clone),
            &[
                "for-each-ref",
                "--format=%(objectname)",
                name,
                &format!("refs/heads/{name}"),
                &format!("refs/tags/{name}"),
            ],
        )?;
        if listed.trim().is_empty() {
            return Ok(None);
        }
        let commit = self.git_output(
            Some(clone),
            &[
                "rev-parse",
                "--verify",
                "--end-of-options",
                &format!("{}^{{commit}}", listed.lines().next().unwrap_or_default()),
            ],
        )?;
        Ok(Some(commit.trim().to_string()))
    }

    /// The paths whose contents differ between the commits `a` and `b`, read from their
    /// trees, so no file contents are fetched.
    pub fn differing(&self, clone: &Path, a: &str, b: &str) -> Result<Vec<String>, Error> {
        let listed = self.git_output(
            Some(clone),
            &["diff", "--no-renames", "--name-only", "-z", a, b, "--"],
        )?;
        Ok(listed
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(str::to_string)
            .collect())
    }

    /// The branches of the clone at `clone` whose work is on `default`: each tip is
    /// reachable from `default` without being one of its own first-parent commits, so a
    /// branch landed by a merge commit counts, and a branch with no commits of its own
    /// doesn't (decisions/merged-branches.md). `default` itself is never listed.
    pub fn merged_branches(&self, clone: &Path, default: &str) -> Result<Vec<BranchTip>, Error> {
        let default_ref = format!("refs/heads/{default}");
        let own: std::collections::HashSet<String> = self
            .git_output(
                Some(clone),
                &["rev-list", "--first-parent", &default_ref, "--"],
            )?
            .lines()
            .map(str::to_string)
            .collect();
        let listed = self.git_output(
            Some(clone),
            &[
                "for-each-ref",
                &format!("--merged={default_ref}"),
                "--format=%(objectname)%00%(refname)%00%(committerdate:iso-strict)%00%(contents:subject)",
                "refs/heads/",
            ],
        )?;
        Ok(listed
            .lines()
            .filter_map(|line| {
                let mut parts = line.splitn(4, '\0');
                let sha = parts.next()?;
                let name = parts.next()?.strip_prefix("refs/heads/")?;
                let date = parts.next()?;
                let subject = parts.next().unwrap_or_default();
                (name != default && !own.contains(sha)).then(|| BranchTip {
                    name: name.to_string(),
                    sha: sha.to_string(),
                    date: date.to_string(),
                    subject: subject.to_string(),
                })
            })
            .collect())
    }

    /// Deletes `branch` on the clone's remote, but only while it still points at `sha`.
    pub fn delete_branch(&self, clone: &Path, branch: &str, sha: &str) -> Result<Deletion, Error> {
        let remote_ref = format!("refs/heads/{branch}");
        match self.git(
            Some(clone),
            &[
                "push",
                "--quiet",
                &format!("--force-with-lease={remote_ref}:{sha}"),
                "origin",
                &format!(":{remote_ref}"),
            ],
        ) {
            Ok(()) => Ok(Deletion::Deleted),
            // A lease fails as stale whether the branch moved or is gone, so ask which.
            Err(Error::Git { detail, .. }) if detail.contains("stale info") => {
                let listed = self.git_output(
                    Some(clone),
                    &["ls-remote", "--heads", "origin", &remote_ref],
                )?;
                Ok(if listed.trim().is_empty() {
                    Deletion::Gone
                } else {
                    Deletion::Moved
                })
            }
            Err(error) => Err(error),
        }
    }

    /// The contents of `path` in the commit `commit`, fetching them if the partial clone
    /// lacks them, or `None` when the commit has no such file.
    pub fn read(&self, clone: &Path, commit: &str, path: &str) -> Result<Option<String>, Error> {
        Ok(self
            .read_bytes(clone, commit, path)?
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))
    }

    /// The bytes of `path` in the commit `commit`, exactly as committed, fetching them if
    /// the partial clone lacks them, or `None` when the commit has no such file.
    pub fn read_bytes(
        &self,
        clone: &Path,
        commit: &str,
        path: &str,
    ) -> Result<Option<Vec<u8>>, Error> {
        let listed =
            self.git_output(Some(clone), &["ls-tree", "--name-only", commit, "--", path])?;
        if listed.trim().is_empty() {
            return Ok(None);
        }
        self.git_bytes(
            Some(clone),
            &["cat-file", "blob", &format!("{commit}:{path}")],
        )
        .map(Some)
    }
}

/// A branch and the commit at its tip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchTip {
    pub name: String,
    pub sha: String,
    /// The tip's committer date, in ISO 8601.
    pub date: String,
    /// The first line of the tip's message.
    pub subject: String,
}

/// What became of a branch prune set out to delete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deletion {
    Deleted,
    /// It no longer points where it did when it was read, so it was left alone.
    Moved,
    /// It was already gone.
    Gone,
}

/// Every file path on the default branch of the bare clone at `clone`, as `git ls-tree`
/// lists them. A partial clone has every tree, so this fetches no file contents.
pub fn files(clone: &Path) -> Result<Vec<String>, Error> {
    let shown = "git ls-tree -r --name-only HEAD".to_string();
    let output = Command::new("git")
        .arg("-C")
        .arg(clone)
        .args(["ls-tree", "-r", "-z", "--name-only", "HEAD"])
        .output()
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => Error::NoGit,
            _ => Error::Git {
                command: shown.clone(),
                detail: error.to_string(),
            },
        })?;
    if !output.status.success() {
        return Err(Error::Git {
            command: shown,
            detail: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    Ok(output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(|path| String::from_utf8_lossy(path).into_owned())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::temp_dir;

    fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_string())
        }
    }

    #[test]
    fn the_cache_is_found_in_order() {
        let all = [
            (ENV_VAR, "/c"),
            ("XDG_CACHE_HOME", "/xdg"),
            ("HOME", "/home/me"),
        ];
        assert_eq!(locate(env(&all)).unwrap(), PathBuf::from("/c"));
        assert_eq!(
            locate(env(&all[1..])).unwrap(),
            PathBuf::from("/xdg/hedgewitch")
        );
        assert_eq!(
            locate(env(&all[2..])).unwrap(),
            PathBuf::from("/home/me/.cache/hedgewitch")
        );
        assert_eq!(
            locate(env(&[("XDG_CACHE_HOME", "rel"), ("HOME", "/home/me")])).unwrap(),
            PathBuf::from("/home/me/.cache/hedgewitch")
        );
        assert_eq!(locate(env(&[])), Err(Error::NoCacheDir));
    }

    #[test]
    fn names_that_could_leave_the_cache_are_refused() {
        let cache = Cache::new(PathBuf::from("/cache"), Gh::default());
        assert_eq!(
            cache.path("vixygrey", "hedgewitch").unwrap(),
            PathBuf::from("/cache/clones/vixygrey/hedgewitch")
        );
        assert!(cache.path("vixygrey", "dot.name_ok-1").is_ok());
        for bad in ["", ".", "..", "../x", "a/b", "a\\b", "x y", "~", "naïve"] {
            assert_eq!(
                cache.path("vixygrey", bad),
                Err(Error::BadName { name: bad.into() }),
                "{bad:?}"
            );
            assert!(cache.path(bad, "repo").is_err(), "{bad:?}");
        }
    }

    fn git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.com",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    #[test]
    fn a_repository_is_cloned_bare_then_refreshed() {
        let dir = temp_dir("cache-clone");
        // A local origin standing in for GitHub: remotes/<owner>/<repo>.git.
        let origin = dir.join("remotes/owner/repo.git");
        std::fs::create_dir_all(&origin).unwrap();
        git(
            &origin,
            &["init", "--quiet", "--bare", "--initial-branch=main"],
        );
        let work = dir.join("work");
        std::fs::create_dir_all(&work).unwrap();
        git(&work, &["init", "--quiet", "--initial-branch=main"]);
        git(
            &work,
            &["commit", "--quiet", "--allow-empty", "-m", "first"],
        );
        git(
            &work,
            &["push", "--quiet", origin.to_str().unwrap(), "main"],
        );

        let mut cache = Cache::new(dir.join("cache"), Gh::default());
        cache.remote_base = format!("file://{}", dir.join("remotes").display());
        let path = cache.clone_or_fetch("owner", "repo").unwrap();
        assert_eq!(path, dir.join("cache/clones/owner/repo"));
        assert!(path.join("HEAD").is_file(), "a bare clone");
        assert!(!path.join(".git").exists(), "not a working clone");

        git(
            &work,
            &["commit", "--quiet", "--allow-empty", "-m", "second"],
        );
        git(
            &work,
            &["push", "--quiet", origin.to_str().unwrap(), "main"],
        );
        assert_eq!(cache.clone_or_fetch("owner", "repo").unwrap(), path);
        let log = Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["log", "--format=%s", "main"])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&log.stdout), "second\nfirst\n");
        let tracking = Command::new("git")
            .arg("-C")
            .arg(&path)
            .args(["log", "--format=%s", "origin/main"])
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&tracking.stdout),
            "second\nfirst\n",
            "origin/* follows GitHub too, for the push scan"
        );
        assert_eq!(
            files(&path).unwrap(),
            Vec::<String>::new(),
            "empty commits have no files"
        );
    }

    #[test]
    fn a_checkout_holds_the_default_branch_and_is_removed_after() {
        let dir = temp_dir("cache-checkout");
        let work = dir.join("work");
        std::fs::create_dir_all(work.join("src")).unwrap();
        git(&work, &["init", "--quiet", "--initial-branch=main"]);
        std::fs::write(work.join("src/lib.rs"), "pub fn x() {}\n").unwrap();
        git(&work, &["add", "--all"]);
        git(&work, &["commit", "--quiet", "-m", "first"]);
        let origin = dir.join("remotes/owner/repo.git");
        let status = Command::new("git")
            .args(["clone", "--quiet", "--bare"])
            .arg(&work)
            .arg(&origin)
            .status()
            .unwrap();
        assert!(status.success());

        let cache = Cache::with_remote(
            dir.join("cache"),
            Gh::default(),
            format!("file://{}", dir.join("remotes").display()),
        );
        let clone = cache.clone_or_fetch("owner", "repo").unwrap();
        let (checkout, text) = cache
            .with_checkout(&clone, |checkout| {
                (
                    checkout.to_path_buf(),
                    std::fs::read_to_string(checkout.join("src/lib.rs")).unwrap(),
                )
            })
            .unwrap();
        assert_eq!(text, "pub fn x() {}\n");
        assert!(!checkout.exists(), "the checkout is removed");
        // A second checkout works after the first is gone.
        assert!(
            cache
                .with_checkout(&clone, |c| c.join("src").is_dir())
                .unwrap()
        );
    }

    #[test]
    fn a_failed_clone_says_the_cache_is_safe_to_delete() {
        let dir = temp_dir("cache-fail");
        let mut cache = Cache::new(dir.join("cache"), Gh::default());
        cache.remote_base = format!("file://{}", dir.join("nowhere").display());
        let error = cache.clone_or_fetch("owner", "missing").unwrap_err();
        assert!(matches!(error, Error::Git { .. }), "{error:?}");
        assert!(error.to_string().contains("safe to delete"));
    }
}
