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
use hedgewitch::{branches, grounds, press, prune, tend, terminal, walk};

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
    /// Show what would be cut from a repository, or with --cut, cut it: leavings through an
    /// issue and a pull request, merged branches by deleting them. Never pushes to the
    /// default branch.
    Prune {
        /// The repository, as the grounds file names it.
        repo: String,
        /// Which findings to cut: leftover files, or branches whose work is on the default
        /// branch.
        #[arg(long, value_enum, default_value_t = Kind::Leavings)]
        only: Kind,
        /// Make the change. For leavings: file an issue (a Writ, the estate's planned-work
        /// issue), push a signed commit to a new branch, and open a pull request. For
        /// branches: delete each one that still points where prune read it. Without it, prune
        /// only shows what it would do.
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
    /// Check a repository's decision records, their index, and its specs, from inside its
    /// checkout, changing nothing. Exits 0 when all is in order, 1 when a rule fails, 2 for
    /// wrong usage, and 3 when tend itself fails.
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
        /// The output of the repository's test-listing command, such as `cargo test -- --list`,
        /// or - to read it from stdin. Every `Test:` in an anchored spec must name a test it
        /// lists.
        #[arg(long, value_name = "FILE")]
        tests: Option<PathBuf>,
        /// The commit a change starts from, such as origin/main. An anchored spec fails when
        /// the change touches its paths but not the spec, unless a commit carries
        /// `Spec-unchanged: <spec>, <reason>`.
        #[arg(long, value_name = "REV")]
        base: Option<String>,
        /// Print a traceability matrix of every requirement on stdout, after every check runs,
        /// with problems on stderr (decisions/traceability-matrix.md).
        #[arg(long)]
        matrix: bool,
        /// The matrix's format: a Markdown table, the default, or CSV.
        #[arg(long, value_enum, requires = "matrix", value_name = "FORMAT")]
        format: Option<MatrixFormat>,
        /// Print the History items records, areas, and the threat model gained since the last
        /// release tag, as the Spec changes section of release notes, and check nothing else
        /// (decisions/spec-history.md).
        #[arg(long, conflicts_with_all = ["index", "migrate", "matrix", "tests", "base", "adopt"])]
        history: bool,
        /// The commit --history compares with, instead of the last release tag.
        #[arg(long, requires = "history", value_name = "REF")]
        since: Option<String>,
        /// Draft what a repository adopting the profile lacks, without overwriting or committing
        /// anything, list the steps it can't take, then check (decisions/audited-profile-checks.md).
        #[arg(long, value_enum, conflicts_with = "migrate", value_name = "PROFILE")]
        adopt: Option<AdoptProfile>,
        /// Check a draft record or spec, or - to read it from stdin, as if it were at --as's
        /// path, printing only its problems; writes nothing (decisions/draft-checks.md).
        #[arg(
            long,
            value_name = "FILE",
            requires = "as_path",
            conflicts_with_all = ["index", "migrate", "adopt", "base", "matrix", "history"]
        )]
        draft: Option<PathBuf>,
        /// Where the draft would be, from the repository's root, such as
        /// docs/decisions/<topic>.md or docs/specs/<spec>.md.
        #[arg(long = "as", value_name = "PATH", requires = "draft")]
        as_path: Option<String>,
    },
}

/// The profiles `tend --adopt` drafts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum AdoptProfile {
    /// Muniment's audited profile.
    Audited,
}

/// How `tend --matrix` prints the matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum MatrixFormat {
    /// A Markdown table.
    Md,
    /// CSV, as RFC 4180 defines it.
    Csv,
}

/// The kinds of finding prune can cut (decisions/prune.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum Kind {
    /// Files left over from past work.
    Leavings,
    /// Branches whose work is already on the default branch (decisions/merged-branches.md).
    Branches,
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
        Rite::Prune {
            repo,
            only: Kind::Branches,
            cut,
            grounds,
        } => run_prune_branches(&repo, cut, grounds),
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
            tests,
            history,
            draft: Some(draft),
            as_path: Some(path),
            ..
        } if !history => run_draft(
            &dir.unwrap_or_else(|| PathBuf::from(".")),
            &draft,
            &path,
            tests,
        ),
        Rite::Tend {
            dir,
            index,
            migrate,
            tests,
            base,
            matrix,
            format,
            history,
            since: _,
            adopt,
            ..
        } if !history => run_tend(
            &dir.unwrap_or_else(|| PathBuf::from(".")),
            index,
            migrate,
            adopt.is_some(),
            tests,
            base,
            matrix.then_some(match format {
                Some(MatrixFormat::Csv) => hedgewitch::matrix::Format::Csv,
                Some(MatrixFormat::Md) | None => hedgewitch::matrix::Format::Markdown,
            }),
        ),
        Rite::Tend { dir, since, .. } => {
            run_history(&dir.unwrap_or_else(|| PathBuf::from(".")), since.as_deref())
        }
    }
}

