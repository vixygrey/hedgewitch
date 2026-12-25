//! Gathers the History items records, areas, and the threat model gained since the last
//! release, for the Spec changes section of release notes (decisions/spec-history.md,
//! requirements/history.md).

use std::collections::HashMap;
use std::path::Path;

use pulldown_cmark::HeadingLevel;

use crate::requirements::is_area_path;
use crate::tend::{Error, Kind, blocks, git, is_record_path, list_item_text, run_git};

/// The threat model's path.
const THREAT_MODEL: &str = "docs/threat-model.md";
/// The tags that are releases (HISTORY-1).
const RELEASE_TAGS: &str = "v[0-9]*";

/// The Spec changes section for the change from the base to `HEAD`: the base `since` names, or
/// else the previous release tag (HISTORY-1 to HISTORY-3).
pub fn history(root: &Path, since: Option<&str>) -> Result<String, Error> {
    let base = match since {
        Some(rev) => Some(commit(root, rev)?),
        None => previous_release(root)?,
    };
    let renames = match &base {
        Some(base) => renames(root, base)?,
        None => HashMap::new(),
    };
    let listed = git(root, &["ls-tree", "-r", "-z", "--name-only", "HEAD"])?;
    let mut paths: Vec<(u8, &str)> = listed
        .split('\0')
        .filter_map(|path| kind(path).map(|kind| (kind, path)))
        .collect();
    paths.sort_by(|a, b| (a.0, a.1.as_bytes()).cmp(&(b.0, b.1.as_bytes())));
    let mut now_items = HashMap::new();
    for &(_, path) in &paths {
        now_items.insert(path, items(&git(root, &["show", &format!("HEAD:{path}")])?));
    }
    let renames = match &base {
        Some(base) => {
            let mut renames = renames;
            let unpaired: Vec<(u8, &str)> = paths
                .iter()
                .copied()
                .filter(|(_, path)| !renames.contains_key(*path))
                .collect();
            for (new, old) in by_first_item(root, base, &unpaired, &renames, &now_items)? {
                renames.insert(new, old);
            }
            renames
        }
        None => renames,
    };
    let mut lines = Vec::new();
    for (_, path) in paths {
        let now = &now_items[path];
        let then = match &base {
            Some(base) => {
                let old = renames.get(path).map_or(path, String::as_str);
                match file_at(root, base, old)? {
                    Some(text) => items(&text),
                    None => Vec::new(),
                }
            }
            None => Vec::new(),
        };
        for item in gained(now, &then) {
            lines.push(format!("- {path}: {item}\n"));
        }
    }
    if lines.is_empty() {
        return Ok("Spec changes: none.\n".to_string());
    }
    Ok(format!("Spec changes:\n\n{}", lines.concat()))
}

/// The kind of file `--history` reads at `path`, in the order it prints them: records, then
/// specs, then the threat model (HISTORY-6, HISTORY-11).
fn kind(path: &str) -> Option<u8> {
    if is_record_path(path) {
        Some(0)
    } else if is_area_path(path) {
        Some(1)
    } else if path == THREAT_MODEL {
        Some(2)
    } else {
        None
    }
}

/// Pairs each file in `unpaired` that has no file at its path at the base with the one file of
/// its kind that the base has and `HEAD` doesn't, that no rename claims, and whose first History
/// item matches its own, when each is the other's only match (HISTORY-16).
fn by_first_item(
    root: &Path,
    base: &str,
    unpaired: &[(u8, &str)],
    renames: &HashMap<String, String>,
    now_items: &HashMap<&str, Vec<String>>,
) -> Result<Vec<(String, String)>, Error> {
    let at_head: std::collections::HashSet<&str> = now_items.keys().copied().collect();
    let claimed: std::collections::HashSet<&str> = renames.values().map(String::as_str).collect();
    let listed = git(root, &["ls-tree", "-r", "-z", "--name-only", base])?;
    let mut gone = Vec::new();
    for path in listed.split('\0') {
        let Some(kind) = kind(path) else { continue };
        if at_head.contains(path) || claimed.contains(path) {
            continue;
        }
        let Some(text) = file_at(root, base, path)? else {
            continue;
        };
        if let Some(first) = items(&text).first() {
            gone.push((kind, path.to_string(), compared(first)));
        }
    }
    let mut fresh = Vec::new();
    for &(kind, path) in unpaired {
        if file_at(root, base, path)?.is_some() {
            continue;
        }
        if let Some(first) = now_items[path].first() {
            fresh.push((kind, path, compared(first)));
        }
    }
    let mut pairs = Vec::new();
    for (kind, path, first) in &fresh {
        let matches: Vec<&(u8, String, String)> = gone
            .iter()
            .filter(|(old_kind, _, old_first)| old_kind == kind && old_first == first)
            .collect();
        let [(_, old, _)] = matches.as_slice() else {
            continue;
        };
        let rivals = fresh
            .iter()
            .filter(|(new_kind, _, new_first)| new_kind == kind && new_first == first)
            .count();
        if rivals == 1 {
            pairs.push((path.to_string(), old.clone()));
        }
    }
    Ok(pairs)
}

