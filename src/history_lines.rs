//! Checks the History of records and areas against Muniment's record-format: a first
//! `first recorded` item, items oldest first, and later items ending with their refs and an
//! old-text link (decisions/history-line-checks.md, requirements/history-lines.md).

use std::path::Path;

use crate::history::located_items;
use crate::tend::{Error, Problem, is_date, read, run_git, split_frontmatter, staged};

/// From this date on, an item after the first ends with its refs and old-text link (LINES-6).
const FORMAT_FROM: &str = "2026-12-22";
/// The link text of an old-text link (LINES-6).
const OLD_TEXT: &str = "; [the old text](";
/// The first item's form, quoted in failures.
const FIRST_FORM: &str = "`YYYY-MM-DD: first recorded (#N).`";

/// Checks the History of each record and area. Every failure is staged, so it is added to
/// `warnings` until v0.5.0 (TEND-15).
pub(crate) fn check(
    root: &Path,
    records: &[String],
    areas: &[String],
    warnings: &mut Vec<Problem>,
) -> Result<(), Error> {
    let origin = crate::tend::origin(root)?.and_then(|url| github_repo(&url));
    for path in records.iter().chain(areas) {
        let text = read(root, path)?;
        let mut found: Vec<(usize, String)> = Vec::new();
        let is_area = areas.contains(path);
        if !is_area
            && let Some((front, _, _)) = split_frontmatter(&text)
            && let Some(offset) = front.lines().position(|line| line.starts_with("date:"))
        {
            found.push((
                offset + 2,
                "frontmatter holds `date`; the first History line dates a record, so drop it."
                    .to_string(),
            ));
        }
        let items = located_items(&text);
        let has_heading = text.lines().any(|line| line.trim_end() == "## History");
        if is_area && (!has_heading || items.is_empty()) {
            found.push((
                1,
                format!("the area has no History; add `## History` with a first item such as {FIRST_FORM}"),
            ));
        }
        let mut previous: Option<&str> = None;
        for (index, (line, item)) in items.iter().enumerate() {
            let Some((date, rest)) = item.split_once(": ").filter(|(date, _)| is_date(date)) else {
                // TEND-6 and IDS-2 fail an undated item.
                continue;
            };
            if let Some(before) = previous
                && date < before
            {
                found.push((
                    *line,
                    format!("this item is dated {date}, before the one above it, {before}; History runs oldest first."),
                ));
            }
            previous = Some(date);
            if index == 0 {
                if !is_first_item(rest) {
                    found.push((
                        *line,
                        format!("the first History item reads `first recorded`, then any `, <text>`, then its refs, as {FIRST_FORM}"),
                    ));
                }
                continue;
            }
            if date < FORMAT_FROM {
                continue;
            }
            match later_link(rest) {
                None => found.push((
                    *line,
                    "an item from 2026-12-22 on ends with its refs and the old text, as \
                     `(#N); [the old text](<link>).`"
                        .to_string(),
                )),
                Some(link) => match commit_link(link) {
                    None => found.push((
                        *line,
                        format!("the old-text link {link:?} isn't https://github.com/<owner>/<repo>/blob/<commit>/<path>, with a 40-digit commit."),
                    )),
                    Some((repo, commit, file)) => {
                        if origin.as_deref().is_some_and(|own| own.eq_ignore_ascii_case(repo))
                            && let Some(message) = local_commit_problem(root, commit, file)?
                        {
                            found.push((*line, message));
                        }
                    }
                },
            }
        }
        for (line, message) in found {
            warnings.push(Problem {
                path: path.clone(),
                line,
                message: staged(message),
            });
        }
    }
    Ok(())
}

/// Whether `message` is one of this module's, for other modules' tests to set aside.
#[cfg(test)]
pub(crate) fn is_history_line_warning(message: &str) -> bool {
    [
        "the area has no History;",
        "the first History item reads",
        "History runs oldest first",
        "an item from 2026-12-22 on",
        "the old-text link",
        "frontmatter holds `date`",
    ]
    .iter()
    .any(|start| message.contains(start))
}

