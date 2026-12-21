//! Warns where a document Muniment lists is under a near name in the wrong place, and on a
//! `tasks.md` (decisions/document-placement.md, requirements/placement.md).

use std::collections::BTreeSet;
use std::path::Path;

use crate::tend::{Error, Problem, git};

/// Each listed document's near name, and the locations it belongs at; a location ending in
/// `/` is a directory (PLACE-2).
pub const DOCUMENTS: [(&str, &[&str]); 9] = [
    ("vision", &["docs/vision.md"]),
    ("overview", &["docs/overview.md"]),
    ("design", &["docs/design.md", "docs/design/"]),
    ("format", &["docs/formats/"]),
    ("glossary", &["docs/glossary.md"]),
    ("threat-model", &["docs/threat-model.md"]),
    ("runbook", &["docs/runbooks/"]),
    ("data-inventory", &["docs/data-inventory.md"]),
    ("ai-declaration", &["AI-DECLARATION.md"]),
];

/// The directories whose entries are checked for near names (PLACE-4): the root, `docs/`, and
/// `specs/`.
const SEARCHED: [&str; 3] = ["", "docs", "specs"];

/// Adds a warning for each listed document out of place, each format page outside
/// `docs/formats/`, and each `tasks.md`. These only ever warn (PLACE-7).
pub(crate) fn check(root: &Path, warnings: &mut Vec<Problem>) -> Result<(), Error> {
    let listed = git(root, &["ls-files", "-z"])?;
    let files: Vec<&str> = listed.split('\0').filter(|path| !path.is_empty()).collect();
    warnings.extend(findings(&files));
    Ok(())
}

/// The warnings for the paths git lists.
fn findings(files: &[&str]) -> Vec<Problem> {
    let mut entries: BTreeSet<(String, bool)> = BTreeSet::new();
    for file in files {
        entries.insert(((*file).to_string(), false));
        let mut path = *file;
        while let Some((parent, _)) = path.rsplit_once('/') {
            entries.insert((parent.to_string(), true));
            path = parent;
        }
    }
    let mut found = Vec::new();
    let warn = |found: &mut Vec<Problem>, path: &str, message: String| {
        found.push(Problem {
            path: path.to_string(),
            line: 1,
            message,
        });
    };
    for (path, is_dir) in &entries {
        let (parent, last) = path.rsplit_once('/').unwrap_or(("", path));
        if SEARCHED.contains(&parent) {
            let shown = if *is_dir {
                format!("{path}/")
            } else {
                path.clone()
            };
            let near = near_name(last);
            if let Some((name, locations)) = DOCUMENTS.iter().find(|(name, _)| *name == near)
                && !locations.contains(&shown.as_str())
            {
                let article = if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
                    "an"
                } else {
                    "a"
                };
                warn(
                    &mut found,
                    &shown,
                    format!(
                        "{article} {name} document belongs at {}.",
                        locations.join(" or ")
                    ),
                );
            }
        }
        if *is_dir {
            continue;
        }
        if parent == "docs"
            && let Some(name) = last.strip_suffix("-format.md")
            && !name.is_empty()
        {
            warn(
                &mut found,
                path,
                format!("a format page belongs at docs/formats/{name}.md."),
            );
        }
        if last == "tasks.md" {
            warn(
                &mut found,
                path,
                "work lives in issues and milestones, not in a tasks file.".to_string(),
            );
        }
    }
    found
}

