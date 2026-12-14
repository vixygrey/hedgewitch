//! Hedgewitch checks every repository you own for stale dependencies, leftover files, and
//! drift from the house style, and turns what it finds into pull requests to review.
//!
//! Each rite (`walk`, `prune`, `press`) is added as a subcommand by the change that makes it
//! work; until then the command line offers only help and the version (AGENTS.md).

use clap::Parser;

/// Checks your repositories for stale dependencies, leftover files, and drift from the
/// house style.
#[derive(Debug, Parser)]
#[command(name = "hedgewitch", version, about, long_about = None)]
struct Cli {}

fn main() {
    let Cli {} = Cli::parse();
}
