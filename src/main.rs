//! Hedgewitch checks every repository you own for stale dependencies, leftover files, and
//! drift from the house style, and turns what it finds into pull requests to review.
//!
//! Each rite (`walk`, `prune`, `press`) is added as a subcommand by the change that makes it
//! work; until then it isn't offered (AGENTS.md).

use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use hedgewitch::cache::{self, Cache};
use hedgewitch::gh::Gh;
use hedgewitch::{grounds, terminal, walk};

/// Checks your repositories for stale dependencies, leftover files, and drift from the
/// house style.
#[derive(Debug, Parser)]
#[command(name = "hedgewitch", version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    rite: Rite,
}

#[derive(Debug, Subcommand)]
enum Rite {
    /// Report leftover files, drift from the house style, and missing basics in every
    /// repository in the grounds file, changing nothing.
    Walk {
        /// The grounds file to read, instead of $HEDGEWITCH_GROUNDS or
        /// ~/.config/hedgewitch/grounds.kdl.
        #[arg(long, value_name = "PATH")]
        grounds: Option<PathBuf>,
        /// Print the report as JSON, described by schema/walk-report-v1.json.
        #[arg(long)]
        json: bool,
    },
}

fn main() -> ExitCode {
    match Cli::parse().rite {
        Rite::Walk { grounds, json } => run_walk(grounds, json),
    }
}

/// Runs `walk`, printing the report on stdout and anything that stopped it on stderr.
/// The exit status is 0 when every repository was walked, whatever was found (ADR-0009).
fn run_walk(grounds: Option<PathBuf>, json: bool) -> ExitCode {
    let env = |name: &str| std::env::var(name).ok();
    let report = grounds::locate(grounds.as_deref(), env)
        .and_then(|path| grounds::load(&path))
        .map_err(|error| error.to_string())
        .and_then(|grounds| {
            let gh = Gh::default();
            let root = cache::locate(env).map_err(|error| error.to_string())?;
            walk::walk(&grounds, &gh, &Cache::new(root, gh.clone()))
                .map_err(|error| error.to_string())
        });
    match report {
        Ok(report) => {
            if json {
                println!("{}", report.to_json());
            } else {
                let colour = terminal::use_colour(std::io::stdout().is_terminal(), env);
                print!("{}", terminal::render(&report, colour));
            }
            ExitCode::from(report.exit_status())
        }
        Err(message) => {
            eprintln!("hedgewitch walk: {message}");
            ExitCode::FAILURE
        }
    }
}