/// `owner/repo` from a GitHub remote URL, over HTTPS or SSH (TEND-3).
fn github_repo(url: &str) -> Option<String> {
    let url = url.trim().trim_end_matches('/');
    let url = url.strip_suffix(".git").unwrap_or(url);
    let rest = url
        .split_once("github.com/")
        .or_else(|| url.split_once("github.com:"))?
        .1;
    let mut parts = rest.split('/');
    let (owner, repo) = (parts.next()?, parts.next()?);
    (parts.next().is_none() && !owner.is_empty() && !repo.is_empty())
        .then(|| format!("{owner}/{repo}"))
}

/// Whether an item, after its date, is `first recorded`, any `, <text>`, then ` (<refs>).`
/// (LINES-4).
fn is_first_item(rest: &str) -> bool {
    let Some(body) = rest.strip_suffix(").") else {
        return false;
    };
    let Some((head, refs)) = last_group(body) else {
        return false;
    };
    (head == "first recorded" || head.starts_with("first recorded,")) && are_refs(refs)
}

/// Splits `text`, which ends inside a parenthesised group whose `)` was cut off, into the text
/// before the group's ` (` and the group's inside.
fn last_group(text: &str) -> Option<(&str, &str)> {
    let mut depth = 0usize;
    for (at, c) in text.char_indices().rev() {
        match c {
            ')' => depth += 1,
            '(' if depth == 0 => {
                let head = text[..at].strip_suffix(' ')?;
                return Some((head, &text[at + 1..]));
            }
            '(' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// Whether `refs` is one or more refs joined by `, ` (LINES-5).
fn are_refs(refs: &str) -> bool {
    !refs.is_empty() && refs.split(", ").all(is_ref)
}

/// Whether `text` is `#N`, `owner/repo#N`, or a link whose text is `#N`, `repo#N`, or
/// `owner/repo#N` (LINES-5).
fn is_ref(text: &str) -> bool {
    if let Some(link) = text.strip_prefix('[')
        && let Some((label, target)) = link.split_once("](")
        && target.ends_with(')')
        && !target.contains(' ')
    {
        return is_issue(label, 2);
    }
    is_issue(text, 2) && (text.starts_with('#') || text.contains('/'))
}

/// Whether `text` is `#N`, `repo#N`, or `owner/repo#N`, with at most `parts` names before `#`,
/// N a positive integer.
fn is_issue(text: &str, parts: usize) -> bool {
    let Some((name, number)) = text.split_once('#') else {
        return false;
    };
    let number_ok = !number.is_empty()
        && number.chars().all(|c| c.is_ascii_digit())
        && number.parse::<u64>().is_ok_and(|n| n > 0);
    let name_ok = name.is_empty()
        || (name.split('/').count() <= parts
            && name.split('/').all(|part| {
                !part.is_empty()
                    && part
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            }));
    number_ok && name_ok
}

/// The old-text link of a later item, after its date: the item ends ` (<refs>); [the old
/// text](<link>).` (LINES-6).
fn later_link(rest: &str) -> Option<&str> {
    let body = rest.strip_suffix(").")?;
    let at = body.rfind(OLD_TEXT)?;
    let link = &body[at + OLD_TEXT.len()..];
    let (_, refs) = last_group(body[..at].strip_suffix(')')?)?;
    (are_refs(refs) && !link.is_empty()).then_some(link)
}

/// `owner/repo`, the commit, and the path of an old-text link, when it is
/// `https://github.com/<owner>/<repo>/blob/<commit>/<path>` (LINES-7).
fn commit_link(link: &str) -> Option<(&str, &str, &str)> {
    if link.contains(['?', '#', ' ']) {
        return None;
    }
    let rest = link.strip_prefix("https://github.com/")?;
    let mut parts = rest.splitn(5, '/');
    let owner = parts.next()?;
    let repo = parts.next()?;
    let blob = parts.next()?;
    let commit = parts.next()?;
    let path = parts.next()?;
    let commit_ok =
        commit.len() == 40 && commit.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'));
    let repo_len = owner.len() + 1 + repo.len();
    (!owner.is_empty() && !repo.is_empty() && blob == "blob" && commit_ok && !path.is_empty())
        .then(|| (&rest[..repo_len], commit, path))
}

/// Why an old-text link into this repository is wrong, when git holds its commit: it must be
/// `HEAD` or an ancestor of it, and hold a file at `path` (LINES-8).
fn local_commit_problem(root: &Path, commit: &str, path: &str) -> Result<Option<String>, Error> {
    let object = format!("{commit}^{{commit}}");
    let held = run_git(root, &["cat-file", "-e", &object])?;
    if !held.status.success() {
        // A commit git doesn't hold, as in a shallow clone, isn't checked.
        return Ok(None);
    }
    let ancestor = run_git(root, &["merge-base", "--is-ancestor", commit, "HEAD"])?;
    match ancestor.status.code() {
        Some(0) => {}
        Some(1) => {
            return Ok(Some(format!(
                "the old-text link's commit {} isn't in this branch's history; link a commit on the default branch.",
                &commit[..12]
            )));
        }
        _ => {
            return Err(Error::Git {
                args: format!("merge-base --is-ancestor {commit} HEAD"),
                detail: String::from_utf8_lossy(&ancestor.stderr).trim().to_string(),
            });
        }
    }
    let spec = format!("{commit}:{path}");
    let kind = run_git(root, &["cat-file", "-t", &spec])?;
    if kind.status.success() && String::from_utf8_lossy(&kind.stdout).trim() == "blob" {
        Ok(None)
    } else {
        Ok(Some(format!(
            "the old-text link's commit {} holds no file at {path}.",
            &commit[..12]
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::temp_dir;
    use std::process::Command;

    const RECORD: &str = "---
status: accepted
area: garden
scope: repo
---

# Planting

The garden is sown in spring, rather than autumn, so the seedlings live. The cost is a later harvest.

## Decision

- Sow in spring.

## Options considered

- **Spring (chosen):** the seedlings live.

## Consequences

- A later harvest.

## History

";

    fn git(dir: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{args:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_string()
    }

    /// A repository whose `origin` is o/garden, holding `files` committed.
    fn repository(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let dir = temp_dir(&format!("history-lines-{name}"));
        git(&dir, &["init", "-q"]);
        git(
            &dir,
            &["remote", "add", "origin", "git@github.com:o/garden.git"],
        );
        for (path, text) in files {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        git(&dir, &["add", "--all"]);
        git(&dir, &["commit", "-q", "-m", "first"]);
        dir
    }

    /// The History-line warnings for `records` and `areas` in `dir`, the staging note cut.
    fn found(dir: &Path, records: &[&str], areas: &[&str]) -> Vec<String> {
        let owned = |list: &[&str]| list.iter().map(|p| p.to_string()).collect::<Vec<_>>();
        let mut warnings = Vec::new();
        check(dir, &owned(records), &owned(areas), &mut warnings).unwrap();
        warnings
            .iter()
            .map(|w| {
                w.to_string()
                    .replace(" This warns until v0.5.0, then fails.", "")
            })
            .collect()
    }

    /// The warnings for one record whose History is `items`, one per line.
    fn record(name: &str, items: &[&str]) -> Vec<String> {
        let history: String = items.iter().map(|item| format!("- {item}\n")).collect();
        let text = format!("{RECORD}{history}");
        let dir = repository(name, &[("docs/decisions/planting.md", &text)]);
        found(&dir, &["docs/decisions/planting.md"], &[])
    }

    #[test]
    fn records_and_areas_are_checked() {
        let area = "# Vault\n\n## History\n\n- 2026-12-18: started (#1).\n";
        let dir = repository(
            "both",
            &[
                (
                    "docs/decisions/planting.md",
                    &format!("{RECORD}- 2026-12-18: begun (#1).\n"),
                ),
                ("docs/requirements/vault.md", area),
            ],
        );
        let found = found(
            &dir,
            &["docs/decisions/planting.md"],
            &["docs/requirements/vault.md"],
        );
        assert_eq!(found.len(), 2, "{found:#?}");
        assert!(found[0].starts_with("docs/decisions/planting.md:25: the first History item"));
        assert!(found[1].starts_with("docs/requirements/vault.md:5: the first History item"));
    }

    #[test]
    fn an_area_needs_a_history() {
        let dir = repository(
            "no-history",
            &[
                (
                    "docs/requirements/none.md",
                    "# None\n\n## Related decisions\n\n- None.\n",
                ),
                ("docs/requirements/empty.md", "# Empty\n\n## History\n"),
            ],
        );
        let found = found(
            &dir,
            &[],
            &["docs/requirements/none.md", "docs/requirements/empty.md"],
        );
        assert_eq!(
            found,
            [
                "docs/requirements/none.md:1: the area has no History; add `## History` with a \
                 first item such as `YYYY-MM-DD: first recorded (#N).`",
                "docs/requirements/empty.md:1: the area has no History; add `## History` with a \
                 first item such as `YYYY-MM-DD: first recorded (#N).`"
            ]
        );
    }

    #[test]
    fn items_run_oldest_first() {
        assert_eq!(
            record(
                "order",
                &[
                    "2026-12-18: first recorded (#1).",
                    "2026-12-18: same day (#2).",
                    "2026-12-10: earlier (#3)."
                ]
            ),
            [
                "docs/decisions/planting.md:27: this item is dated 2026-12-10, before the one above \
              it, 2026-12-18; History runs oldest first."
            ]
        );
    }

    #[test]
    fn the_first_item_is_first_recorded() {
        for good in [
            "2026-12-21: first recorded (#15).",
            "2026-12-21: first recorded, from [requirement-areas](requirement-areas.md) (#15).",
            "2026-12-18: first recorded ([quickening#84](https://github.com/o/quickening/issues/84), #1).",
        ] {
            assert_eq!(
                record("first-good", &[good]),
                Vec::<String>::new(),
                "{good}"
            );
        }
        for bad in [
            "2026-12-21: First recorded (#15).",
            "2026-12-21: first recorded (#100), with more after.",
            "2026-12-21: decided as ADR-0018; [its last text](https://x).",
            "2026-12-21: first recorded.",
            "2026-12-21: first recordedly (#1).",
        ] {
            let found = record("first-bad", &[bad]);
            assert_eq!(found.len(), 1, "{bad}: {found:#?}");
            assert!(found[0].contains("the first History item reads"), "{bad}");
        }
    }

    #[test]
    fn refs_are_read_as_written() {
        for good in [
            "#1",
            "o/r#2",
            "#1, o/r#22",
            "[r#3](https://x)",
            "[o/r#4](https://x)",
        ] {
            assert!(are_refs(good), "{good}");
        }
        for bad in [
            "",
            "#0",
            "#",
            "r#3",
            "#1,#2",
            "[x](https://x)",
            "#1a",
            "o/r/s#1",
        ] {
            assert!(!are_refs(bad), "{bad}");
        }
    }

    #[test]
    fn later_items_end_with_the_old_text() {
        let link =
            "https://github.com/other/repo/blob/0123456789abcdef0123456789abcdef01234567/docs/a.md";
        assert_eq!(
            record(
                "later",
                &[
                    "2026-12-18: first recorded (#1).",
                    "2026-12-19: an older line, as written.",
                    &format!("2026-12-22: changed, because why (#2); [the old text]({link})."),
                    "2026-12-23: changed, with no link (#3).",
                    &format!("2026-12-23: changed; [its last text]({link})."),
                ]
            ),
            [
                "docs/decisions/planting.md:28: an item from 2026-12-22 on ends with its refs and \
                 the old text, as `(#N); [the old text](<link>).`",
                "docs/decisions/planting.md:29: an item from 2026-12-22 on ends with its refs and \
                 the old text, as `(#N); [the old text](<link>).`"
            ]
        );
    }

    #[test]
    fn old_text_links_name_a_commit() {
        assert!(
            commit_link(
                "https://github.com/o/r/blob/0123456789abcdef0123456789abcdef01234567/a/b.md"
            )
            .is_some()
        );
        for bad in [
            "https://github.com/o/r/blob/main/a.md",
            "https://github.com/o/r/tree/0123456789abcdef0123456789abcdef01234567/a.md",
            "https://github.com/o/r/blob/0123456789ABCDEF0123456789abcdef01234567/a.md",
            "https://github.com/o/r/blob/0123456789abcdef0123456789abcdef01234567/a.md#L1",
            "https://github.com/o/r/blob/0123456789abcdef0123456789abcdef01234567/",
            "http://github.com/o/r/blob/0123456789abcdef0123456789abcdef01234567/a.md",
        ] {
            assert!(commit_link(bad).is_none(), "{bad}");
        }
        let found = record(
            "short-link",
            &[
                "2026-12-18: first recorded (#1).",
                "2026-12-22: changed, because why (#2); [the old text](https://github.com/o/r/blob/main/a.md).",
            ],
        );
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(found[0].contains("isn't https://github.com/<owner>/<repo>/blob/<commit>/<path>"));
    }

    #[test]
    fn old_text_commits_are_checked_when_git_has_them() {
        let first = format!("{RECORD}- 2026-12-18: first recorded (#1).\n");
        let dir = repository("commits", &[("docs/decisions/planting.md", &first)]);
        let held = git(&dir, &["rev-parse", "HEAD"]);
        let missing = "0123456789abcdef0123456789abcdef01234567";
        let line = |owner: &str, commit: &str, path: &str| {
            format!(
                "- 2026-12-22: changed, because why (#2); [the old text](https://github.com/{owner}/blob/{commit}/{path}).\n"
            )
        };
        let text = format!(
            "{first}{}{}{}{}",
            line("o/garden", &held, "docs/decisions/planting.md"),
            line("O/Garden", &held, "docs/decisions/gone.md"),
            line("o/garden", missing, "docs/decisions/planting.md"),
            line("other/repo", &held, "docs/decisions/gone.md"),
        );
        std::fs::write(dir.join("docs/decisions/planting.md"), text).unwrap();
        // A commit off this branch's history fails too.
        git(&dir, &["checkout", "-q", "-b", "side"]);
        git(&dir, &["commit", "-q", "--allow-empty", "-m", "side"]);
        let side = git(&dir, &["rev-parse", "HEAD"]);
        git(&dir, &["checkout", "-q", "-"]);
        let text = format!(
            "{}{}",
            std::fs::read_to_string(dir.join("docs/decisions/planting.md")).unwrap(),
            line("o/garden", &side, "docs/decisions/planting.md")
        );
        std::fs::write(dir.join("docs/decisions/planting.md"), text).unwrap();
        let found = found(&dir, &["docs/decisions/planting.md"], &[]);
        assert_eq!(found.len(), 2, "{found:#?}");
        assert!(found[0].starts_with("docs/decisions/planting.md:27: the old-text link's commit"));
        assert!(found[0].ends_with("holds no file at docs/decisions/gone.md."));
        assert!(found[1].starts_with("docs/decisions/planting.md:30: the old-text link's commit"));
        assert!(found[1].contains("isn't in this branch's history"));
    }

    #[test]
    fn a_date_in_frontmatter_is_staged() {
        let text = format!(
            "{}- 2026-12-18: first recorded (#1).\n",
            RECORD.replace("status: accepted\n", "status: accepted\ndate: whenever\n")
        );
        let dir = repository("dated", &[("docs/decisions/planting.md", &text)]);
        let mut warnings = Vec::new();
        check(
            &dir,
            &["docs/decisions/planting.md".to_string()],
            &[],
            &mut warnings,
        )
        .unwrap();
        assert_eq!(warnings.len(), 1, "{warnings:#?}");
        assert_eq!(
            warnings[0].to_string(),
            "docs/decisions/planting.md:3: frontmatter holds `date`; the first History line dates \
             a record, so drop it. This warns until v0.5.0, then fails."
        );
        // An area's frontmatter isn't read for it.
        let area = "---\ndate: x\n---\n\n# A\n\n## History\n\n- 2026-12-18: first recorded (#1).\n";
        let dir = repository("dated-area", &[("docs/requirements/a.md", area)]);
        assert_eq!(
            found(&dir, &[], &["docs/requirements/a.md"]),
            Vec::<String>::new()
        );
    }
}
