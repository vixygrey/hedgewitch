//! Making, signing, and pushing a commit in a temporary checkout, with git
//! (decisions/writing-changes.md, decisions/prune.md).
//!
//! Hedgewitch never handles a key: git signs with whatever the person running it
//! configured. Every commit is checked for a signature before it is pushed, and every push
//! goes through the repository's pre-push hooks, run by pre-commit, which scan it for
//! secrets.

use std::fmt;
use std::path::{Component, Path};
use std::process::Command;

/// Why a commit couldn't be made, signed, or pushed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// pre-commit isn't installed, or the repository has no `.pre-commit-config.yaml`, so
    /// no push would be scanned for secrets. Holds what to do about it.
    NoScannedPush { fix: String },
    /// A path to remove that could leave the checkout.
    BadPath { path: String },
    /// A command failed.
    Failed { command: String, detail: String },
    /// The commit isn't signed, so it wasn't pushed.
    Unsigned { commit: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoScannedPush { fix } => write!(
                f,
                "Hedgewitch pushes only through a secret scan, and none is set up here, so \
                 nothing was changed. To set one up, {fix}."
            ),
            Error::BadPath { path } => write!(
                f,
                "`{path}` isn't a path inside the repository, so prune won't remove it."
            ),
            Error::Failed { command, detail } => write!(f, "`{command}` failed: {detail}"),
            Error::Unsigned { commit } => write!(
                f,
                "Commit {commit} isn't signed, so it wasn't pushed. To sign, set git's \
                 user.signingkey and gpg.format, then prune again."
            ),
        }
    }
}

impl std::error::Error for Error {}

/// Runs `program` in `dir` with `env` added, returning what it printed on stdout.
fn run(
    dir: &Path,
    env: &[(String, String)],
    program: &str,
    args: &[&str],
) -> Result<String, Error> {
    let command = format!("{program} {}", args.join(" "));
    let output = Command::new(program)
        .current_dir(dir)
        .args(args)
        .envs(env.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|error| Error::Failed {
            command: command.clone(),
            detail: error.to_string(),
        })?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    Err(Error::Failed {
        command,
        detail: format!("{}\n{}", stderr.trim(), stdout.trim())
            .trim()
            .to_string(),
    })
}

/// Checks that a push from here can be scanned: pre-commit is installed, and the repository
/// has a `.pre-commit-config.yaml`. `dir` is where the probe runs, a directory no
/// repository controls.
pub fn check_push_is_scanned(
    dir: &Path,
    env: &[(String, String)],
    has_hook_config: bool,
) -> Result<(), Error> {
    let fix = if run(dir, env, "pre-commit", &["--version"]).is_err() {
        "install pre-commit (https://pre-commit.com)"
    } else if !has_hook_config {
        "add a .pre-commit-config.yaml whose pre-push hooks scan for secrets to the \
         repository's default branch"
    } else {
        return Ok(());
    };
    Err(Error::NoScannedPush { fix: fix.into() })
}

/// One change to a file, from the repository's root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    /// Remove a file, or a directory and everything in it.
    Remove(String),
    /// Write a file, replacing it if it exists.
    Write { path: String, contents: String },
}

impl Edit {
    fn path(&self) -> &str {
        match self {
            Edit::Remove(path) | Edit::Write { path, .. } => path,
        }
    }
}

/// A commit to make: its edits, its message, and the branch it goes on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change<'a> {
    pub edits: &'a [Edit],
    pub message: &'a str,
    pub branch: &'a str,
}

