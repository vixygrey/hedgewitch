//! Making, signing, and pushing a commit in a temporary checkout, with Jujutsu by default
//! and git as the fallback (ADR-0004, ADR-0012).
//!
//! Hedgewitch never handles a key: jj and git sign with whatever the person running it
//! configured. Every commit is checked for a signature before it is pushed, and every push
//! goes through the estate's secret scan: jj's `jj push` alias, or, with git, the
//! repository's pre-push hooks run by pre-commit.

use std::fmt;
use std::path::{Component, Path};
use std::process::Command;

/// The tool that makes the commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// Jujutsu, colocated in the checkout, pushing through the `jj push` alias.
    Jj,
    /// git, pushing after pre-commit runs the repository's pre-push hooks.
    Git,
}

/// Why a commit couldn't be made, signed, or pushed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// Neither jj with its `push` alias, nor git with pre-commit and a
    /// `.pre-commit-config.yaml`, is available, so no push would be scanned for secrets.
    NoScannedPush { jj: String, git: String },
    /// A path to remove that could leave the checkout.
    BadPath { path: String },
    /// A command failed.
    Failed { command: String, detail: String },
    /// The commit isn't signed, so it wasn't pushed.
    Unsigned { commit: String, tool: Tool },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoScannedPush { jj, git } => write!(
                f,
                "Prune pushes only through a secret scan, and none is set up here, so nothing \
                 was changed. With jj: {jj}. With git: {git}."
            ),
            Error::BadPath { path } => write!(
                f,
                "`{path}` isn't a path inside the repository, so prune won't remove it."
            ),
            Error::Failed { command, detail } => write!(f, "`{command}` failed: {detail}"),
            Error::Unsigned { commit, tool } => {
                let how = match tool {
                    Tool::Jj => "configure jj's [signing] backend and key (jj config edit --user)",
                    Tool::Git => "set git's user.signingkey and gpg.format",
                };
                write!(
                    f,
                    "Commit {commit} isn't signed, so it wasn't pushed. To sign, {how}, then \
                     prune again."
                )
            }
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

/// Which tool can make and push a commit here: jj when its `push` alias is configured,
/// otherwise git when pre-commit is installed and the repository has a
/// `.pre-commit-config.yaml`. `dir` is where the probes run, a directory no repository
/// controls.
pub fn choose(dir: &Path, env: &[(String, String)], has_hook_config: bool) -> Result<Tool, Error> {
    let jj = match run(dir, env, "jj", &["config", "get", "aliases.push"]) {
        Ok(_) => return Ok(Tool::Jj),
        Err(Error::Failed { detail, .. }) if detail.contains("No such file") => {
            "install jj, and the estate's `jj push` alias from Hallow's estate.toml".to_string()
        }
        Err(_) => "add the estate's `jj push` alias from Hallow's estate.toml".to_string(),
    };
    let git = match (run(dir, env, "pre-commit", &["--version"]), has_hook_config) {
        (Ok(_), true) => return Ok(Tool::Git),
        (Ok(_), false) => {
            "the repository has no .pre-commit-config.yaml whose pre-push hooks could scan \
             the push"
                .to_string()
        }
        (Err(_), _) => "install pre-commit (https://pre-commit.com)".to_string(),
    };
    Err(Error::NoScannedPush { jj, git })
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
    tool: Tool,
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
    let id = match tool {
        Tool::Jj => {
            let jj = |args: &[&str]| run(checkout, env, "jj", args);
            jj(&["git", "init", "--colocate"])?;
            jj(&["new", &format!("{default}@origin")])?;
            apply(checkout, cut.edits)?;
            jj(&["describe", "--message", cut.message])?;
            // A rerun replaces the branch an earlier run pushed. jj pushes a bookmark only
            // when it tracks the remote one, and tracking must come before moving it, or
            // the two positions conflict.
            let earlier = jj(&[
                "log",
                "--no-graph",
                "--revision",
                &format!(
                    "present(remote_bookmarks(exact:{:?}, exact:\"origin\"))",
                    cut.branch
                ),
                "--template",
                "commit_id",
            ])?;
            if !earlier.trim().is_empty() {
                jj(&["bookmark", "track", &format!("{}@origin", cut.branch)])?;
            }
            jj(&[
                "bookmark",
                "set",
                cut.branch,
                "--revision",
                "@",
                "--allow-backwards",
            ])?;
            jj(&["sign", "--revision", "@"])?;
            jj(&[
                "log",
                "--no-graph",
                "--revision",
                "@",
                "--template",
                "commit_id",
            ])?
        }
        Tool::Git => {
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
            git(&["rev-parse", "HEAD"])?
        }
    };
    let id = id.trim().to_string();
    if !signed(checkout, env, &id)? {
        return Err(Error::Unsigned { commit: id, tool });
    }
    Ok(id)
}

