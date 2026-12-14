//! The command line before any rite is wired in (#1).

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
fn help_describes_hedgewitch_and_offers_no_unfinished_rite() {
    let output = hedgewitch(&["--help"]);
    assert!(output.status.success());
    let help = String::from_utf8_lossy(&output.stdout);
    assert!(help.contains("stale dependencies"), "{help}");
    // Unfinished capabilities stay unwired (AGENTS.md): each rite appears only once it works.
    for rite in ["walk", "prune", "press"] {
        assert!(
            !help.contains(rite),
            "`{rite}` is offered before it works: {help}"
        );
    }
}

#[test]
fn unknown_arguments_are_refused() {
    let output = hedgewitch(&["walk"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("walk"));
}