/// Makes `change` as a signed commit on top of `default` (the default branch's name) in the
/// checkout at `checkout`, and returns the commit's id. Stops if the commit isn't signed.
pub fn commit(
    checkout: &Path,
    env: &[(String, String)],
    default: &str,
    change: &Change<'_>,
) -> Result<String, Error> {
    let cut = change;
    if cut.branch == default {
        return Err(Error::Failed {
            command: "prune".into(),
            detail: format!("refusing to commit to the default branch `{default}`"),
        });
    }
    for path in cut.edits.iter().map(Edit::path) {
        let inside = !path.is_empty()
            && Path::new(path)
                .components()
                .all(|c| matches!(c, Component::Normal(_)));
        if !inside {
            return Err(Error::BadPath { path: path.into() });
        }
    }
    let git = |args: &[&str]| run(checkout, env, "git", args);
    git(&[
        "switch",
        "--quiet",
        "-C",
        cut.branch,
        &format!("origin/{default}"),
    ])?;
    apply(checkout, cut.edits)?;
    let mut add = vec!["add", "--all", "--"];
    add.extend(cut.edits.iter().map(Edit::path));
    git(&add)?;
    git(&["commit", "--quiet", "--gpg-sign", "--message", cut.message])?;
    let id = git(&["rev-parse", "HEAD"])?;
    let id = id.trim().to_string();
    if !signed(checkout, env, &id)? {
        return Err(Error::Unsigned { commit: id });
    }
    Ok(id)
}

/// Makes `edits` in the checkout's files, for git to stage.
fn apply(checkout: &Path, edits: &[Edit]) -> Result<(), Error> {
    for edit in edits {
        let full = checkout.join(edit.path());
        let done = match edit {
            Edit::Remove(_) if full.is_dir() => std::fs::remove_dir_all(&full),
            Edit::Remove(_) => std::fs::remove_file(&full),
            Edit::Write { contents, .. } => full
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(&full, contents)),
        };
        done.map_err(|error| Error::Failed {
            command: format!("edit {}", edit.path()),
            detail: error.to_string(),
        })?;
    }
    Ok(())
}

/// Whether the commit `id` carries a signature, read from its object's headers.
pub fn signed(checkout: &Path, env: &[(String, String)], id: &str) -> Result<bool, Error> {
    let object = run(checkout, env, "git", &["cat-file", "commit", id])?;
    Ok(object
        .lines()
        .take_while(|line| !line.is_empty())
        .any(|line| line.starts_with("gpgsig")))
}

/// Pushes `branch`, whose commit `id` was made on `default`, to `origin` through the
/// repository's pre-push hooks, as an installed hook would run them.
pub fn push(
    checkout: &Path,
    env: &[(String, String)],
    default: &str,
    branch: &str,
    id: &str,
) -> Result<(), Error> {
    if branch == default {
        return Err(Error::Failed {
            command: "prune".into(),
            detail: format!("refusing to push to the default branch `{default}`"),
        });
    }
    // A rerun replaces the branch an earlier run pushed, but only as the cache last fetched
    // it. The cache is a bare clone with no fetch refspec of its own, so git can't work out
    // what to expect and is told: the fetched commit, or nothing for a new branch.
    let fetched = run(
        checkout,
        env,
        "git",
        &[
            "for-each-ref",
            "--format=%(objectname)",
            &format!("refs/remotes/origin/{branch}"),
        ],
    )?;
    let lease = format!("--force-with-lease=refs/heads/{branch}:{}", fetched.trim());
    let base = format!("origin/{default}");
    run(
        checkout,
        env,
        "pre-commit",
        &[
            "run",
            "--hook-stage",
            "pre-push",
            "--from-ref",
            &base,
            "--to-ref",
            id,
        ],
    )?;
    run(
        checkout,
        env,
        "git",
        &[
            "push",
            "--quiet",
            &lease,
            "origin",
            &format!("{id}:refs/heads/{branch}"),
        ],
    )?;
    Ok(())
}

