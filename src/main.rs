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
use hedgewitch::{grounds, press, prune, tend, terminal, walk};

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
        /// Compile each Cargo project to find unused crates with the compiler. This runs
        /// the repositories' build scripts and procedural macros: use it on repositories
        /// you trust.
        #[arg(long)]
        build: bool,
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
    /// Retire a repository on purpose: a final release, a Pressed note at the top of its
    /// README, and then, on a second run, an archive. Asks before each stage.
    Press {
        /// The repository, as the grounds file names it.
        repo: String,
        /// The final release's version, such as 2.0.1. Its tag is v<version>, or <version>.
        #[arg(long, value_name = "VERSION")]
        at: String,
        /// Why the project is pressed, in one line, for the note and the release.
        #[arg(long)]
        reason: String,
        /// The repository that grew in its place, owned by the same account.
        #[arg(long, value_name = "REPO")]
        successor: Option<String>,
        /// Show the plan, and ask and change nothing.
        #[arg(long)]
        dry_run: bool,
        /// The grounds file to read, instead of $HEDGEWITCH_GROUNDS or
        /// ~/.config/hedgewitch/grounds.kdl.
        #[arg(long, value_name = "PATH")]
        grounds: Option<PathBuf>,
    },
    /// Check a repository's decision records and their index, from inside its checkout,
    /// changing nothing. Exits 0 when all is in order, 1 when a rule fails, 2 for wrong usage,
    /// and 3 when tend itself fails.
    Tend {
        /// The repository's root. Defaults to the current directory.
        #[arg(value_name = "DIR")]
        dir: Option<PathBuf>,
        /// Write the topic table in docs/decisions/README.md first, then check.
        #[arg(long)]
        index: bool,
        /// Draft topic files from the numbered records in docs/decisions, write a new index
        /// with a Former numbers table, and delete the numbered records, then check. Commits
        /// nothing: finish each draft until tend passes.
        #[arg(long, conflicts_with = "index")]
        migrate: bool,
    },
}

/// The kinds of finding prune can cut (decisions/prune.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum Kind {
    /// Files left over from past work.
    Leavings,
}

fn main() -> ExitCode {
    match Cli::parse().rite {
        Rite::Walk {
            grounds,
            json,
            build,
        } => run_walk(grounds, json, build),
        Rite::Prune {
            repo,
            only: Kind::Leavings,
            cut,
            grounds,
        } => run_prune(&repo, cut, grounds),
        Rite::Press {
            repo,
            at,
            reason,
            successor,
            dry_run,
            grounds,
        } => run_press(
            press::Request {
                repo,
                at,
                reason,
                successor,
            },
            dry_run,
            grounds,
        ),
        Rite::Tend {
            dir,
            index,
            migrate,
        } => run_tend(&dir.unwrap_or_else(|| PathBuf::from(".")), index, migrate),
    }
}

/// Runs `tend`, printing each problem and a summary on stdout and anything that stopped it
/// on stderr. Exits 1 when a rule fails and 3 when tend itself fails (decisions/tend.md).
fn run_tend(root: &std::path::Path, index: bool, migrate: bool) -> ExitCode {
    const FAILED: u8 = 3;
    if migrate {
        match hedgewitch::migrate::migrate(root, &hedgewitch::dates::today()) {
            Ok(done) => println!(
                "Drafted {} topic files from {} numbered records, wrote a new {}, deleted the \
                 numbered records, and pointed links to them in {} other files at their topics. \
                 Nothing is committed.\n\
                 Finish each draft until tend passes: write the decision paragraph and the \
                 area, merge topics that belong together, and cut each to {} words.\n",
                done.drafts.len(),
                done.numbered,
                tend::INDEX,
                done.relinked.len(),
                tend::WORD_LIMIT
            ),
            Err(error) => {
                eprintln!("hedgewitch tend: {error}");
                return ExitCode::from(FAILED);
            }
        }
    }
    if index {
        match tend::write_index(root) {
            Ok(tend::Written::Updated) => println!("Wrote the topic table in {}.", tend::INDEX),
            Ok(tend::Written::Current | tend::Written::Nowhere) => {}
            Err(error) => {
                eprintln!("hedgewitch tend: {error}");
                return ExitCode::from(FAILED);
            }
        }
    }
    match tend::check(root) {
        Ok(outcome) => {
            for problem in &outcome.problems {
                println!("{problem}");
            }
            let records = match outcome.records {
                1 => "1 decision record".to_string(),
                n => format!("{n} decision records"),
            };
            match outcome.problems.len() {
                0 => {
                    println!("{records}, all in order.");
                    ExitCode::SUCCESS
                }
                n => {
                    let problems = if n == 1 { "problem" } else { "problems" };
                    println!("{n} {problems} in {records} and their links.");
                    ExitCode::FAILURE
                }
            }
        }
        Err(error) => {
            eprintln!("hedgewitch tend: {error}");
            ExitCode::from(FAILED)
        }
    }
}

