//! `tend --adopt audited`: drafts what a repository adopting Muniment's audited profile lacks,
//! for a person to finish (decisions/audited-profile-checks.md, requirements/adopt.md).

use std::path::Path;

use crate::audited::{AUDITED, DOCUMENTS};
use crate::requirements::is_area_path;
use crate::tend::{Error, TO_BE_WRITTEN, files, read, split_frontmatter};

/// The steps `--adopt audited` can't take, printed after what it did (ADOPT-6).
pub const STEPS: [&str; 5] = [
    "to do: check dependency licences in CI against the allow-list in Muniment's licence-policy.",
    "to do: build SBOMs in the release workflow, as Muniment's release-evidence sets out.",
    "to do: attest each release's assets in the release workflow, as release-evidence sets out.",
    "to do: attach the release evidence assets to each release: SHA256SUMS, tend.txt, the test \
     reports, the SBOMs, and the traceability matrix.",
    "to do: add a Requirements affected field to the grievance issue form.",
];

/// The line asking for the template's section, when AUDITED-5 would fail (ADOPT-7).
pub const TEMPLATE_STEP: &str = "to do: add `## AI assistance` right after `## Verification` in \
                                 the pull request template, as Muniment's authorship-and-review \
                                 sets out.";

/// Writes each missing document of the audited profile, adds a `type` to each area without one,
/// and returns the lines to print: what it did to each file, then the steps it can't take.
/// It runs no git command that changes the index or history, and overwrites nothing. `today`
/// dates the drafted record.
pub fn adopt(root: &Path, today: &str) -> Result<Vec<String>, Error> {
    let listed = files(root)?;
    let mut lines = Vec::new();
    for path in [AUDITED, DOCUMENTS[1], DOCUMENTS[0], DOCUMENTS[2]] {
        if root.join(path).exists() {
            lines.push(format!("left {path}: it exists"));
            continue;
        }
        write(root, path, &draft(path, today))?;
        lines.push(format!("wrote {path}"));
    }
    for path in listed.iter().filter(|path| is_area_path(path)) {
        let text = read(root, path)?;
        let Some((front, ..)) = split_frontmatter(&text) else {
            lines.push(format!("left {path}: no frontmatter"));
            continue;
        };
        if front
            .lines()
            .any(|line| line.split_once(':').is_some_and(|(key, _)| key == "type"))
        {
            lines.push(format!("left {path}: it exists"));
            continue;
        }
        let end = "---\n".len() + front.len();
        let changed = format!("{}type: {TO_BE_WRITTEN})\n{}", &text[..end], &text[end..]);
        write(root, path, &changed)?;
        lines.push(format!("changed {path}"));
    }
    lines.extend(STEPS.iter().map(ToString::to_string));
    if crate::audited::template_problem(root, &listed)?.is_some() {
        lines.push(TEMPLATE_STEP.to_string());
    }
    Ok(lines)
}

fn write(root: &Path, path: &str, text: &str) -> Result<(), Error> {
    let full = root.join(path);
    if let Some(parent) = full.parent() {
        std::fs::create_dir_all(parent).map_err(|source| Error::Write {
            path: parent.to_path_buf(),
            source,
        })?;
    }
    std::fs::write(&full, text).map_err(|source| Error::Write { path: full, source })
}