/// A path's near name, from its last part (PLACE-3).
fn near_name(last: &str) -> String {
    let mut name: String = last
        .chars()
        .map(|c| match c {
            '_' | ' ' => '-',
            c => c.to_ascii_lowercase(),
        })
        .collect();
    if let Some(dot) = name.rfind('.')
        && dot > 0
    {
        name.truncate(dot);
    }
    if name.ends_with('s') {
        name.pop();
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::temp_dir;
    use crate::requirements::Inputs;
    use std::process::Command;

    fn strings(files: &[&str]) -> Vec<String> {
        findings(files).iter().map(ToString::to_string).collect()
    }

    fn git_in(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    /// A git repository holding `tracked`, added to the index, and `untracked`, not.
    fn repository(name: &str, tracked: &[&str], untracked: &[&str]) -> std::path::PathBuf {
        let dir = temp_dir(&format!("placement-{name}"));
        git_in(&dir, &["init", "-q"]);
        for path in tracked.iter().chain(untracked) {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "> **Status: working.**\n").unwrap();
        }
        for path in tracked {
            git_in(&dir, &["add", path]);
        }
        dir
    }

    #[test]
    fn only_paths_git_lists_are_considered() {
        let dir = repository(
            "listed",
            &["specs/design.md"],
            &["tasks.md", "docs/Vision.md"],
        );
        let mut warnings = Vec::new();
        check(&dir, &mut warnings).unwrap();
        assert_eq!(
            warnings.iter().map(ToString::to_string).collect::<Vec<_>>(),
            ["specs/design.md:1: a design document belongs at docs/design.md or docs/design/."]
        );
    }

    #[test]
    fn documents_at_their_locations_pass() {
        let files = [
            "docs/vision.md",
            "docs/overview.md",
            "docs/design.md",
            "docs/design/store.md",
            "docs/formats/vault.md",
            "docs/glossary.md",
            "docs/threat-model.md",
            "docs/runbooks/restore.md",
            "docs/data-inventory.md",
            "AI-DECLARATION.md",
            "docs/decisions/design.md",
            "src/design.rs",
            "docs/formats/vectors/vault/manifest.json",
        ];
        assert_eq!(strings(&files), Vec::<String>::new());
    }

    #[test]
    fn near_names_ignore_case_separators_extensions_and_plurals() {
        for (last, near) in [
            ("Threat_Models.md", "threat-model"),
            ("threat models", "threat-model"),
            ("DESIGN", "design"),
            ("designs.txt", "design"),
            (".vision", ".vision"),
            ("glossary.tar.gz", "glossary.tar"),
            ("runbookss.md", "runbooks"),
            ("AI-DECLARATION.md", "ai-declaration"),
        ] {
            assert_eq!(near_name(last), near, "{last}");
        }
    }

    #[test]
    fn listed_documents_elsewhere_are_named_where_they_belong() {
        let files = [
            "specs/design.md",
            "VISION.md",
            "docs/Threat_Models.md",
            "docs/format/vault.md",
            "docs/runbook.md",
            "docs/ai-declaration.md",
            "specs/glossary/terms.md",
            "docs/DESIGN.md",
            "src/vision.md",
            "docs/notes/glossary.md",
        ];
        assert_eq!(
            strings(&files),
            [
                "VISION.md:1: a vision document belongs at docs/vision.md.",
                "docs/DESIGN.md:1: a design document belongs at docs/design.md or docs/design/.",
                "docs/Threat_Models.md:1: a threat-model document belongs at docs/threat-model.md.",
                "docs/ai-declaration.md:1: an ai-declaration document belongs at AI-DECLARATION.md.",
                "docs/format/:1: a format document belongs at docs/formats/.",
                "docs/runbook.md:1: a runbook document belongs at docs/runbooks/.",
                "specs/design.md:1: a design document belongs at docs/design.md or docs/design/.",
                "specs/glossary/:1: a glossary document belongs at docs/glossary.md.",
            ]
        );
    }

    #[test]
    fn format_pages_belong_in_docs_formats() {
        assert_eq!(
            strings(&[
                "docs/vault-format.md",
                "docs/-format.md",
                "docs/vault-format.txt",
                "specs/vault-format.md",
                "docs/Vault-Format.md"
            ]),
            ["docs/vault-format.md:1: a format page belongs at docs/formats/vault.md."]
        );
    }

    #[test]
    fn a_tasks_file_warns() {
        assert_eq!(
            strings(&[
                "tasks.md",
                "docs/plan/tasks.md",
                "TASKS.md",
                "tasks.txt",
                "subtasks.md"
            ]),
            [
                "docs/plan/tasks.md:1: work lives in issues and milestones, not in a tasks file.",
                "tasks.md:1: work lives in issues and milestones, not in a tasks file.",
            ]
        );
    }

    #[test]
    fn placement_only_warns() {
        let dir = repository(
            "only-warns",
            &["README.md", "AGENTS.md", "tasks.md", "specs/design.md"],
            &[],
        );
        std::fs::write(dir.join("AGENTS.md"), "**Current status: working.**\n").unwrap();
        let outcome = crate::tend::check(&dir, &Inputs::default()).unwrap();
        assert_eq!(outcome.problems, []);
        assert_eq!(outcome.warnings.len(), 2, "{:#?}", outcome.warnings);
    }
}