/// Runs `press`, printing its plan and what it did on stdout, asking on the terminal
/// before each stage, and printing anything that stopped it on stderr.
fn run_press(request: press::Request, dry_run: bool, grounds: Option<PathBuf>) -> ExitCode {
    let env = |name: &str| std::env::var(name).ok();
    let outcome = (|| -> Result<(), String> {
        let path = grounds::locate(grounds.as_deref(), env).map_err(|e| e.to_string())?;
        let grounds = grounds::load(&path).map_err(|e| e.to_string())?;
        let gh = Gh::default();
        let root = cache::locate(env).map_err(|e| e.to_string())?;
        let cache = Cache::new(root, gh.clone());
        let (plan, clone) =
            press::plan(&grounds, &request, &hedgewitch::dates::today(), &gh, &cache)
                .map_err(|e| e.to_string())?;
        print!("{}", press::describe(&plan));
        match plan.next() {
            press::Next::Blocked(_) => return Err("press can't go on; see above.".into()),
            press::Next::Done | press::Next::Waiting(_) => return Ok(()),
            press::Next::First | press::Next::Archive => {}
        }
        if dry_run {
            println!("Dry run: nothing was changed.");
            return Ok(());
        }
        // Press never archives without asking, so it asks only a person at a terminal
        // (decisions/press.md).
        if !std::io::stdin().is_terminal() {
            return Err(
                "press asks before it changes anything, and there's no terminal to \
                        ask on. Run it in a terminal."
                    .into(),
            );
        }
        // Anything but a clear yes, including a terminal that can't be read, is a no.
        let mut ask = |question: &str| -> bool {
            print!("{question} [y/N] ");
            let mut answer = String::new();
            std::io::Write::flush(&mut std::io::stdout()).is_ok()
                && std::io::stdin().read_line(&mut answer).is_ok()
                && matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes")
        };
        let full = format!("{}/{}", plan.owner, plan.request.repo);
        match press::press(&plan, &clone, &gh, &cache, &[], &mut ask).map_err(|e| e.to_string())? {
            Some(press::Done::Proposed(done)) => println!(
                "Done: issue #{}, branch {}, and pull request #{}, \
                 https://github.com/{full}/pull/{}. Land it, then press again to archive.",
                done.writ, done.branch, done.pull_request, done.pull_request
            ),
            Some(press::Done::Archived) => println!("Archived {full}."),
            None => println!("Nothing was changed."),
        }
        Ok(())
    })();
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("hedgewitch press: {message}");
            ExitCode::FAILURE
        }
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
/// The exit status is 0 when every repository was walked, whatever was found (decisions/walk-report.md).
fn run_walk(grounds: Option<PathBuf>, json: bool, build: bool) -> ExitCode {
    let env = |name: &str| std::env::var(name).ok();
    let report = grounds::locate(grounds.as_deref(), env)
        .and_then(|path| grounds::load(&path))
        .map_err(|error| error.to_string())
        .and_then(|grounds| {
            let gh = Gh::default();
            let root = cache::locate(env).map_err(|error| error.to_string())?;
            walk::walk(&grounds, &gh, &Cache::new(root, gh.clone()), build)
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
