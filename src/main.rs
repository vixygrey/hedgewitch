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
use hedgewitch::{grounds, prune, terminal, walk};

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
    /// Show what would be cut from a repository, or with --cut, file an issue for it and open
    /// a pull request that cuts it. Never pushes to the default branch.
    Prune {
        /// The repository, as the grounds file names it.
        repo: String,
        /// Which findings to cut. Only leavings can be cut so far.
        #[arg(long, value_enum, default_value_t = Kind::Leavings)]
        only: Kind,
        /// Make the change: file an issue (a Writ, the estate's planned-work issue), push a
        /// signed commit to a new branch, and open a pull request. Without it, prune only
        /// shows what it would do.
        #[arg(long)]
        cut: bool,
        /// The grounds file to read, instead of $HEDGEWITCH_GROUNDS or
        /// ~/.config/hedgewitch/grounds.kdl.
        #[arg(long, value_name = "PATH")]
        grounds: Option<PathBuf>,
    },
}

/// The kinds of finding prune can cut (ADR-0012).
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum Kind {
    /// Files left over from past work.
    Leavings,
}

fn main() -> ExitCode {
    match Cli::parse().rite {
        Rite::Walk { grounds, json } => run_walk(grounds, json),
        Rite::Prune {
            repo,
            only: Kind::Leavings,
            cut,
            grounds,
        } => run_prune(&repo, cut, grounds),
    }
}

/// Runs `prune`, printing what it would do, or did, on stdout and anything that stopped it
/// on stderr.
fn run_prune(repo: &str, cut: bool, grounds: Option<PathBuf>) -> ExitCode {
    let env = |name: &str| std::env::var(name).ok();
    let outcome = (|| -> Result<String, String> {
        let path = grounds::locate(grounds.as_deref(), env).map_err(|e| e.to_string())?;
        let grounds = grounds::load(&path).map_err(|e| e.to_string())?;
        let gh = Gh::default();
        let root = cache::locate(env).map_err(|e| e.to_string())?;
        let cache = Cache::new(root, gh.clone());
        let (plan, clone) = prune::plan(&grounds, repo, &gh, &cache).map_err(|e| e.to_string())?;
        let mut text = prune::describe(&plan);
        if plan.cuts.is_empty() {
            return Ok(text);
        }
        if !cut {
            text.push_str("Dry run: nothing was changed. Run again with --cut to do this.\n");
            return Ok(text);
        }
        match prune::cut(&plan, &clone, &gh, &cache, &[]).map_err(|e| e.to_string())? {
            Some(done) => text.push_str(&format!(
                "Done: issue #{}, branch {}, and pull request #{}, \
                 https://github.com/{}/{}/pull/{}\n",
                done.writ, done.branch, done.pull_request, plan.owner, plan.repo, done.pull_request
            )),
            None => text.push_str("Nothing was cut.\n"),
        }
        Ok(text)
    })();
    match outcome {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("hedgewitch prune: {message}");
            ExitCode::FAILURE
        }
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