/// Prints the Spec changes section, and nothing else; exits 3 when git can't read the base
/// (decisions/spec-history.md).
fn run_history(root: &std::path::Path, since: Option<&str>) -> ExitCode {
    match hedgewitch::history::history(root, since) {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("hedgewitch tend: {error}");
            ExitCode::from(3)
        }
    }
}

/// Runs `tend`, printing each problem and a summary on stdout and anything that stopped it
/// on stderr. Exits 1 when a rule fails and 3 when tend itself fails (decisions/tend.md).
fn run_tend(
    root: &std::path::Path,
    index: bool,
    migrate: bool,
    adopt: bool,
    tests: Option<PathBuf>,
    base: Option<String>,
    matrix: Option<hedgewitch::matrix::Format>,
) -> ExitCode {
    const FAILED: u8 = 3;
    // With a matrix on stdout, everything else goes to stderr (decisions/traceability-matrix.md).
    let report = |text: &str| {
        if matrix.is_some() {
            eprintln!("{text}");
        } else {
            println!("{text}");
        }
    };
    let tests = match tests.as_deref().map(read_test_list).transpose() {
        Ok(tests) => tests,
        Err(error) => {
            eprintln!("hedgewitch tend: {error}");
            return ExitCode::from(FAILED);
        }
    };
    let inputs = hedgewitch::requirements::Inputs { tests, base };
    if migrate {
        match hedgewitch::migrate::migrate(root) {
            Ok(done) => report(&format!(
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
            )),
            Err(error) => {
                eprintln!("hedgewitch tend: {error}");
                return ExitCode::from(FAILED);
            }
        }
    }
    if adopt {
        match hedgewitch::adopt::adopt(root, &hedgewitch::dates::today()) {
            Ok(lines) => {
                for line in lines {
                    report(&line);
                }
            }
            Err(error) => {
                eprintln!("hedgewitch tend: {error}");
                return ExitCode::from(FAILED);
            }
        }
    }
    if index {
        match tend::write_index(root) {
            Ok(tend::Written::Updated) => {
                report(&format!("Wrote the topic table in {}.", tend::INDEX));
            }
            Ok(tend::Written::Current | tend::Written::Nowhere) => {}
            Err(error) => {
                eprintln!("hedgewitch tend: {error}");
                return ExitCode::from(FAILED);
            }
        }
        match hedgewitch::design::write_index(root) {
            Ok(tend::Written::Updated) => {
                report(&format!(
                    "Wrote the design table in {}.",
                    hedgewitch::design::DESIGN_INDEX
                ));
            }
            Ok(tend::Written::Current | tend::Written::Nowhere) => {}
            Err(error) => {
                eprintln!("hedgewitch tend: {error}");
                return ExitCode::from(FAILED);
            }
        }
    }
    match tend::check(root, &inputs) {
        Ok(outcome) => {
            if let Some(format) = matrix {
                print!("{}", hedgewitch::matrix::render(&outcome.rows, format));
            }
            for problem in &outcome.problems {
                report(&problem.to_string());
            }
            for warning in &outcome.warnings {
                report(&format!(
                    "{}:{}: warning: {}",
                    warning.path, warning.line, warning.message
                ));
            }
            for note in &outcome.notes {
                // A note on a commit has no line (ANCHORED-7).
                if note.line == 0 {
                    report(&format!("{}: note: {}", note.path, note.message));
                } else {
                    report(&format!(
                        "{}:{}: note: {}",
                        note.path, note.line, note.message
                    ));
                }
            }
            let records = match outcome.records {
                1 => "1 decision record".to_string(),
                n => format!("{n} decision records"),
            };
            let areas = match outcome.areas {
                0 => None,
                1 => Some("1 spec".to_string()),
                n => Some(format!("{n} specs")),
            };
            let warned = match outcome.warnings.len() {
                0 => String::new(),
                1 => ", with 1 warning".to_string(),
                n => format!(", with {n} warnings"),
            };
            match outcome.problems.len() {
                0 => {
                    match &areas {
                        Some(areas) => {
                            report(&format!("{records} and {areas}, all in order{warned}."))
                        }
                        None => report(&format!("{records}, all in order{warned}.")),
                    }
                    ExitCode::SUCCESS
                }
                n => {
                    let problems = if n == 1 { "problem" } else { "problems" };
                    match &areas {
                        Some(areas) => report(&format!(
                            "{n} {problems} in {records}, {areas}, and their links{warned}."
                        )),
                        None => report(&format!(
                            "{n} {problems} in {records} and their links{warned}."
                        )),
                    }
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

/// Runs `tend --draft`: checks `draft`, or stdin when it is `-`, as if it were at `path`,
/// and prints only its problems, after a note saying so (decisions/draft-checks.md).
fn run_draft(
    root: &std::path::Path,
    draft: &std::path::Path,
    path: &str,
    tests: Option<PathBuf>,
) -> ExitCode {
    const USAGE: u8 = 2;
    const FAILED: u8 = 3;
    let stdin = std::path::Path::new("-");
    if let Some(problem) = hedgewitch::draft::path_problem(path) {
        eprintln!("hedgewitch tend: {problem}");
        return ExitCode::from(USAGE);
    }
    if draft == stdin && tests.as_deref() == Some(stdin) {
        eprintln!(
            "hedgewitch tend: --draft and --tests can't both read stdin; give one of them a file."
        );
        return ExitCode::from(USAGE);
    }
    let text = if draft == stdin {
        std::io::read_to_string(std::io::stdin())
            .map_err(|error| format!("couldn't read the draft from stdin: {error}."))
    } else {
        std::fs::read_to_string(draft).map_err(|error| {
            format!(
                "couldn't read the draft {}: {error}. Check that it exists and is readable.",
                draft.display()
            )
        })
    };
    let text = match text {
        Ok(text) => text,
        Err(error) => {
            eprintln!("hedgewitch tend: {error}");
            return ExitCode::from(FAILED);
        }
    };
    let tests = match tests.as_deref().map(read_test_list).transpose() {
        Ok(tests) => tests,
        Err(error) => {
            eprintln!("hedgewitch tend: {error}");
            return ExitCode::from(FAILED);
        }
    };
    let inputs = hedgewitch::requirements::Inputs { tests, base: None };
    match hedgewitch::draft::check(root, path, &text, &inputs) {
        Ok(outcome) => {
            println!("{}", hedgewitch::draft::note(path));
            for problem in &outcome.problems {
                println!("{problem}");
            }
            for warning in &outcome.warnings {
                println!(
                    "{}:{}: warning: {}",
                    warning.path, warning.line, warning.message
                );
            }
            for note in &outcome.notes {
                println!("{}:{}: note: {}", note.path, note.line, note.message);
            }
            let warned = match outcome.warnings.len() {
                0 => String::new(),
                1 => ", with 1 warning".to_string(),
                n => format!(", with {n} warnings"),
            };
            match outcome.problems.len() {
                0 => {
                    println!("The draft of {path} is in order{warned}.");
                    ExitCode::SUCCESS
                }
                1 => {
                    println!("1 problem in the draft of {path}{warned}.");
                    ExitCode::FAILURE
                }
                n => {
                    println!("{n} problems in the draft of {path}{warned}.");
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

/// Reads a test list from `path`, or from stdin when it is `-`.
fn read_test_list(path: &std::path::Path) -> Result<hedgewitch::requirements::TestList, String> {
    let text = if path == std::path::Path::new("-") {
        std::io::read_to_string(std::io::stdin())
            .map_err(|error| format!("couldn't read the test list from stdin: {error}."))?
    } else {
        std::fs::read_to_string(path).map_err(|error| {
            format!(
                "couldn't read the test list {}: {error}. Check that it exists and is readable.",
                path.display()
            )
        })?
    };
    Ok(hedgewitch::requirements::TestList::parse(&text))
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

/// Runs `prune --only branches`, printing what it would delete, or did, on stdout and
/// anything that stopped it on stderr.
fn run_prune_branches(repo: &str, cut: bool, grounds: Option<PathBuf>) -> ExitCode {
    let env = |name: &str| std::env::var(name).ok();
    let outcome = (|| -> Result<String, String> {
        let path = grounds::locate(grounds.as_deref(), env).map_err(|e| e.to_string())?;
        let grounds = grounds::load(&path).map_err(|e| e.to_string())?;
        let gh = Gh::default();
        let root = cache::locate(env).map_err(|e| e.to_string())?;
        let cache = Cache::new(root, gh.clone());
        let (plan, clone) =
            branches::plan(&grounds, repo, &gh, &cache).map_err(|e| e.to_string())?;
        let mut text = branches::describe(&plan);
        if plan.branches.is_empty() {
            return Ok(text);
        }
        if !cut {
            text.push_str("Dry run: nothing was changed. Run again with --cut to do this.\n");
            return Ok(text);
        }
        let outcomes = branches::cut(&plan, &clone, &cache).map_err(|e| e.to_string())?;
        text.push_str(&branches::describe_outcomes(&outcomes));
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
