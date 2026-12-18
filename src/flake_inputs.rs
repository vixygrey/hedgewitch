//! Stale flake inputs (#36): the inputs a committed `flake.lock` pins to revisions older
//! than the grounds file allows (decisions/stale-flake-inputs.md). Nothing is evaluated, and Nix isn't needed.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use crate::cache::{self, Cache};
use crate::dates;
use crate::grounds::Overgrowth;
use crate::report::Finding;

/// One input the flake names directly, as its lockfile pins it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub name: String,
    /// Where it is locked to, such as `github:NixOS/nixpkgs`.
    pub source: String,
    pub revision: Option<String>,
    /// Seconds since 1970 of the locked revision.
    pub last_modified: u64,
}

#[derive(Deserialize)]
struct Lock {
    nodes: BTreeMap<String, Node>,
    root: String,
}

#[derive(Deserialize)]
struct Node {
    #[serde(default)]
    inputs: BTreeMap<String, InputRef>,
    locked: Option<Locked>,
}

/// An input is a node's name, or the path of input names it follows, which isn't judged
/// on its own (decisions/stale-flake-inputs.md), so its contents aren't read.
#[derive(Deserialize)]
#[serde(untagged)]
enum InputRef {
    Node(String),
    Follows(serde::de::IgnoredAny),
}

#[derive(Deserialize)]
struct Locked {
    #[serde(rename = "type")]
    kind: String,
    #[serde(rename = "lastModified")]
    last_modified: Option<u64>,
    rev: Option<String>,
    owner: Option<String>,
    repo: Option<String>,
    url: Option<String>,
}

/// The inputs `text`, a `flake.lock`, pins directly with a time. Inputs that follow
/// another, and inputs with no `lastModified` such as local paths, are left out.
pub fn inputs(text: &str) -> Result<Vec<Input>, String> {
    let lock: Lock = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let root = lock
        .nodes
        .get(&lock.root)
        .ok_or_else(|| format!("its root node `{}` is missing", lock.root))?;
    let mut found = Vec::new();
    for (name, reference) in &root.inputs {
        let InputRef::Node(key) = reference else {
            continue;
        };
        let node = lock
            .nodes
            .get(key)
            .ok_or_else(|| format!("input `{name}` names a missing node `{key}`"))?;
        let Some(locked) = &node.locked else {
            continue;
        };
        let Some(last_modified) = locked.last_modified else {
            continue;
        };
        let source = match (&locked.owner, &locked.repo, &locked.url) {
            (Some(owner), Some(repo), _) => format!("{}:{owner}/{repo}", locked.kind),
            (_, _, Some(url)) => format!("{}:{url}", locked.kind),
            _ => locked.kind.clone(),
        };
        found.push(Input {
            name: name.clone(),
            source,
            revision: locked.rev.clone(),
            last_modified,
        });
    }
    Ok(found)
}