/// The draft of one of the profile's documents, with the placeholder in every value and section
/// Muniment's audited-profile, data-inventory, threat-model, and authorship-and-review records
/// require (ADOPT-1).
fn draft(path: &str, today: &str) -> String {
    let w = TO_BE_WRITTEN;
    match path {
        AUDITED => format!(
            "---\nstatus: proposed\narea: {w}: the part of the project this governs)\n\
             scope: repo\nsources: [{w}: the regulations and standards areas answer to)]\n\
             adopted: {w}: the first day releases owe evidence, as YYYY-MM-DD)\n---\n\n\
             # Audited\n\n\
             {w}: the decision paragraph: that this repository follows Muniment's audited profile, \
             why it may face audits, and the cost, in at most three sentences.)\n\n\
             ## Decision\n\n\
             - This repository follows Muniment's [audited profile](https://github.com/vixygrey/muniment/blob/main/docs/decisions/audited-profile.md).\n\
             - {w}: who may audit it, and against which sources.)\n\n\
             ## Options considered\n\n\
             - **The audited profile (chosen):** {w}: why, in one line.)\n\
             - **No profile:** {w}: why not, in one line.)\n\n\
             ## Consequences\n\n\
             - {w}: what the profile costs this repository.)\n\n\
             ## History\n\n\
             - {today}: first recorded ({w}: the approving issue, as #N)).\n"
        ),
        "docs/data-inventory.md" => format!(
            "---\nreviewed: {w}: YYYY-MM-DD, the date every row was last checked against the code)\n---\n\n\
             # Data inventory\n\n\
             What this project reads, stores, or sends, as Muniment's [data-inventory](https://github.com/vixygrey/muniment/blob/main/docs/decisions/data-inventory.md) sets out. \
             A project with no personal data says so in one row, `No personal data`, its other cells `n/a`.\n\n\
             | Data | Held in | Kept for | Read by | Leaves the host | Protected by |\n\
             | :--- | :--- | :--- | :--- | :--- | :--- |\n\
             | {w}: what the data is) | {w}: where it is held) | {w}: how long it is kept) | {w}: who or what can read it) | {w}: whether and where it leaves the host) | {w}: the requirement IDs that protect it, or none) |\n"
        ),
        "docs/threat-model.md" => format!(
            "---\nreviewed: {w}: YYYY-MM-DD, the date it was last reviewed)\n---\n\n\
             # Threat model\n\n\
             The threats to this project and the requirements that counter them, as Muniment's [threat-model](https://github.com/vixygrey/muniment/blob/main/docs/decisions/threat-model.md) sets out.\n\n\
             ## Assets\n\n\
             - {w}: what an attacker wants, and what the project must protect.)\n\n\
             ## Adversaries and trust boundaries\n\n\
             - {w}: who attacks, and where trusted and untrusted input meet.)\n\n\
             ## Threats\n\n\
             | ID | Threat | Type | Countered by | Strength |\n\
             | :--- | :--- | :--- | :--- | :--- |\n\
             | THREAT-1 | {w}: the threat) | {w}: security, privacy, or safety) | {w}: the requirement IDs that counter it, or Accepted: reason; by who; review by YYYY-MM-DD) | {w}: how strong the defence is) |\n\n\
             ## Out of scope\n\n\
             - {w}: the threats this model leaves out, and why.)\n"
        ),
        _ => format!(
            "# AI declaration\n\n\
             How AI tools help make this project, and who answers for what it ships, as Muniment's [authorship-and-review](https://github.com/vixygrey/muniment/blob/main/docs/decisions/authorship-and-review.md) sets out.\n\n\
             ## Tools in use\n\n\
             - {w}: each AI tool used, and for what.)\n\n\
             ## What AI has produced\n\n\
             - {w}: the code, documents, or tests AI tools have written or changed.)\n\n\
             ## Human accountability\n\n\
             - {w}: that the maintainer reviews and merges every change, and that the merge is the approval.)\n\n\
             ## Limits\n\n\
             - {w}: that the maintainer's own changes, with or without AI help, have no second reviewer.)\n"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::temp_dir;
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static RUNS: AtomicUsize = AtomicUsize::new(0);

    const AREA: &str =
        "---\narea: vault\npaths: [src/vault.rs]\nanchored: false\n---\n\n# The vault\n";

    fn git(dir: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn repository(files: &[(&str, &str)]) -> PathBuf {
        let dir = temp_dir(&format!("adopt-{}", RUNS.fetch_add(1, Ordering::SeqCst)));
        git(&dir, &["init", "-q"]);
        for (path, text) in files {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        dir
    }

    fn text(dir: &Path, path: &str) -> String {
        std::fs::read_to_string(dir.join(path)).unwrap()
    }

    #[test]
    fn the_audited_record_starts_proposed() {
        let dir = repository(&[]);
        adopt(&dir, "2026-12-21").unwrap();
        let record = text(&dir, AUDITED);
        assert!(
            record.starts_with("---\nstatus: proposed\narea: "),
            "{record}"
        );
        assert!(
            record.contains(
                "\nadopted: (to be written: the first day releases owe evidence, as YYYY-MM-DD)\n---"
            ),
            "{record}"
        );
        let files = files(&dir).unwrap();
        let profile = crate::audited::profile(&dir, &files, &mut Vec::new()).unwrap();
        assert!(!profile.audited);
        for document in DOCUMENTS {
            assert!(text(&dir, document).contains(TO_BE_WRITTEN), "{document}");
        }
    }

    #[test]
    fn areas_gain_a_type() {
        let typed = AREA
            .replace("anchored: false\n", "type: security\nanchored: false\n")
            .replace("vault", "keys");
        let dir = repository(&[
            ("docs/requirements/vault.md", AREA),
            ("docs/requirements/keys.md", &typed),
            ("docs/requirements/loose.md", "# Loose\n"),
            ("docs/requirements/README.md", "---\nindex: true\n---\n"),
        ]);
        adopt(&dir, "2026-12-21").unwrap();
        assert_eq!(
            text(&dir, "docs/requirements/vault.md"),
            AREA.replace(
                "anchored: false\n",
                "anchored: false\ntype: (to be written)\n"
            )
        );
        assert_eq!(text(&dir, "docs/requirements/keys.md"), typed);
        assert_eq!(text(&dir, "docs/requirements/loose.md"), "# Loose\n");
        assert_eq!(
            text(&dir, "docs/requirements/README.md"),
            "---\nindex: true\n---\n"
        );
    }

    #[test]
    fn nothing_is_overwritten() {
        let mine = "my own words\n";
        let files: Vec<(&str, &str)> = [AUDITED, DOCUMENTS[0], DOCUMENTS[1], DOCUMENTS[2]]
            .into_iter()
            .map(|path| (path, mine))
            .chain([("docs/requirements/vault.md", AREA)])
            .collect();
        let dir = repository(&files);
        adopt(&dir, "2026-12-21").unwrap();
        for (path, _) in &files[..4] {
            assert_eq!(text(&dir, path), mine, "{path}");
        }
        let area = text(&dir, "docs/requirements/vault.md");
        assert_eq!(area.replacen("type: (to be written)\n", "", 1), AREA);
    }

    #[test]
    fn adopt_reports_what_it_did() {
        let template = "## Verification\n\n## AI assistance\n";
        let dir = repository(&[
            (DOCUMENTS[0], "# Threat model\n"),
            ("docs/requirements/vault.md", AREA),
            ("docs/requirements/loose.md", "# Loose\n"),
            (".github/pull_request_template.md", template),
        ]);
        let lines = adopt(&dir, "2026-12-21").unwrap();
        let mut wanted: Vec<String> = [
            "wrote docs/decisions/audited.md",
            "wrote docs/data-inventory.md",
            "left docs/threat-model.md: it exists",
            "wrote AI-DECLARATION.md",
            "left docs/requirements/loose.md: no frontmatter",
            "changed docs/requirements/vault.md",
        ]
        .iter()
        .map(ToString::to_string)
        .collect();
        wanted.extend(STEPS.iter().map(ToString::to_string));
        assert_eq!(lines, wanted);
        let again = adopt(&dir, "2026-12-21").unwrap();
        assert_eq!(
            &again[..6],
            [
                "left docs/decisions/audited.md: it exists",
                "left docs/data-inventory.md: it exists",
                "left docs/threat-model.md: it exists",
                "left AI-DECLARATION.md: it exists",
                "left docs/requirements/loose.md: no frontmatter",
                "left docs/requirements/vault.md: it exists",
            ]
        );
        std::fs::write(
            dir.join(".github/pull_request_template.md"),
            "## Verification\n",
        )
        .unwrap();
        let without = adopt(&dir, "2026-12-21").unwrap();
        assert_eq!(without.last().map(String::as_str), Some(TEMPLATE_STEP));
        assert_eq!(without.len(), 6 + STEPS.len() + 1);
    }

    #[test]
    fn adopt_commits_nothing() {
        let dir = repository(&[("docs/requirements/vault.md", AREA)]);
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-q", "-m", "start"]);
        let head = git(&dir, &["rev-parse", "HEAD"]);
        let staged = git(&dir, &["diff", "--cached", "--name-only"]);
        adopt(&dir, "2026-12-21").unwrap();
        assert_eq!(git(&dir, &["rev-parse", "HEAD"]), head);
        assert_eq!(git(&dir, &["diff", "--cached", "--name-only"]), staged);
        assert_eq!(git(&dir, &["rev-list", "--count", "--all"]), "1\n");
        let status = git(&dir, &["status", "--porcelain"]);
        assert!(status.contains(" M docs/requirements/vault.md"), "{status}");
        assert!(status.contains("?? AI-DECLARATION.md"), "{status}");
    }
}