/// `item` as items are compared: each inline link's target set aside, so `[text](target)` reads
/// as `[text]` (HISTORY-17).
fn compared(item: &str) -> String {
    let mut out = String::with_capacity(item.len());
    let mut rest = item;
    while let Some(at) = rest.find("](") {
        out.push_str(&rest[..=at]);
        let after = &rest[at + 2..];
        let mut depth = 1;
        let mut end = None;
        for (i, c) in after.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        match end {
            Some(i) => rest = &after[i + 1..],
            None => {
                out.push('(');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The commit `rev` names, or an error when it names none (HISTORY-4).
fn commit(root: &Path, rev: &str) -> Result<String, Error> {
    Ok(git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{rev}^{{commit}}"),
        ],
    )?
    .trim()
    .to_string())
}

/// The nearest release tag reachable from `HEAD`'s first parent, or none when there is no such
/// tag or `HEAD` has no parent (HISTORY-1, HISTORY-2).
fn previous_release(root: &Path) -> Result<Option<String>, Error> {
    let parent = run_git(root, &["rev-parse", "--verify", "--quiet", "HEAD^"])?;
    if !parent.status.success() {
        git(root, &["rev-parse", "--verify", "HEAD"])?;
        return Ok(None);
    }
    let args = [
        "describe",
        "--tags",
        "--abbrev=0",
        "--match",
        RELEASE_TAGS,
        "HEAD^",
    ];
    let output = run_git(root, &args)?;
    if output.status.success() {
        let tag = String::from_utf8_lossy(&output.stdout).trim().to_string();
        return commit(root, &format!("refs/tags/{tag}")).map(Some);
    }
    let detail = String::from_utf8_lossy(&output.stderr);
    if detail.contains("No names found")
        || detail.contains("No tags can describe")
        || detail.contains("cannot describe")
    {
        return Ok(None);
    }
    Err(Error::Git {
        args: args.join(" "),
        detail: detail.trim().to_string(),
    })
}

/// Each path at `HEAD` that git's rename detection pairs with another path at the base, and
/// that path (HISTORY-7).
fn renames(root: &Path, base: &str) -> Result<HashMap<String, String>, Error> {
    let listed = git(root, &["diff", "-M", "--name-status", "-z", base, "HEAD"])?;
    let mut fields = listed.split('\0');
    let mut found = HashMap::new();
    while let Some(status) = fields.next() {
        if status.is_empty() {
            break;
        }
        if status.starts_with('R') || status.starts_with('C') {
            let (Some(old), Some(new)) = (fields.next(), fields.next()) else {
                break;
            };
            if status.starts_with('R') {
                found.insert(new.to_string(), old.to_string());
            }
        } else {
            fields.next();
        }
    }
    Ok(found)
}

/// The text of `path` at `commit`, or none when it has no such file.
fn file_at(root: &Path, commit: &str, path: &str) -> Result<Option<String>, Error> {
    let spec = format!("{commit}:{path}");
    let exists = run_git(root, &["cat-file", "-e", &spec])?;
    if !exists.status.success() {
        return Ok(None);
    }
    git(root, &["show", &spec]).map(Some)
}

/// A file's History items: the top-level items of the list under its `## History` heading,
/// without their markers, trimmed, with each run of whitespace read as one space (HISTORY-8).
fn items(text: &str) -> Vec<String> {
    located_items(text)
        .into_iter()
        .map(|(_, item)| item)
        .collect()
}

/// A file's History items as [`items`] reads them, each with its first line's number.
pub(crate) fn located_items(text: &str) -> Vec<(usize, String)> {
    let blocks = blocks(text);
    let Some(at) = blocks.iter().rposition(|block| {
        matches!(&block.kind, Kind::Heading(HeadingLevel::H2, title) if title.trim() == "History")
    }) else {
        return Vec::new();
    };
    match blocks.get(at + 1).map(|block| &block.kind) {
        Some(Kind::List(list)) => list
            .iter()
            .map(|(start, end)| {
                (
                    text[..*start].matches('\n').count() + 1,
                    list_item_text(&text[*start..*end])
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" "),
                )
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The items `now` holds more times than `then` does, compared as [`compared`] reads them, each
/// once per extra time, at the places of its last appearances, as `now` writes them (HISTORY-9,
/// HISTORY-17).
fn gained<'a>(now: &'a [String], then: &[String]) -> Vec<&'a str> {
    let mut before: HashMap<String, usize> = HashMap::new();
    for item in then {
        *before.entry(compared(item)).or_default() += 1;
    }
    let keys: Vec<String> = now.iter().map(|item| compared(item)).collect();
    let mut total: HashMap<&str, usize> = HashMap::new();
    for key in &keys {
        *total.entry(key.as_str()).or_default() += 1;
    }
    let mut seen: HashMap<&str, usize> = HashMap::new();
    let mut found = Vec::new();
    for (item, key) in now.iter().zip(&keys) {
        let count = seen.entry(key.as_str()).or_default();
        *count += 1;
        let extra = total[key.as_str()].saturating_sub(before.get(key).copied().unwrap_or(0));
        if *count > total[key.as_str()] - extra {
            found.push(item.as_str());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::temp_dir;
    use std::process::Command;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static RUNS: AtomicUsize = AtomicUsize::new(0);

    fn git_in(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
            .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    fn repository() -> std::path::PathBuf {
        let dir = temp_dir(&format!("history-{}", RUNS.fetch_add(1, Ordering::SeqCst)));
        git_in(&dir, &["init", "-q", "-b", "main"]);
        dir
    }

    /// Writes `files` and commits them, with `tag` when given.
    fn commit_files(dir: &Path, files: &[(&str, &str)], tag: Option<&str>) {
        for (path, text) in files {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        git_in(dir, &["add", "-A"]);
        git_in(dir, &["commit", "-q", "--allow-empty", "-m", "change"]);
        if let Some(tag) = tag {
            git_in(dir, &["tag", tag]);
        }
    }

    fn record(history: &[&str]) -> String {
        let items: String = history.iter().map(|item| format!("- {item}\n")).collect();
        format!("---\nstatus: accepted\n---\n\n# Store\n\nText.\n\n## History\n\n{items}")
    }

    const STORE: &str = "docs/decisions/store.md";

    #[test]
    fn the_base_is_the_previous_release_tag() {
        let dir = repository();
        commit_files(
            &dir,
            &[(STORE, &record(&["2026-01-01: first (#1)."]))],
            Some("v0.1.0"),
        );
        commit_files(
            &dir,
            &[(
                STORE,
                &record(&["2026-01-01: first (#1).", "2026-02-01: second (#2)."]),
            )],
            Some("vintage"),
        );
        commit_files(
            &dir,
            &[(
                STORE,
                &record(&[
                    "2026-01-01: first (#1).",
                    "2026-02-01: second (#2).",
                    "2026-03-01: third (#3).",
                ]),
            )],
            None,
        );
        let wanted = "Spec changes:\n\n- docs/decisions/store.md: 2026-02-01: second (#2).\n- docs/decisions/store.md: 2026-03-01: third (#3).\n";
        assert_eq!(history(&dir, None).unwrap(), wanted);
        git_in(&dir, &["tag", "v0.2.0"]);
        assert_eq!(
            history(&dir, None).unwrap(),
            wanted,
            "a tagged HEAD finds the tag before it"
        );
    }

    #[test]
    fn a_first_release_prints_every_item() {
        let dir = repository();
        commit_files(
            &dir,
            &[(STORE, &record(&["2026-01-01: first (#1)."]))],
            None,
        );
        assert_eq!(
            history(&dir, None).unwrap(),
            "Spec changes:\n\n- docs/decisions/store.md: 2026-01-01: first (#1).\n"
        );
        commit_files(
            &dir,
            &[(
                STORE,
                &record(&["2026-01-01: first (#1).", "2026-02-01: second (#2)."]),
            )],
            None,
        );
        assert!(
            history(&dir, None).unwrap().contains("first (#1)"),
            "no tag: an empty base"
        );
    }

    #[test]
    fn since_names_the_base() {
        let dir = repository();
        commit_files(
            &dir,
            &[(STORE, &record(&["2026-01-01: first (#1)."]))],
            Some("v0.1.0"),
        );
        commit_files(
            &dir,
            &[(
                STORE,
                &record(&["2026-01-01: first (#1).", "2026-02-01: second (#2)."]),
            )],
            Some("v0.2.0"),
        );
        commit_files(
            &dir,
            &[(
                STORE,
                &record(&[
                    "2026-01-01: first (#1).",
                    "2026-02-01: second (#2).",
                    "2026-03-01: third (#3).",
                ]),
            )],
            None,
        );
        let since = history(&dir, Some("v0.1.0")).unwrap();
        assert!(
            since.contains("second (#2)") && since.contains("third (#3)"),
            "{since}"
        );
        assert!(!history(&dir, None).unwrap().contains("second (#2)"));
    }

    #[test]
    fn a_base_git_cant_read_exits_3() {
        let dir = repository();
        commit_files(
            &dir,
            &[(STORE, &record(&["2026-01-01: first (#1)."]))],
            None,
        );
        assert!(matches!(
            history(&dir, Some("nowhere")),
            Err(Error::Git { .. })
        ));
        let tree = git(&dir, &["rev-parse", "HEAD^{tree}"]).unwrap();
        assert!(matches!(
            history(&dir, Some(tree.trim())),
            Err(Error::Git { .. })
        ));
        let empty = repository();
        assert!(matches!(history(&empty, None), Err(Error::Git { .. })));
    }

    #[test]
    fn records_areas_and_the_threat_model_are_read() {
        let dir = repository();
        commit_files(&dir, &[("README.md", "# Repo\n")], Some("v0.1.0"));
        let item = &["2026-01-01: added (#1)."];
        commit_files(
            &dir,
            &[
                ("docs/threat-model.md", &record(item)),
                ("docs/specs/vault.md", &record(item)),
                ("docs/decisions/store.md", &record(item)),
                ("docs/decisions/README.md", &record(item)),
                ("docs/decisions/_template.md", &record(item)),
                ("docs/decisions/old/store.md", &record(item)),
                ("docs/design.md", &record(item)),
            ],
            None,
        );
        std::fs::write(
            dir.join("docs/decisions/store.md"),
            record(&["2026-01-01: added (#1).", "uncommitted (#9)."]),
        )
        .unwrap();
        assert_eq!(
            history(&dir, None).unwrap(),
            "Spec changes:\n\n- docs/decisions/store.md: 2026-01-01: added (#1).\n\
             - docs/specs/vault.md: 2026-01-01: added (#1).\n\
             - docs/threat-model.md: 2026-01-01: added (#1).\n"
        );
    }

    #[test]
    fn a_renamed_file_keeps_its_history() {
        let dir = repository();
        let text = record(&[
            "2026-01-01: first (#1).",
            "2026-01-02: kept the same long line so rename detection pairs it (#2).",
        ]);
        commit_files(&dir, &[(STORE, &text)], Some("v0.1.0"));
        git_in(&dir, &["mv", STORE, "docs/decisions/vault.md"]);
        commit_files(&dir, &[], None);
        assert_eq!(history(&dir, None).unwrap(), "Spec changes: none.\n");
    }

    #[test]
    fn history_items_are_read_as_written() {
        let text = "# Store\n\n## History\n\n- 2026-01-01:   first,\n  wrapped (#1).\n  - nested\n* 2026-01-02: second (#2).\n\n## History\n\n- last (#3).\n";
        assert_eq!(items(text), ["last (#3)."]);
        assert_eq!(
            items("# Store\n\n## History\n\n- one\n  wrapped  here\n- two\n"),
            ["one wrapped here", "two"]
        );
        assert_eq!(items("# Store\n\nNo history.\n"), Vec::<String>::new());
        assert_eq!(
            items("# Store\n\n## History\n\nProse.\n"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn only_gained_items_are_printed() {
        let s = |items: &[&str]| items.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(gained(&s(&["a", "b", "c"]), &s(&["a", "c"])), ["b"]);
        assert_eq!(
            gained(&s(&["a", "x", "b", "x"]), &s(&["x", "a"])),
            ["b", "x"]
        );
        assert_eq!(
            gained(&s(&["x", "a", "x", "x"]), &s(&["x", "a"])),
            ["x", "x"]
        );
        assert_eq!(gained(&s(&["a"]), &s(&["a", "b"])), Vec::<&str>::new());
        let dir = repository();
        commit_files(
            &dir,
            &[(STORE, &record(&["2026-01-01: first\n  (#1)."]))],
            Some("v0.1.0"),
        );
        commit_files(
            &dir,
            &[(STORE, &record(&["2026-01-01: first (#1)."]))],
            None,
        );
        assert_eq!(
            history(&dir, None).unwrap(),
            "Spec changes: none.\n",
            "a reflowed item isn't gained"
        );
    }

    #[test]
    fn the_output_is_markdown_for_release_notes() {
        let dir = repository();
        commit_files(&dir, &[("README.md", "# Repo\n")], Some("v0.1.0"));
        commit_files(
            &dir,
            &[
                ("docs/threat-model.md", &record(&["t (#4)."])),
                ("docs/specs/b.md", &record(&["b2 (#3).", "b1 (#3)."])),
                ("docs/specs/a.md", &record(&["a (#3)."])),
                ("docs/decisions/z.md", &record(&["z (#2)."])),
                ("docs/decisions/Y.md", &record(&["y (#1)."])),
            ],
            None,
        );
        assert_eq!(
            history(&dir, None).unwrap(),
            "Spec changes:\n\n- docs/decisions/Y.md: y (#1).\n- docs/decisions/z.md: z (#2).\n\
             - docs/specs/a.md: a (#3).\n- docs/specs/b.md: b2 (#3).\n\
             - docs/specs/b.md: b1 (#3).\n- docs/threat-model.md: t (#4).\n"
        );
    }

    #[test]
    fn no_gained_items_says_none() {
        let dir = repository();
        commit_files(
            &dir,
            &[(STORE, &record(&["2026-01-01: first (#1)."]))],
            Some("v0.1.0"),
        );
        commit_files(&dir, &[("src/lib.rs", "")], None);
        assert_eq!(history(&dir, None).unwrap(), "Spec changes: none.\n");
    }

    #[test]
    fn a_rename_git_misses_pairs_by_its_first_item() {
        let dir = repository();
        let old = record(&["2026-01-01: first (#1).", "2026-02-01: second (#2)."]);
        commit_files(
            &dir,
            &[
                ("docs/requirements/areas.md", &old),
                ("docs/decisions/areas.md", &old),
                (
                    "docs/decisions/twin-one.md",
                    &record(&["2026-01-01: twin (#1)."]),
                ),
                (
                    "docs/decisions/twin-two.md",
                    &record(&["2026-01-01: twin (#1)."]),
                ),
            ],
            Some("v0.1.0"),
        );
        git_in(&dir, &["rm", "-q", "-r", "docs"]);
        let new = format!(
            "{}\n{}",
            "Entirely new text, so that git pairs no rename.\n".repeat(40),
            record(&[
                "2026-01-01: first (#1).",
                "2026-02-01: second (#2).",
                "2026-03-01: renamed (#3)."
            ])
        );
        commit_files(
            &dir,
            &[
                ("docs/specs/specs.md", &new),
                (
                    "docs/decisions/twin.md",
                    &format!(
                        "{}\n{}",
                        "Other text, so that git pairs no rename either.\n".repeat(40),
                        record(&["2026-01-01: twin (#1)."])
                    ),
                ),
            ],
            None,
        );
        assert_eq!(
            history(&dir, None).unwrap(),
            "Spec changes:\n\n- docs/decisions/twin.md: 2026-01-01: twin (#1).\n\
             - docs/specs/specs.md: 2026-03-01: renamed (#3).\n",
            "a spec pairs with the spec, not the record, and two matches pair neither"
        );
    }

    #[test]
    fn an_item_whose_link_target_alone_changed_is_not_gained() {
        let dir = repository();
        commit_files(
            &dir,
            &[(
                STORE,
                &record(&["2026-01-01: rules in [walk.md](../requirements/walk.md) (#1)."]),
            )],
            Some("v0.1.0"),
        );
        commit_files(
            &dir,
            &[(
                STORE,
                &record(&[
                    "2026-01-01: rules in [walk.md](../specs/walk.md) (#1).",
                    "2026-02-01: see [walk](../specs/walk.md) (#2).",
                    "2026-02-02: see [the walk](../specs/walk.md) (#3).",
                ]),
            )],
            None,
        );
        assert_eq!(
            history(&dir, None).unwrap(),
            "Spec changes:\n\n- docs/decisions/store.md: 2026-02-01: see [walk](../specs/walk.md) (#2).\n\
             - docs/decisions/store.md: 2026-02-02: see [the walk](../specs/walk.md) (#3).\n"
        );
        assert_eq!(compared("a [b](c(d)) e [f](g"), "a [b] e [f](g");
    }
}