/// Makes `edits` in the checkout's files, for jj to record or git to stage.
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
/// estate's secret scan.
pub fn push(
    tool: Tool,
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
    match tool {
        Tool::Jj => {
            run(checkout, env, "jj", &["push", "--bookmark", branch])?;
        }
        Tool::Git => {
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
                    "--force-with-lease",
                    "origin",
                    &format!("{id}:refs/heads/{branch}"),
                ],
            )?;
        }
    }
    Ok(())
}

/// Makes the annotated tag `tag` on `commit` in the repository at `repo`, signed with the
/// signing setup of the person running Hedgewitch, checks that it carries a signature, and
/// pushes only the tag to `origin`. jj doesn't make tags, so this is git's, either way.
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
            tool: Tool::Git,
        });
    }
    // A tag adds no commits, so there's nothing new for the secret scan to read
    // (ADR-0013).
    git(&["push", "--quiet", "origin", &format!("refs/tags/{tag}")])?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::gh::tests::temp_dir;
    use std::path::PathBuf;

    /// A signing key, and jj and git configured to sign with it (or not), with a `jj push`
    /// alias that pushes without the estate's scan, which needs gitleaks.
    pub(crate) struct Setup {
        pub dir: PathBuf,
        pub env: Vec<(String, String)>,
    }

    impl Setup {
        pub(crate) fn new(name: &str, sign: bool, alias: bool) -> Self {
            let dir = temp_dir(name);
            let key = dir.join("key");
            let status = Command::new("ssh-keygen")
                .args(["-q", "-t", "ed25519", "-N", "", "-C", "test", "-f"])
                .arg(&key)
                .status()
                .unwrap();
            assert!(status.success());
            let pubkey = format!("{}.pub", key.display());
            let mut jj = String::from("[user]\nname = \"T\"\nemail = \"t@example.com\"\n");
            if sign {
                jj.push_str(&format!(
                    "[signing]\nbehavior = \"drop\"\nbackend = \"ssh\"\nkey = \"{pubkey}\"\n"
                ));
            }
            if alias {
                jj.push_str("[aliases]\npush = [\"git\", \"push\"]\n");
            }
            std::fs::write(dir.join("jj.toml"), jj).unwrap();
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
                    "JJ_CONFIG".into(),
                    dir.join("jj.toml").display().to_string(),
                ),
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
        (
            ".pre-commit-config.yaml",
            "repos:\n  - repo: local\n    hooks:\n      - id: ok\n        name: ok\n        entry: \"true\"\n        language: system\n        stages: [pre-push]\n",
        ),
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
    fn jj_makes_signs_and_pushes_the_cut() {
        let setup = Setup::new("vcs-jj", true, true);
        let (origin, checkout) = setup.origin_and_checkout(PLANTED);
        let remove = removals(&[".agent", "logs/build.log"]);
        let id = commit(Tool::Jj, &checkout, &setup.env, "main", &cut(&remove)).unwrap();
        push(
            Tool::Jj,
            &checkout,
            &setup.env,
            "main",
            "chore/7-prune-leavings",
            &id,
        )
        .unwrap();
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
    fn git_makes_signs_runs_the_hooks_and_pushes_the_cut() {
        let setup = Setup::new("vcs-git", true, false);
        let (origin, checkout) = setup.origin_and_checkout(PLANTED);
        let remove = removals(&[".agent"]);
        let id = commit(Tool::Git, &checkout, &setup.env, "main", &cut(&remove)).unwrap();
        push(
            Tool::Git,
            &checkout,
            &setup.env,
            "main",
            "chore/7-prune-leavings",
            &id,
        )
        .unwrap();
        assert_eq!(
            signature_status(&origin, &setup, "chore/7-prune-leavings"),
            "G"
        );
        assert!(!files_on(&origin, &setup, "chore/7-prune-leavings").contains(".agent"));
    }

    #[test]
    fn a_failing_pre_push_hook_stops_the_git_push() {
        let setup = Setup::new("vcs-hook", true, false);
        let failing: Vec<(&str, &str)> = PLANTED
            .iter()
            .map(|(p, t)| if *p == ".pre-commit-config.yaml" { (*p, "repos:\n  - repo: local\n    hooks:\n      - id: no\n        name: no\n        entry: \"false\"\n        language: system\n        stages: [pre-push]\n        always_run: true\n") } else { (*p, *t) })
            .collect();
        let (origin, checkout) = setup.origin_and_checkout(&failing);
        let remove = removals(&[".agent"]);
        let id = commit(Tool::Git, &checkout, &setup.env, "main", &cut(&remove)).unwrap();
        assert!(
            push(
                Tool::Git,
                &checkout,
                &setup.env,
                "main",
                "chore/7-prune-leavings",
                &id
            )
            .is_err()
        );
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
        for tool in [Tool::Jj, Tool::Git] {
            let setup = Setup::new(&format!("vcs-unsigned-{tool:?}"), false, true);
            let (_, checkout) = setup.origin_and_checkout(PLANTED);
            let remove = removals(&[".agent"]);
            let error = commit(tool, &checkout, &setup.env, "main", &cut(&remove)).unwrap_err();
            assert!(
                error.to_string().contains("sign"),
                "{tool:?} says signing failed: {error}"
            );
        }
    }

    #[test]
    fn an_unsigned_commit_is_found_unsigned() {
        let setup = Setup::new("vcs-signed-check", true, false);
        let (_, checkout) = setup.origin_and_checkout(PLANTED);
        let unsigned = setup.run(&checkout, "git", &["rev-parse", "HEAD"]);
        assert!(!signed(&checkout, &setup.env, unsigned.trim()).unwrap());
        let remove = removals(&[".agent"]);
        let id = commit(Tool::Git, &checkout, &setup.env, "main", &cut(&remove)).unwrap();
        assert!(signed(&checkout, &setup.env, &id).unwrap());
    }

    #[test]
    fn a_rerun_replaces_the_earlier_cut() {
        let setup = Setup::new("vcs-rerun", true, true);
        let (origin, checkout) = setup.origin_and_checkout(PLANTED);
        let first = removals(&[".agent"]);
        let id = commit(Tool::Jj, &checkout, &setup.env, "main", &cut(&first)).unwrap();
        push(
            Tool::Jj,
            &checkout,
            &setup.env,
            "main",
            "chore/7-prune-leavings",
            &id,
        )
        .unwrap();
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
        let id = commit(Tool::Jj, &again, &setup.env, "main", &cut(&second)).unwrap();
        push(
            Tool::Jj,
            &again,
            &setup.env,
            "main",
            "chore/7-prune-leavings",
            &id,
        )
        .unwrap();
        assert_eq!(
            files_on(&origin, &setup, "chore/7-prune-leavings"),
            ".pre-commit-config.yaml\nREADME.md\n"
        );
    }

    #[test]
    fn edits_can_write_files_as_well_as_remove_them() {
        for tool in [Tool::Jj, Tool::Git] {
            let setup = Setup::new(&format!("vcs-write-{tool:?}"), true, true);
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
            let id = commit(tool, &checkout, &setup.env, "main", &cut(&edits)).unwrap();
            push(
                tool,
                &checkout,
                &setup.env,
                "main",
                "chore/7-prune-leavings",
                &id,
            )
            .unwrap();
            assert_eq!(
                setup.run(
                    &origin,
                    "git",
                    &["show", "chore/7-prune-leavings:README.md"]
                ),
                "> noted\n\nr\n",
                "{tool:?}"
            );
            assert_eq!(
                setup.run(
                    &origin,
                    "git",
                    &["show", "chore/7-prune-leavings:docs/new.md"]
                ),
                "new\n",
                "{tool:?}"
            );
            assert!(!files_on(&origin, &setup, "chore/7-prune-leavings").contains(".agent"));
        }
    }

    #[test]
    fn tags_are_signed_checked_and_pushed_alone() {
        let setup = Setup::new("vcs-tag", true, false);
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

        let unsigned = Setup::new("vcs-tag-unsigned", false, false);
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
                    commit(Tool::Git, &dir, &[], "main", &cut(&remove)),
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
        assert!(commit(Tool::Git, &dir, &[], "main", &main).is_err());
        assert!(push(Tool::Git, &dir, &[], "main", "main", "abc").is_err());
    }

    #[test]
    fn the_tool_is_jj_with_its_alias_then_git_with_pre_commit() {
        let with_alias = Setup::new("vcs-choose-jj", true, true);
        assert_eq!(
            choose(&with_alias.dir, &with_alias.env, false),
            Ok(Tool::Jj)
        );
        let without = Setup::new("vcs-choose-git", true, false);
        assert_eq!(choose(&without.dir, &without.env, true), Ok(Tool::Git));
        let error = choose(&without.dir, &without.env, false).unwrap_err();
        assert!(matches!(error, Error::NoScannedPush { .. }), "{error:?}");
        assert!(error.to_string().contains("estate.toml"), "{error}");
    }
}