/// The stale inputs of every committed `flake.lock` in the clone at `clone`, whose default
/// branch has `files`, judged at `now` (seconds since 1970), and notes on flakes with no
/// lockfile.
pub fn check(
    cache: &Cache,
    clone: &Path,
    files: &[String],
    settings: &Overgrowth,
    now: u64,
) -> Result<(Vec<Finding>, Vec<String>), cache::Error> {
    let mut findings = Vec::new();
    let mut notes = Vec::new();
    let mut unlocked = Vec::new();
    for file in files {
        let Some(dir) = file
            .strip_suffix("flake.nix")
            .filter(|d| d.is_empty() || d.ends_with('/'))
        else {
            continue;
        };
        let lockfile = format!("{dir}flake.lock");
        if !files.contains(&lockfile) {
            unlocked.push(file.as_str());
            continue;
        }
        let project = if dir.is_empty() {
            "."
        } else {
            dir.trim_end_matches('/')
        };
        let Some(text) = cache.read(clone, "HEAD", &lockfile)? else {
            continue;
        };
        let inputs = match inputs(&text) {
            Ok(inputs) => inputs,
            Err(problem) => {
                notes.push(format!(
                    "Overgrowth: {lockfile} couldn't be read as a flake lockfile ({problem}), \
                     so its inputs weren't checked."
                ));
                continue;
            }
        };
        let limit = u64::from(settings.stale_input_days) * 86_400;
        for input in inputs {
            let age = now.saturating_sub(input.last_modified);
            if age > limit {
                findings.push(Finding::StaleInput {
                    project: project.to_string(),
                    input: input.name,
                    source: input.source,
                    revision: input.revision.map(|r| r.chars().take(12).collect()),
                    date: dates::date(input.last_modified),
                    age_days: age / 86_400,
                });
            }
        }
    }
    if !unlocked.is_empty() {
        notes.push(format!(
            "Overgrowth: not checked, with no flake.lock to pin their inputs: {}.",
            unlocked.join(", ")
        ));
    }
    Ok((findings, notes))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCK: &str = r#"{
      "nodes": {
        "home-manager": {
          "inputs": { "nixpkgs": ["nixpkgs"] },
          "locked": { "lastModified": 1790000000, "owner": "nix-community", "repo": "home-manager", "rev": "3be7d9f0aaaabbbbccccdddd", "type": "github" }
        },
        "nixpkgs": {
          "locked": { "lastModified": 1780000000, "owner": "NixOS", "repo": "nixpkgs", "rev": "ff8c1669a92f2e940794", "type": "github" }
        },
        "site": { "locked": { "path": "./nix/site", "type": "path" } },
        "tool": {
          "locked": { "lastModified": 1797000000, "type": "git", "url": "https://example.com/tool.git", "rev": "abc" }
        },
        "root": {
          "inputs": { "home-manager": "home-manager", "nixpkgs": "nixpkgs", "site": "site", "tool": "tool", "pinned": ["nixpkgs"] }
        }
      },
      "root": "root",
      "version": 7
    }"#;

    #[test]
    fn direct_inputs_with_times_are_read() {
        let names: Vec<(String, String)> = inputs(LOCK)
            .unwrap()
            .into_iter()
            .map(|i| (i.name, i.source))
            .collect();
        assert_eq!(
            names,
            [
                (
                    "home-manager".into(),
                    "github:nix-community/home-manager".into()
                ),
                ("nixpkgs".into(), "github:NixOS/nixpkgs".into()),
                ("tool".into(), "git:https://example.com/tool.git".into()),
            ],
            "the path input has no time, and `pinned` follows nixpkgs"
        );
        assert!(inputs("{}").is_err());
        assert!(
            inputs(r#"{"nodes":{},"root":"root"}"#)
                .unwrap_err()
                .contains("root node")
        );
    }

    #[test]
    fn inputs_older_than_the_limit_are_stale() {
        let dir = crate::gh::tests::temp_dir("flake-inputs");
        let work = dir.join("work");
        std::fs::create_dir_all(work.join("nix")).unwrap();
        std::fs::write(work.join("flake.nix"), "{}\n").unwrap();
        std::fs::write(work.join("flake.lock"), LOCK).unwrap();
        std::fs::write(work.join("nix/flake.nix"), "{}\n").unwrap();
        let git = |args: &[&str]| {
            let status = std::process::Command::new("git")
                .current_dir(&work)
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
            assert!(status.success());
        };
        git(&["init", "--quiet", "--initial-branch=main"]);
        git(&["add", "--all"]);
        git(&["commit", "--quiet", "-m", "plant"]);
        let origin = dir.join("remotes/o/flakes.git");
        let status = std::process::Command::new("git")
            .args(["clone", "--quiet", "--bare"])
            .arg(&work)
            .arg(&origin)
            .status()
            .unwrap();
        assert!(status.success());
        let cache = Cache::with_remote(
            dir.join("cache"),
            crate::gh::Gh::default(),
            format!("file://{}", dir.join("remotes").display()),
        );
        let clone = cache.clone_or_fetch("o", "flakes").unwrap();
        let files = cache::files(&clone).unwrap();
        // 1_797_000_000 is 2026-12-11; nixpkgs is 197 days older, home-manager 81.
        let (findings, notes) = check(
            &cache,
            &clone,
            &files,
            &Overgrowth::default(),
            1_797_000_000,
        )
        .unwrap();
        assert_eq!(
            findings,
            [Finding::StaleInput {
                project: ".".into(),
                input: "nixpkgs".into(),
                source: "github:NixOS/nixpkgs".into(),
                revision: Some("ff8c1669a92f".into()),
                date: "2026-05-28".into(),
                age_days: 196,
            }]
        );
        assert_eq!(
            notes,
            ["Overgrowth: not checked, with no flake.lock to pin their inputs: nix/flake.nix."]
        );
        let strict = Overgrowth {
            stale_input_days: 30,
        };
        let (findings, _) = check(&cache, &clone, &files, &strict, 1_797_000_000).unwrap();
        assert_eq!(findings.len(), 2, "home-manager is stale at 30 days");
    }
}
