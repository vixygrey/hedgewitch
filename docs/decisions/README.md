# Decision records

Each record captures one design decision: its context, the decision, and its consequences.
Documents cite records by their id, for example "ADR-0001".
An accepted record changes only through a new one that supersedes it.
To add one, copy [0000-template.md](0000-template.md) to the next number and add a row below.

| ADR | Decision | Status |
| :--- | :--- | :--- |
| [0001](0001-record-decisions.md) | Hedgewitch records its design decisions as numbered ADRs | Accepted |
| [0002](0002-dependencies-and-libraries.md) | Dependencies are allowed when justified and checked by cargo deny, starting with clap and kdl | Accepted |
| [0003](0003-reading-the-estate.md) | Hedgewitch reaches GitHub only through gh, and reads repositories from cached partial clones | Accepted |
| [0004](0004-writing-changes.md) | Prune and press change repositories through a Writ, a pull request, and commits signed locally | Accepted, amended by [0017](0017-git-alone.md) |
| [0005](0005-detecting-overgrowth.md) | Overgrowth comes from cargo update --dry-run and a static scan, with the compiler opt-in | Accepted |
| [0006](0006-json-report-schema.md) | The JSON report carries an integer schema_version and a JSON Schema for each version | Accepted |
| [0007](0007-grounds-file.md) | The grounds file lives in the user's config directory, and anything Hedgewitch doesn't know in it is an error | Accepted |
| [0008](0008-clone-cache.md) | Clones are bare, kept in the XDG cache directory, and checked out only into temporary worktrees | Accepted |
| [0009](0009-what-walk-reports.md) | Walk matches leavings like .gitignore, judges mastheads by a template, and exits 0 whenever it completes | Accepted |
| [0010](0010-slow-roots.md) | A slow root is a job three times slower than its workflow's other jobs and over two minutes, over the last ten successful runs | Accepted |
| [0011](0011-overgrowth-scope.md) | Overgrowth checks each committed Cargo.lock's project, reports direct dependencies, and runs Cargo from outside the checkout | Accepted |
| [0012](0012-prune-mechanics.md) | Prune cuts leavings in a temporary checkout, signs and verifies each commit, and pushes only through the estate's secret scan | Accepted, amended by [0017](0017-git-alone.md) |
| [0013](0013-press-mechanics.md) | Press presses only a default branch that matches its release, signs the tag it makes, and asks before each stage | Accepted |
| [0014](0014-stale-flake-inputs.md) | A flake input is stale when the revision its flake.lock pins is older than 90 days | Accepted |
| [0015](0015-javascript-overgrowth.md) | JavaScript overgrowth reads each committed lockfile through pnpm or npm, asks the registry for the newest releases, and scans leniently for unused packages | Accepted |
| [0016](0016-walk-build.md) | walk --build finds unused crates with the compiler's lint, counting a crate unused only where every unit that receives it says so | Accepted |
| [0017](0017-git-alone.md) | Prune and press use git alone, and refuse a repository whose hooks can't scan the push | Accepted |
| [0018](0018-tend-decision-records.md) | tend checks a repository's decision records in its own CI, and writes their index | Accepted, amended by [0020](0020-tend-decision-paragraph.md) |
| [0019](0019-tend-migrate.md) | tend --migrate drafts topic files from numbered records, for a person to finish | Accepted, amended by [0020](0020-tend-decision-paragraph.md) |
| [0020](0020-tend-decision-paragraph.md) | tend checks a short decision paragraph, not the one-sentence decision | Accepted |
