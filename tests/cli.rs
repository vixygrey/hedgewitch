//! The command line: help, the version, and `walk` as scripts and people see it.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn hedgewitch(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_hedgewitch"))
        .args(args)
        .output()
        .expect("hedgewitch should run")
}

#[test]
fn version_names_the_crate_version() {
    let output = hedgewitch(&["--version"]);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("hedgewitch {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn help_offers_every_rite() {
    let output = hedgewitch(&["--help"]);
    assert!(output.status.success());
    let help = String::from_utf8_lossy(&output.stdout);
    assert!(help.contains("stale dependencies"), "{help}");
    assert!(help.contains("walk"), "{help}");
    // Unfinished capabilities stay unwired (AGENTS.md): each rite appears only once it works.
    assert!(help.contains("prune"), "{help}");
    assert!(help.contains("press"), "{help}");
    assert!(help.contains("tend"), "{help}");
}

#[test]
fn unknown_rites_are_refused() {
    let output = hedgewitch(&["harvest"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("harvest"));
}

#[test]
fn press_needs_a_version_and_a_reason() {
    let output = hedgewitch(&["press", "garden"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--at") && stderr.contains("--reason"),
        "{stderr}"
    );
}

#[test]
fn press_refuses_a_repository_outside_the_grounds() {
    let grounds = Grounds::new("press-unknown", &["garden"], "", 0);
    let output = Command::new(env!("CARGO_BIN_EXE_hedgewitch"))
        .args([
            "press",
            "elsewhere",
            "--at",
            "1.0.0",
            "--reason",
            "done",
            "--grounds",
        ])
        .arg(grounds.dir.join("grounds.kdl"))
        .env("HEDGEWITCH_CACHE", grounds.dir.join("cache"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.starts_with("hedgewitch press: `elsewhere` isn't in the grounds file"),
        "{stderr}"
    );
}

#[test]
fn prune_cuts_only_leavings_so_far() {
    let output = hedgewitch(&["prune", "garden", "--only", "overgrowth"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("possible values: leavings"), "{stderr}");
}

#[test]
fn prune_refuses_a_repository_outside_the_grounds() {
    let grounds = Grounds::new("prune-unknown", &["garden"], "", 0);
    let output = Command::new(env!("CARGO_BIN_EXE_hedgewitch"))
        .args(["prune", "elsewhere", "--grounds"])
        .arg(grounds.dir.join("grounds.kdl"))
        .env("HEDGEWITCH_CACHE", grounds.dir.join("cache"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.starts_with("hedgewitch prune: `elsewhere` isn't in the grounds file"),
        "{stderr}"
    );
}

/// A directory for one test, with a grounds file naming `repos`, a cache, and a fake `gh`
/// that answers every request with `stderr` and `status`.
struct Grounds {
    dir: PathBuf,
}

impl Grounds {
    fn new(name: &str, repos: &[&str], stderr: &str, status: i32) -> Self {
        let dir =
            std::env::temp_dir().join(format!("hedgewitch-cli-{name}-{}", std::process::id()));
        if dir.exists() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
        let bin = dir.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let mut kdl = String::from("grounds owner=\"o\" {\n");
        for repo in repos {
            kdl.push_str(&format!("    repo \"{repo}\"\n"));
        }
        kdl.push_str("}\n");
        std::fs::write(dir.join("grounds.kdl"), kdl).unwrap();
        // The fake gh is the tracked script testdata/fake-gh, linked so that no test writes
        // an executable (#31).
        std::fs::write(bin.join("stdout"), "").unwrap();
        std::fs::write(bin.join("stderr"), stderr).unwrap();
        std::fs::write(bin.join("status"), status.to_string()).unwrap();
        std::os::unix::fs::symlink(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/fake-gh"),
            bin.join("gh"),
        )
        .unwrap();
        Self { dir }
    }

    fn walk(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        let path = format!(
            "{}:{}",
            self.dir.join("bin").display(),
            std::env::var("PATH").expect("PATH is set")
        );
        Command::new(env!("CARGO_BIN_EXE_hedgewitch"))
            .arg("walk")
            .arg("--grounds")
            .arg(self.dir.join("grounds.kdl"))
            .args(args)
            .env("PATH", path)
            .env("HEDGEWITCH_CACHE", self.dir.join("cache"))
            .env_remove("NO_COLOR")
            .envs(env.iter().copied())
            .output()
            .expect("hedgewitch should run")
    }
}

#[test]
fn walk_json_matches_its_schema_and_unreadable_repositories_exit_1() {
    let grounds = Grounds::new(
        "json",
        &["gone", "also-gone"],
        "gh: Not Found (HTTP 404)",
        1,
    );
    let output = grounds.walk(&["--json"], &[]);
    assert_eq!(
        output.status.code(),
        Some(1),
        "a repository couldn't be read"
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../schema/walk-report-v1.json")).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let errors: Vec<String> = validator
        .iter_errors(&report)
        .map(|e| e.to_string())
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");
    assert_eq!(report["repos"].as_array().unwrap().len(), 2);
    assert!(
        report["repos"][0]["errors"][0]
            .as_str()
            .unwrap()
            .contains("found nothing")
    );
}

#[test]
fn walk_output_that_isnt_a_terminal_has_no_colour() {
    let grounds = Grounds::new("plain", &["gone"], "gh: Not Found (HTTP 404)", 1);
    let output = grounds.walk(&[], &[("COLORTERM", "truecolor")]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        text.starts_with("Walked 1 repository owned by o: 0 findings, 1 error."),
        "{text}"
    );
    assert!(!text.contains('\x1b'), "{text:?}");
}

#[test]
fn walk_stops_when_gh_has_no_credentials() {
    let grounds = Grounds::new(
        "unauthenticated",
        &["garden"],
        "please run:  gh auth login",
        4,
    );
    let output = grounds.walk(&[], &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.starts_with("hedgewitch walk: "), "{stderr}");
    assert!(stderr.contains("gh auth login"), "{stderr}");
}

#[test]
fn walk_stops_when_the_grounds_file_is_missing() {
    let output = hedgewitch(&["walk", "--grounds", "/nonexistent/grounds.kdl"]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("/nonexistent/grounds.kdl"), "{stderr}");
}

/// A git repository for a `tend` test, holding `files`.
fn checkout(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("hedgewitch-cli-tend-{name}-{}", std::process::id()));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    let status = Command::new("git")
        .args(["init", "-q"])
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(status.success());
    for (path, text) in files {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    for (path, text) in [
        ("README.md", STATUS_README),
        ("AGENTS.md", "**Current status: working.**\n"),
    ] {
        if !files.iter().any(|(listed, _)| *listed == path) {
            std::fs::write(dir.join(path), text).unwrap();
        }
    }
    dir
}

/// A README with a status line, so the status check passes.
const STATUS_README: &str = "> **Status: working.**\n";

#[test]
fn tend_exits_0_for_records_in_order_and_1_for_a_broken_rule() {
    let dir = checkout(
        "rules",
        &[
            (
                "docs/decisions/README.md",
                "<!-- tend:topics -->\n<!-- /tend:topics -->\n\n[Muniment's](https://github.com/vixygrey/muniment/tree/main/docs/decisions)\n",
            ),
            (
                "README.md",
                "> **Status: working.**\n\n[Planting](docs/decisions/planting.md)\n",
            ),
        ],
    );
    let path = dir.to_str().unwrap();
    let output = hedgewitch(&["tend", "--index", path]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert_eq!(
        stdout,
        "Wrote the topic table in docs/decisions/README.md.\n\
         README.md:3: the link to docs/decisions/planting.md leads nowhere: there is no \
         docs/decisions/planting.md.\n1 problem in 0 decision records and their links.\n"
    );
    std::fs::write(
        dir.join("README.md"),
        "> **Status: working.**\n\nNo links.\n",
    )
    .unwrap();
    let output = hedgewitch(&["tend", path]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "0 decision records, all in order.\n"
    );
}

#[test]
fn tend_exits_3_when_it_fails_itself_and_2_for_wrong_usage() {
    let dir = std::env::temp_dir().join(format!(
        "hedgewitch-cli-tend-nowhere-{}",
        std::process::id()
    ));
    let output = hedgewitch(&["tend", dir.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.starts_with("hedgewitch tend: `git ls-files"),
        "{stderr}"
    );
    assert_eq!(hedgewitch(&["tend", "--weed"]).status.code(), Some(2));
}

#[test]
fn tend_migrates_only_on_its_own_and_fails_itself_with_nothing_to_migrate() {
    assert_eq!(
        hedgewitch(&["tend", "--migrate", "--index"]).status.code(),
        Some(2)
    );
    let dir = checkout("migrate-nothing", &[("README.md", "# Bare\n")]);
    let output = hedgewitch(&["tend", "--migrate", dir.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.starts_with("hedgewitch tend: there are no numbered records"),
        "{stderr}"
    );
}

#[test]
fn tend_refuses_a_draft_with_options_that_need_the_repository() {
    let path = "docs/decisions/planting.md";
    for args in [
        vec!["tend", "--draft", "-"],
        vec!["tend", "--as", path],
        vec!["tend", "--draft", "-", "--as", path, "--index"],
        vec!["tend", "--draft", "-", "--as", path, "--migrate"],
        vec!["tend", "--draft", "-", "--as", path, "--adopt", "audited"],
        vec!["tend", "--draft", "-", "--as", path, "--base", "main"],
        vec!["tend", "--draft", "-", "--as", path, "--matrix"],
        vec!["tend", "--draft", "-", "--as", path, "--history"],
        vec!["tend", "--draft", "-", "--as", "docs/decisions/README.md"],
        vec!["tend", "--draft", "-", "--as", path, "--tests", "-"],
    ] {
        assert_eq!(hedgewitch(&args).status.code(), Some(2), "{args:?}");
    }
}

#[test]
fn tend_reads_a_draft_from_standard_input() {
    let dir = checkout(
        "draft",
        &[(
            "docs/decisions/README.md",
            "<!-- tend:topics -->\nNo decision records yet.\n<!-- /tend:topics -->\n\n[Muniment's](https://github.com/vixygrey/muniment/tree/main/docs/decisions)\n",
        )],
    );
    let record = "---\nstatus: accepted\narea: process\nscope: repo\n---\n\n# Planting\n\nThe garden is sown in spring, rather than autumn, so the seedlings live. The cost is a later harvest.\n\n## Decision\n\n- Sow after the last frost.\n\n## Options considered\n\n- **Spring:** the seedlings live.\n- **Autumn:** frost takes them.\n\n## Consequences\n\n- A later harvest.\n\n## History\n\n- 2026-12-18: first recorded (#1).\n";
    let args = [
        "tend",
        "--draft",
        "-",
        "--as",
        "docs/decisions/planting.md",
        dir.to_str().unwrap(),
    ];
    let output = hedgewitch_with_stdin(&args, record);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "docs/decisions/planting.md:0: note: checked as a draft; problems in other files are \
         not shown\ndocs/decisions/planting.md:15: exactly one option is marked (chosen); 0 \
         are.\n1 problem in the draft of docs/decisions/planting.md.\n"
    );
    let output = hedgewitch_with_stdin(
        &args,
        &record.replace("**Spring:**", "**Spring (chosen):**"),
    );
    assert_eq!(output.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .ends_with("The draft of docs/decisions/planting.md is in order.\n")
    );
    assert!(!dir.join("docs/decisions/planting.md").exists());
}

/// Runs hedgewitch with `stdin` piped in.
fn hedgewitch_with_stdin(args: &[&str], stdin: &str) -> Output {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_hedgewitch"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("hedgewitch should run");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

const MATRIX_AREA: &str = "---
spec: vault
paths: [src/vault/**]
anchored: false
type: security
sources: [GDPR, ISO 27001]
---

# The vault

## Purpose

The vault keeps secrets.

## Requirements

- **VAULT-1:** The vault MUST refuse short keys ([keys](https://example.com/v/docs/decisions/keys.md)).
  Test: `vault::tests::short_keys_are_refused`, `vault::tests::long_keys_pass`
- **VAULT-2:** The vault MUST log each unlock.
  Type: privacy
  Check: inspection of the unlock log.

## Non-goals

- Sharing secrets.

## Related decisions

- None yet.

## History

- 2026-12-18: first recorded (#1).
";

#[test]
fn tend_prints_a_matrix_in_markdown_or_csv() {
    let dir = checkout("matrix", &[("docs/specs/vault.md", MATRIX_AREA)]);
    let path = dir.to_str().unwrap();
    let output = hedgewitch(&["tend", "--matrix", path]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "| ID | Spec | Type | Source | Rationale | Method | Tests or check |\n\
         | --- | --- | --- | --- | --- | --- | --- |\n\
         | VAULT-1 | vault | security | GDPR, ISO 27001 | https://example.com/v/docs/decisions/keys.md | test | vault::tests::short_keys_are_refused, vault::tests::long_keys_pass |\n\
         | VAULT-2 | vault | privacy | GDPR, ISO 27001 |  | inspection | inspection of the unlock log. |\n"
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "docs/specs/vault.md:19: warning: VAULT-2 links no decision record; link the one \
         that explains it, in its sentences or on a `Why:` line.\n\
         0 decision records and 1 spec, all in order, with 1 warning.\n"
    );
    let output = hedgewitch(&["tend", "--matrix", "--format", "csv", path]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "ID,Spec,Type,Source,Rationale,Method,Tests or check\r\n\
         VAULT-1,vault,security,\"GDPR, ISO 27001\",https://example.com/v/docs/decisions/keys.md,\
         test,\"vault::tests::short_keys_are_refused, vault::tests::long_keys_pass\"\r\n\
         VAULT-2,vault,privacy,\"GDPR, ISO 27001\",,inspection,inspection of the unlock log.\r\n"
    );
    let broken = MATRIX_AREA.replace("anchored: false", "anchored: maybe");
    let dir = checkout("matrix-broken", &[("docs/specs/vault.md", &broken)]);
    let output = hedgewitch(&["tend", "--matrix", dir.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("anchored is \"maybe\""));
}

#[test]
fn tend_refuses_a_format_without_a_matrix_or_off_the_list() {
    for args in [
        &["tend", "--format", "csv"][..],
        &["tend", "--matrix", "--format"],
        &["tend", "--matrix", "--format", "json"],
        &["tend", "--matrix", "--format", "CSV"],
        &["tend", "--matrix", "--format", "md", "--format", "csv"],
    ] {
        assert_eq!(hedgewitch(args).status.code(), Some(2), "{args:?}");
    }
}

#[test]
fn tend_checks_anchored_areas_against_a_test_list_from_stdin_or_a_file() {
    let area = "---
spec: vault
paths: [src/vault/**]
anchored: true
type: security
sources: [GDPR]
---

# The vault

## Purpose

The vault keeps secrets.

## Requirements

- **VAULT-1:** The vault MUST refuse short keys, and stay fast ([keys](https://example.com/v/docs/decisions/keys.md)).
  Test: `vault::tests::short_keys_are_refused`

## Non-goals

- Sharing secrets.

## Related decisions

- None yet.

## History

- 2026-12-18: first recorded (#1).
";
    let dir = checkout("anchored", &[("docs/specs/vault.md", area)]);
    let path = dir.to_str().unwrap();
    let output = hedgewitch(&["tend", path]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&output.stdout).ends_with(
            "1 problem in 0 decision records, 1 spec, and their links, with 1 warning.\n"
        )
    );
    let output = hedgewitch_with_stdin(
        &["tend", "--tests", "-", path],
        "vault::tests::short_keys_are_refused: test\n\n1 test, 0 benchmarks\n",
    );
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "docs/specs/vault.md:17: warning: VAULT-1 says \"fast\" with no number in the \
         same sentence; say how much, so a test can show it.\n\
         0 decision records and 1 spec, all in order, with 1 warning.\n"
    );
    let list = dir.join("tests.txt");
    std::fs::write(&list, "vault::tests::short_keys_are_refused: test\n").unwrap();
    let output = hedgewitch(&["tend", "--tests", list.to_str().unwrap(), path]);
    assert_eq!(output.status.code(), Some(0));
    let missing = dir.join("missing.txt");
    let output = hedgewitch(&["tend", "--tests", missing.to_str().unwrap(), path]);
    assert_eq!(output.status.code(), Some(3));
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .starts_with("hedgewitch tend: couldn't read the test list"),
    );
}

/// Runs git in `dir` without signing, for test commits.
fn git_test(dir: &Path, args: &[&str]) {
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

#[test]
fn tend_history_prints_only_the_spec_changes() {
    let record = |items: &str| {
        format!("---\nstatus: accepted\n---\n\n# Store\n\nText.\n\n## History\n\n{items}")
    };
    let dir = checkout(
        "history",
        &[("docs/decisions/store.md", &record("- first (#1).\n"))],
    );
    git_test(&dir, &["add", "-A"]);
    git_test(&dir, &["commit", "-q", "-m", "first"]);
    git_test(&dir, &["tag", "v0.1.0"]);
    std::fs::write(
        dir.join("docs/decisions/store.md"),
        record("- first (#1).\n- second (#2).\n"),
    )
    .unwrap();
    git_test(&dir, &["commit", "-q", "-am", "second"]);
    let before: Vec<u8> = std::fs::read(dir.join("docs/decisions/store.md")).unwrap();
    let output = hedgewitch(&["tend", "--history", dir.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "Spec changes:\n\n- docs/decisions/store.md: second (#2).\n"
    );
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert_eq!(
        std::fs::read(dir.join("docs/decisions/store.md")).unwrap(),
        before
    );
    assert!(
        !dir.join("docs/decisions/README.md").exists(),
        "no index is written"
    );
    let output = hedgewitch(&[
        "tend",
        "--history",
        "--since",
        "nowhere",
        dir.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(3));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
}

#[test]
fn tend_history_refuses_other_modes() {
    for args in [
        &["tend", "--history", "--index"][..],
        &["tend", "--history", "--migrate"],
        &["tend", "--history", "--matrix"],
        &["tend", "--history", "--tests", "-"],
        &["tend", "--history", "--base", "main"],
        &["tend", "--since", "v0.1.0"],
    ] {
        let output = hedgewitch(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert_eq!(String::from_utf8_lossy(&output.stdout), "", "{args:?}");
    }
}

#[test]
fn tend_notes_requirements_whose_tests_a_change_touches() {
    let area = "---\nspec: vault\npaths: [src/**]\nanchored: false\n---\n\n# Vault\n\n## Purpose\n\nThe vault.\n\n## Requirements\n\n- **VAULT-1:** ¦vault¦ MUST lock 1 time.\n  Test: ¦vault::tests::locks¦\n\n## Non-goals\n\n- None.\n\n## Related decisions\n\n- None yet.\n";
    let dir = checkout(
        "touched",
        &[
            ("docs/specs/vault.md", &area.replace('¦', "`")),
            (
                "src/lib.rs",
                "mod tests {\n    fn locks() {\n        let a = 1;\n    }\n}\n",
            ),
        ],
    );
    git_test(&dir, &["checkout", "-q", "-b", "main"]);
    git_test(&dir, &["add", "-A"]);
    git_test(&dir, &["commit", "-q", "-m", "base"]);
    let path = dir.to_str().unwrap();
    let quiet = hedgewitch(&["tend", "--base", "main", path]);
    std::fs::write(
        dir.join("src/lib.rs"),
        "mod tests {\n    fn locks() {\n        let a = 2;\n    }\n}\n",
    )
    .unwrap();
    git_test(&dir, &["commit", "-q", "-am", "change"]);
    let output = hedgewitch(&["tend", "--base", "main~1", path]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("docs/specs/vault.md:15: note: VAULT-1 cites tests this change touches: vault::tests::locks\n"),
        "{stdout}"
    );
    assert_eq!(output.status.code(), quiet.status.code());
    let summary = stdout.lines().last().unwrap();
    assert!(!summary.contains("note"), "{summary}");
    assert_eq!(
        String::from_utf8_lossy(&quiet.stdout)
            .lines()
            .last()
            .unwrap(),
        summary
    );
    // A trailer's note names its commit in place of a path and line.
    git_test(
        &dir,
        &[
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "tidy\n\nSpec-unchanged: vault, renames nothing",
        ],
    );
    let hash = Command::new("git")
        .arg("-C")
        .arg(&dir)
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .unwrap();
    let hash = String::from_utf8_lossy(&hash.stdout).trim().to_string();
    let output = hedgewitch(&["tend", "--base", "main~1", path]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(&format!(
            "\n{hash}: note: Spec-unchanged: vault, renames nothing\n"
        )),
        "{stdout}"
    );
}

#[test]
fn tend_adopt_drafts_the_audited_documents_then_checks() {
    let dir = checkout("adopt", &[]);
    let path = dir.to_str().unwrap();
    let output = hedgewitch(&["tend", "--adopt", "audited", path]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.starts_with("wrote docs/decisions/audited.md\nwrote docs/data-inventory.md\n"),
        "{stdout}"
    );
    assert!(
        stdout.contains("to do: add a Requirements affected field"),
        "{stdout}"
    );
    assert!(stdout.contains("docs/decisions/audited.md:"), "{stdout}");
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    for document in [
        "docs/decisions/audited.md",
        "docs/data-inventory.md",
        "docs/threat-model.md",
        "AI-DECLARATION.md",
    ] {
        assert!(dir.join(document).exists(), "{document}");
    }
}

#[test]
fn tend_adopt_refuses_an_unknown_profile() {
    let dir = checkout("adopt-unknown", &[]);
    let path = dir.to_str().unwrap();
    for args in [
        &["tend", "--adopt", "strict", path][..],
        &["tend", path, "--adopt"][..],
    ] {
        let output = hedgewitch(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(!dir.join("docs/decisions/audited.md").exists(), "{args:?}");
        assert!(!dir.join("AI-DECLARATION.md").exists(), "{args:?}");
    }
}