/// Makes the annotated tag `tag` on `commit` in the repository at `repo`, signed with the
/// signing setup of the person running Hedgewitch, checks that it carries a signature, and
/// pushes only the tag to `origin`.
pub fn sign_and_push_tag(
    repo: &Path,
    env: &[(String, String)],
    tag: &str,
    commit: &str,
    message: &str,
) -> Result<(), Error> {
    let git = |args: &[&str]| run(repo, env, "git", args);
    git(&[
        "tag",
        "--sign",
        "--message",
        message,
        "--end-of-options",
        tag,
        commit,
    ])?;
    let object = git(&["cat-file", "tag", tag])?;
    let signed = object.lines().any(|line| {
        line == "-----BEGIN SSH SIGNATURE-----" || line == "-----BEGIN PGP SIGNATURE-----"
    });
    if !signed {
        git(&["tag", "--delete", tag])?;
        return Err(Error::Unsigned {
            commit: format!("tag {tag}"),
        });
    }
    // A tag adds no commits, so there's nothing new for the secret scan to read
    // (decisions/press.md).
    git(&["push", "--quiet", "origin", &format!("refs/tags/{tag}")])?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::gh::tests::temp_dir;
    use std::path::PathBuf;

    /// A `.pre-commit-config.yaml` whose pre-push hook passes.
    pub(crate) const HOOKS: &str = "repos:\n  - repo: local\n    hooks:\n      - id: ok\n        name: ok\n        entry: \"true\"\n        language: system\n        stages: [pre-push]\n";

    /// A signing key, and git configured to sign with it (or not).
    pub(crate) struct Setup {
        pub dir: PathBuf,
        pub env: Vec<(String, String)>,
    }

    impl Setup {
        pub(crate) fn new(name: &str, sign: bool) -> Self {
            let dir = temp_dir(name);
            let key = dir.join("key");
            let status = Command::new("ssh-keygen")
                .args(["-q", "-t", "ed25519", "-N", "", "-C", "test", "-f"])
                .arg(&key)
                .status()
                .unwrap();
            assert!(status.success());
            let pubkey = format!("{}.pub", key.display());
            let mut git = String::from(
                "[user]\n\tname = T\n\temail = t@example.com\n[init]\n\tdefaultBranch = main\n",
            );
            if sign {
                git.push_str(&format!(
                    "[gpg]\n\tformat = ssh\n[user]\n\tsigningkey = {pubkey}\n"
                ));
            }
            std::fs::write(dir.join("git.config"), git).unwrap();
            let env = vec![
                (
                    "GIT_CONFIG_GLOBAL".into(),
                    dir.join("git.config").display().to_string(),
                ),
                ("GIT_CONFIG_NOSYSTEM".into(), "1".into()),
                (
                    "PRE_COMMIT_HOME".into(),
                    dir.join("pre-commit").display().to_string(),
                ),
            ];
            Self { dir, env }
        }

        pub(crate) fn run(&self, dir: &Path, program: &str, args: &[&str]) -> String {
            run(dir, &self.env, program, args).unwrap()
        }

        /// An origin holding `files` on `main`, and a checkout of it as prune makes one: a
        /// worktree of a bare clone, at the default branch, with `origin/*` refs.
        pub(crate) fn origin_and_checkout(&self, files: &[(&str, &str)]) -> (PathBuf, PathBuf) {
            let work = self.dir.join("work");
            std::fs::create_dir_all(&work).unwrap();
            self.run(&work, "git", &["init", "--quiet"]);
            for (path, text) in files {
                let file = work.join(path);
                std::fs::create_dir_all(file.parent().unwrap()).unwrap();
                std::fs::write(file, text).unwrap();
            }
            self.run(&work, "git", &["add", "--all"]);
            self.run(
                &work,
                "git",
                &["commit", "--quiet", "--no-gpg-sign", "-m", "plant"],
            );
            let origin = self.dir.join("origin.git");
            self.run(
                &self.dir,
                "git",
                &[
                    "clone",
                    "--quiet",
                    "--bare",
                    work.to_str().unwrap(),
                    origin.to_str().unwrap(),
                ],
            );
            let clone = self.dir.join("clone.git");
            self.run(
                &self.dir,
                "git",
                &[
                    "clone",
                    "--quiet",
                    "--bare",
                    origin.to_str().unwrap(),
                    clone.to_str().unwrap(),
                ],
            );
            self.run(
                &clone,
                "git",
                &[
                    "fetch",
                    "--quiet",
                    "origin",
                    "+refs/heads/*:refs/remotes/origin/*",
                ],
            );
            let checkout = self.dir.join("checkout");
            self.run(
                &clone,
                "git",
                &[
                    "worktree",
                    "add",
                    "--quiet",
                    "--detach",
                    checkout.to_str().unwrap(),
                    "HEAD",
                ],
            );
            (origin, checkout)
        }
    }

    fn files_on(origin: &Path, setup: &Setup, branch: &str) -> String {
        setup.run(origin, "git", &["ls-tree", "-r", "--name-only", branch])
    }

    fn signature_status(origin: &Path, setup: &Setup, branch: &str) -> String {
        let mut env = setup.env.clone();
        let signers = setup.dir.join("allowed_signers");
        let key = std::fs::read_to_string(setup.dir.join("key.pub")).unwrap();
        std::fs::write(&signers, format!("t@example.com {key}")).unwrap();
        env.push(("GIT_CONFIG_COUNT".into(), "1".into()));
        env.push((
            "GIT_CONFIG_KEY_0".into(),
            "gpg.ssh.allowedSignersFile".into(),
        ));
        env.push(("GIT_CONFIG_VALUE_0".into(), signers.display().to_string()));
        run(origin, &env, "git", &["log", "-1", "--format=%G?", branch])
            .unwrap()
            .trim()
            .to_string()
    }

    const PLANTED: &[(&str, &str)] = &[
        ("README.md", "r\n"),
        (".agent/plan.md", "p\n"),
        ("logs/build.log", "l\n"),
        (".pre-commit-config.yaml", HOOKS),
    ];

    fn removals(paths: &[&str]) -> Vec<Edit> {
        paths
            .iter()
            .map(|p| Edit::Remove((*p).to_string()))
            .collect()
    }

    fn cut(edits: &[Edit]) -> Change<'_> {
        Change {
            edits,
            message: "chore: remove leftover files\n\nRefs: #7\n",
            branch: "chore/7-prune-leavings",
        }
    }

    #[test]
    fn the_cut_is_made_signed_and_pushed() {
        let setup = Setup::new("vcs-git", true);
        let (origin, checkout) = setup.origin_and_checkout(PLANTED);
        let remove = removals(&[".agent", "logs/build.log"]);
        let id = commit(&checkout, &setup.env, "main", &cut(&remove)).unwrap();
        push(&checkout, &setup.env, "main", "chore/7-prune-leavings", &id).unwrap();
        assert_eq!(
            files_on(&origin, &setup, "chore/7-prune-leavings"),
            ".pre-commit-config.yaml\nREADME.md\n"
        );
        assert_eq!(
            signature_status(&origin, &setup, "chore/7-prune-leavings"),
            "G"
        );
        assert_eq!(
            files_on(&origin, &setup, "main").lines().count(),
            4,
            "main is untouched"
        );
    }

    #[test]
    fn a_failing_pre_push_hook_stops_the_git_push() {
        let setup = Setup::new("vcs-hook", true);
        let failing: Vec<(&str, &str)> = PLANTED
            .iter()
            .map(|(p, t)| if *p == ".pre-commit-config.yaml" { (*p, "repos:\n  - repo: local\n    hooks:\n      - id: no\n        name: no\n        entry: \"false\"\n        language: system\n        stages: [pre-push]\n        always_run: true\n") } else { (*p, *t) })
            .collect();
        let (origin, checkout) = setup.origin_and_checkout(&failing);
        let remove = removals(&[".agent"]);
        let id = commit(&checkout, &setup.env, "main", &cut(&remove)).unwrap();
        assert!(push(&checkout, &setup.env, "main", "chore/7-prune-leavings", &id).is_err());
        assert!(
            run(
                &origin,
                &setup.env,
                "git",
                &["rev-parse", "--verify", "--quiet", "chore/7-prune-leavings"]
            )
            .is_err(),
            "nothing was pushed"
        );
    }

    #[test]
    fn without_a_signing_key_no_commit_is_made() {
        let setup = Setup::new("vcs-unsigned", false);
        let (_, checkout) = setup.origin_and_checkout(PLANTED);
        let remove = removals(&[".agent"]);
        let error = commit(&checkout, &setup.env, "main", &cut(&remove)).unwrap_err();
        assert!(error.to_string().contains("sign"), "{error}");
    }

    #[test]
    fn an_unsigned_commit_is_found_unsigned() {
        let setup = Setup::new("vcs-signed-check", true);
        let (_, checkout) = setup.origin_and_checkout(PLANTED);
        let unsigned = setup.run(&checkout, "git", &["rev-parse", "HEAD"]);
        assert!(!signed(&checkout, &setup.env, unsigned.trim()).unwrap());
        let remove = removals(&[".agent"]);
        let id = commit(&checkout, &setup.env, "main", &cut(&remove)).unwrap();
        assert!(signed(&checkout, &setup.env, &id).unwrap());
    }

    #[test]
    fn a_rerun_replaces_the_earlier_cut() {
        let setup = Setup::new("vcs-rerun", true);
        let (origin, checkout) = setup.origin_and_checkout(PLANTED);
        let first = removals(&[".agent"]);
        let id = commit(&checkout, &setup.env, "main", &cut(&first)).unwrap();
        push(&checkout, &setup.env, "main", "chore/7-prune-leavings", &id).unwrap();
        // A second run, in a fresh checkout of a refreshed clone, cuts more.
        let clone = setup.dir.join("clone.git");
        setup.run(
            &clone,
            "git",
            &["worktree", "remove", "--force", checkout.to_str().unwrap()],
        );
        setup.run(
            &clone,
            "git",
            &[
                "fetch",
                "--quiet",
                "origin",
                "+refs/heads/*:refs/heads/*",
                "+refs/heads/*:refs/remotes/origin/*",
            ],
        );
        let again = setup.dir.join("again");
        setup.run(
            &clone,
            "git",
            &[
                "worktree",
                "add",
                "--quiet",
                "--detach",
                again.to_str().unwrap(),
                "main",
            ],
        );
        let second = removals(&[".agent", "logs"]);
        let id = commit(&again, &setup.env, "main", &cut(&second)).unwrap();
        push(&again, &setup.env, "main", "chore/7-prune-leavings", &id).unwrap();
        assert_eq!(
            files_on(&origin, &setup, "chore/7-prune-leavings"),
            ".pre-commit-config.yaml\nREADME.md\n"
        );
    }

    #[test]
    fn a_branch_that_moved_since_the_fetch_is_not_replaced() {
        let setup = Setup::new("vcs-moved", true);
        let (origin, checkout) = setup.origin_and_checkout(PLANTED);
        let remove = removals(&[".agent"]);
        let id = commit(&checkout, &setup.env, "main", &cut(&remove)).unwrap();
        // Someone else creates the branch after the cache was fetched.
        setup.run(
            &origin,
            "git",
            &["branch", "chore/7-prune-leavings", "main"],
        );
        assert!(push(&checkout, &setup.env, "main", "chore/7-prune-leavings", &id).is_err());
        assert!(
            files_on(&origin, &setup, "chore/7-prune-leavings").contains(".agent"),
            "their branch is untouched"
        );
    }

    #[test]
    fn edits_can_write_files_as_well_as_remove_them() {
        let setup = Setup::new("vcs-write", true);
        let (origin, checkout) = setup.origin_and_checkout(PLANTED);
        let edits = vec![
            Edit::Write {
                path: "README.md".into(),
                contents: "> noted\n\nr\n".into(),
            },
            Edit::Write {
                path: "docs/new.md".into(),
                contents: "new\n".into(),
            },
            Edit::Remove(".agent".into()),
        ];
        let id = commit(&checkout, &setup.env, "main", &cut(&edits)).unwrap();
        push(&checkout, &setup.env, "main", "chore/7-prune-leavings", &id).unwrap();
        assert_eq!(
            setup.run(
                &origin,
                "git",
                &["show", "chore/7-prune-leavings:README.md"]
            ),
            "> noted\n\nr\n"
        );
        assert_eq!(
            setup.run(
                &origin,
                "git",
                &["show", "chore/7-prune-leavings:docs/new.md"]
            ),
            "new\n"
        );
        assert!(!files_on(&origin, &setup, "chore/7-prune-leavings").contains(".agent"));
    }

    #[test]
    fn tags_are_signed_checked_and_pushed_alone() {
        let setup = Setup::new("vcs-tag", true);
        let (origin, _) = setup.origin_and_checkout(PLANTED);
        let clone = setup.dir.join("clone.git");
        let head = setup.run(&clone, "git", &["rev-parse", "main"]);
        sign_and_push_tag(
            &clone,
            &setup.env,
            "v1.0.0",
            head.trim(),
            "Pressed at v1.0.0",
        )
        .unwrap();
        let mut env = setup.env.clone();
        let signers = setup.dir.join("allowed_signers");
        let key = std::fs::read_to_string(setup.dir.join("key.pub")).unwrap();
        std::fs::write(&signers, format!("t@example.com {key}")).unwrap();
        env.push(("GIT_CONFIG_COUNT".into(), "1".into()));
        env.push((
            "GIT_CONFIG_KEY_0".into(),
            "gpg.ssh.allowedSignersFile".into(),
        ));
        env.push(("GIT_CONFIG_VALUE_0".into(), signers.display().to_string()));
        run(&origin, &env, "git", &["tag", "--verify", "v1.0.0"]).unwrap();
        assert_eq!(
            setup.run(
                &origin,
                "git",
                &["for-each-ref", "--format=%(refname)", "refs/heads"]
            ),
            "refs/heads/main\n",
            "only the tag was pushed"
        );

        let unsigned = Setup::new("vcs-tag-unsigned", false);
        let (origin, _) = unsigned.origin_and_checkout(PLANTED);
        let clone = unsigned.dir.join("clone.git");
        let head = unsigned.run(&clone, "git", &["rev-parse", "main"]);
        assert!(sign_and_push_tag(&clone, &unsigned.env, "v1.0.0", head.trim(), "m").is_err());
        assert!(
            run(
                &origin,
                &unsigned.env,
                "git",
                &["rev-parse", "--verify", "--quiet", "refs/tags/v1.0.0"]
            )
            .is_err(),
            "no tag was pushed"
        );
    }

    #[test]
    fn paths_outside_the_checkout_and_the_default_branch_are_refused() {
        let dir = temp_dir("vcs-refuse");
        for bad in ["../x", "/etc", "", "a/../../b"] {
            let remove = removals(&[bad]);
            assert!(
                matches!(
                    commit(&dir, &[], "main", &cut(&remove)),
                    Err(Error::BadPath { .. })
                ),
                "{bad:?}"
            );
        }
        let remove = removals(&["x"]);
        let main = Change {
            branch: "main",
            ..cut(&remove)
        };
        assert!(commit(&dir, &[], "main", &main).is_err());
        assert!(push(&dir, &[], "main", "main", "abc").is_err());
    }

    #[test]
    fn a_push_needs_pre_commit_and_a_hook_configuration() {
        let setup = Setup::new("vcs-scanned", true);
        assert_eq!(check_push_is_scanned(&setup.dir, &setup.env, true), Ok(()));
        let error = check_push_is_scanned(&setup.dir, &setup.env, false).unwrap_err();
        assert!(
            error.to_string().contains("add a .pre-commit-config.yaml"),
            "{error}"
        );
        // With nothing on PATH, pre-commit isn't installed, whatever the repository has.
        let mut env = setup.env.clone();
        env.push(("PATH".into(), setup.dir.display().to_string()));
        let error = check_push_is_scanned(&setup.dir, &env, true).unwrap_err();
        assert!(error.to_string().contains("install pre-commit"), "{error}");
    }
}
