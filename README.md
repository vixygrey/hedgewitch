<!-- markdownlint-disable MD033 MD041 -->
<!-- MD033 and MD041 are off: the masthead and title are centered with HTML, which Markdown can't do, so the file starts with a <div>, not a heading. -->
<div align="center">

<img src=".assets/hedgewitch-masthead.png" alt="Hedgewitch, the grounds: a masthead Gildframe drew, with a rounded briar hedge in dark ink, thorned along its crown, standing on dark ground under a crescent moon in a deep sage-green night sky, a pair of pale shears resting open on top and one pressed pink blossom on its face, petals drifting, and the tagline: Tend what grows. Prune what's dead. Press what mattered." width="100%" />

# 🌿 Hedgewitch

**Tend what grows. Prune what's dead. Press what mattered.**

*The grounds of the estate.*

</div>

---

Every estate has a hedgewitch. She walks the grounds at dusk, notices what has gone to seed, cuts back what is choking the rest, and presses the blooms worth keeping between the pages of a heavy book.

Hedgewitch does the same for a garden of repositories. It walks every repo you own, tells you what has withered — stale dependencies, leftovers from old experiments, descriptions that have drifted from the house style — and offers to cut it back. When a project's season is over, it **presses** it: a final release, a pinned version, an honest note about why it was kept, and an archive that reads as a choice, not an abandonment.

> **Status: released.** A seedling still: `walk` works, with all seven of its checks (overgrowth for Cargo, pnpm, and npm dependencies and flake inputs); `prune` cuts leavings and merged branches; `press` retires a repository; and `tend` checks a repository's decision records, specs, and the documents around them. The issues are the beds.
> Install a release's binary, or build it from source: see [Planting](#planting).

## The four rites

### `hedgewitch walk` — survey the grounds

Walks every repository listed in your `grounds.kdl` and reports, without touching anything:

- **Overgrowth**: direct Cargo dependencies behind their newest release, and ones no Rust file in their package names, reported as possibly unused ([cargo-overgrowth](docs/decisions/cargo-overgrowth.md)); direct pnpm and npm dependencies behind their newest release, and ones no file in their project names ([javascript-overgrowth](docs/decisions/javascript-overgrowth.md)); and flake inputs whose `flake.lock` pins a revision more than 90 days old ([stale-flake-inputs](docs/decisions/stale-flake-inputs.md))
- **Leavings**: files left over from past work on the default branch, matched by `.gitignore`-style patterns; built in are `.agent/`, `PLAN*.md`, `*.log`, and `scratch/`
- **Merged branches**: branches whose work has landed on the default branch by a merge commit, other than protected branches and branches with an open pull request ([merged-branches](docs/decisions/merged-branches.md))
- **Drift**: a description that doesn't start with the repository's glyph, a missing masthead, and shared files that have wandered from a baseline repository's copies ([shared-files](docs/decisions/shared-files.md))
- **Slow roots**: CI jobs whose median time over the last 10 successful runs of the default branch is at least 3 times their workflow's other jobs' and at least 2 minutes ([slow-roots](docs/decisions/slow-roots.md))
- **Bare soil**: a missing licence, README, or security policy, or private vulnerability reporting turned off
- **Documents**: in a repository under Muniment's audited profile, releases since it adopted the profile that lack an evidence asset or an attestation; threat models and data inventories reviewed more than 12 months ago, and Accepted threats past their review-by date; and design markers whose issue is closed, a pull request, or missing ([walk-document-reports](docs/decisions/walk-document-reports.md))

```sh
hedgewitch walk                       # read ~/.config/hedgewitch/grounds.kdl
hedgewitch walk --grounds garden.kdl  # or another grounds file
hedgewitch walk --json                # for agents and scripts
hedgewitch walk --build               # also compile Rust projects to find unused crates
```

The report is plain text in the terminal, coloured only when the output is a terminal and `NO_COLOR` isn't set, or JSON with `--json`, described by [`schema/walk-report-v1.json`](schema/walk-report-v1.json).
`walk` exits with status 0 when it walked every repository, whatever it found, and 1 when it couldn't read a repository (the report says why) or couldn't start at all ([walk-report](docs/decisions/walk-report.md)).
It reads each repository through a cached partial clone, which holds file names and history but no file contents, and never runs a repository's code.
For a repository with a committed `Cargo.lock`, it checks the files out into a temporary directory and runs `cargo metadata` and `cargo update --dry-run` there, which read the crates.io index over the network; Cargo must be installed, and runs with your default toolchain and configuration, not the repository's.
With `--build`, it also compiles each Rust project with `cargo check` to find unused crates by the compiler's own verdict rather than a scan ([cargo-overgrowth](docs/decisions/cargo-overgrowth.md)).
That runs each repository's build scripts and procedural macros on your machine, so use it only on repositories you trust; build output is kept in the cache, under `targets/`, and can take gigabytes.
For a JavaScript project with a committed pnpm or npm lockfile, it reads the locked versions with pnpm or npm in the same kind of checkout, installing nothing and running no scripts, and asks the npm registry for each direct dependency's newest release; pnpm or npm must be installed.

### `hedgewitch prune` — cut it back

Turns a walk's findings into changes, for one repository in your grounds file at a time.
Leavings and merged branches can be cut ([prune](docs/decisions/prune.md)).
Pruning is **dry-run by default** and never pushes to your default branch.

```sh
hedgewitch prune malefica-mcp --only leavings      # show what would go
hedgewitch prune malefica-mcp --only leavings --cut # open the PR
hedgewitch prune malefica-mcp --only branches       # show which merged branches would go
hedgewitch prune malefica-mcp --only branches --cut # delete them
```

For leavings, `--cut` works as any estate change does ([writing-changes](docs/decisions/writing-changes.md)):

1. It files an issue, a Writ (the estate's planned-work issue), listing the files to remove.
2. It removes them in a temporary checkout of the cached clone, as one commit on `chore/<issue>-prune-leavings`.
3. It signs the commit with your own signing setup, checks that the signature is there, and stops before pushing if it isn't.
4. It pushes with git, after `pre-commit` runs the repository's pre-push hooks, which scan for secrets. Without `pre-commit`, or in a repository with no `.pre-commit-config.yaml`, `--cut` stops before changing anything.
5. It opens a pull request that closes the issue, for you to review and land as that repository lands changes.

Run it again and it reuses its open issue and pull request rather than filing new ones.
Hedgewitch never handles a key: git signs with whatever the person running it has configured.
`--cut` runs the tools the repository's `.pre-commit-config.yaml` names, as every push in the estate does.

For merged branches, `--cut` deletes each branch directly, with no issue or pull request, since deleting a branch has no commit to review ([merged-branches](docs/decisions/merged-branches.md)).
It deletes a branch only while it still points where prune read it, and reports one that moved.
A branch landed by squash or rebase never counts as merged.

### `hedgewitch press` — keep it, deliberately

Retiring a project is not the same as abandoning it.
`press` does the whole ceremony, in two runs ([press](docs/decisions/press.md)):

```sh
hedgewitch press truenorth-mcp --at 2.0.1 --reason "Its ideas live on in malefica-mcp." --successor malefica-mcp
```

1. **First run:** it makes the release's tag, if it doesn't exist, signed with your own signing setup and checked, and publishes the GitHub release.
   Then it files an issue (a Writ) and opens a pull request adding a **Pressed** note to the top of the README: when, at which release, why, and what grew in its place.
   The same commit sets the status line in the README and in AGENTS.md to `pressed`, where each has one.
   The note's commit is made, signed, and pushed exactly as prune's are.
2. You land that pull request as the repository lands changes.
3. **Second run:** it puts the glyph and "Pressed at 2.0.1." at the start of the repository's description, and archives the repository.

Press presses only a default branch whose files match the release, the note and `pressed` status levels aside: if the branch has moved past the release, roll it back through a pull request first, and press names the files that differ.
It shows its whole plan and asks before each stage, only ever at a terminal; `--dry-run` shows the plan and changes nothing.
Each run reads what is already done, such as a tag or a release that exists, and does only the rest.
Archiving makes a repository read-only, and only its Settings on GitHub can undo it.

### `hedgewitch tend` — keep the records in order

Runs inside one repository's checkout, in its CI or on your machine, and checks its decision records and specs against the formats Muniment's [decision-records](https://github.com/vixygrey/muniment/blob/main/docs/decisions/decision-records.md) and [specs](https://github.com/vixygrey/muniment/blob/main/docs/decisions/specs.md) set ([tend](docs/decisions/tend.md)):

```sh
hedgewitch tend            # check, changing nothing
hedgewitch tend --index    # write the index's topic table, then check
hedgewitch tend --migrate  # draft topic files from numbered ADRs, then check

# check anchored specs against the tests and the change since main
cargo test --workspace --locked -- --list | hedgewitch tend --tests - --base origin/main
# print a traceability matrix of every requirement, as Markdown or CSV
hedgewitch tend --matrix --format csv > matrix.csv
hedgewitch tend --history   # the Spec changes section for the next release's notes
hedgewitch tend --adopt audited  # draft the audited profile's documents, then check
# check a draft record or spec before it is in the repository
hedgewitch tend --draft draft.md --as docs/specs/vault.md
```

- Each record in `docs/decisions/` has its frontmatter, a decision paragraph of at most 3 sentences and 60 words, its four sections, one to three options with one chosen, dated History lines, and at most 250 words without History, or 400 with a reason in `long`, which `tend` prints.
- Each spec in `docs/specs/` has its frontmatter (`spec`, `paths`, `anchored`; `docs/requirements/` and `area` warn until v0.7.0), its four sections and a History, at most 800 words outside the History, and requirements with one ID prefix, MUST, SHOULD, or MAY, at most 2 sentences, and one `Test:` or `Check:` each.
- A requirement opens in an EARS form: a `When`, `While`, or `If` clause ending in a comma and then its subject, or its subject alone, the subject being one code span or words starting "The". Any other opening fails ([specs](docs/specs/specs.md)).
- History follows Muniment's record-format: it opens `YYYY-MM-DD: first recorded (#N).`, runs oldest first, and each item from 2026-12-22 on ends with its refs and `[the old text](<link>)`, a link to the file at a commit this repository holds; a record no longer carries `date` ([history-line-checks](docs/decisions/history-line-checks.md)). These warn until v0.5.0, then fail.
- Each ID keeps one meaning: a number below a spec's highest is a requirement or retired by a History line, a retired ID isn't used again, and with `--base`, an ID gone since the base has a retirement line ([requirement-ids](docs/specs/requirement-ids.md)). These warn until v0.5.0, then fail.
- In an anchored spec, every `Test:` names a test in the list `--tests` reads, and with `--base`, a change that touches the spec's `paths` also touches the spec, unless a commit carries `Spec-unchanged: <spec>, <reason>`, which `tend` prints ([spec-checks](docs/decisions/spec-checks.md)).
- With `--base`, each requirement whose `Test:` names a test the change touches gets a note, so a reviewer sees which requirements a test change bears on; notes never change the exit status ([touched-tests](docs/decisions/touched-tests.md)).
- Every link into `docs/decisions/` or `docs/specs/` from the repository's Markdown leads to a file.
- The index, `docs/decisions/README.md`, links to Muniment's estate-wide records, and holds the topic table that `--index` writes between the lines `<!-- tend:topics -->` and `<!-- /tend:topics -->`.
- `docs/threat-model.md`, where there is one, has a `reviewed` date, its four sections, and one table of threats, each with a `THREAT-N` ID, a type, a strength, and the requirements that counter it or an Accepted risk; a cited requirement must exist in the repository's specs ([threat-model-checks](docs/decisions/threat-model-checks.md)).
- A repository whose `docs/decisions/audited.md` is an accepted repo record follows Muniment's audited profile: it needs a threat model, a data inventory, `AI-DECLARATION.md`, and `## AI assistance` right after `## Verification` in its pull request template; the requirement-metadata findings fail there and warn elsewhere, and the threat-model findings fail everywhere; and specs without `sources` take the record's ([audited-profile-checks](docs/decisions/audited-profile-checks.md)).
- `docs/glossary.md`, where there is one, holds one entry per term, `**Term**: meaning`, with an optional `Not:` line of phrases to avoid; a decision record or spec that uses one of those phrases is a warning ([glossary-checks](docs/decisions/glossary-checks.md)).
- Each `docs/formats/vectors/<format>/manifest.json` is a JSON object whose `vectors` lists entries with a `name`, a `file` in its directory, and an `expected` result, `valid` with `hashes` or `refused` with a `reason`; a file no entry names is a warning ([vector-checks](docs/decisions/vector-checks.md)).
- A format spec lists the formats its reader reads in its frontmatter, as a non-empty `formats: [<format>, ...]` with a manifest for each.
  In a format spec, a requirement saying `MUST refuse` cites a refused vector of a listed format on an indented `Vector: <format>/<name>` line, or fails, and so does a refused vector no format spec's refusal cites; a `Vector:` line anywhere else fails.
- `README.md` and `AGENTS.md` each state the repository's status once, as `> **Status: <level>.**` and `**Current status: <level>.**`, with the same level from Muniment's list and no task IDs in the status paragraph ([status-checks](docs/decisions/status-checks.md)).
- A document Muniment lists, found under a near name outside its place (`specs/design.md` rather than `docs/design.md`, say), a `docs/<name>-format.md` page, or a `tasks.md` file is a warning naming where it belongs ([document-placement](docs/decisions/document-placement.md)).
- Design documents, `docs/design.md` or the files in `docs/design/`, start with frontmatter giving `status` (`built`, `partly-built`, or `planned`), `decisions`, and `specs`, then a `#` title, stay within 2,500 words of prose, and mark design not built with `> **Target design, not built:** #N.`; `--index` writes the table in `docs/design/README.md` ([design-document-checks](docs/decisions/design-document-checks.md)).

Each problem is printed as `path:line: what is wrong`.
A spec with more than 15 requirements or 700 words, and a requirement sentence with a vague word such as "fast" and no number, are printed as warnings, which don't change the exit status.
A repository adds its own vague words, one per line, in `docs/specs/vague-words.txt`; words in code spans aren't checked.
Each spec also names its `type` and `sources` in its frontmatter, and a requirement may override them on indented `Type:` and `Source:` lines; a requirement with no link to a decision record, or a `Check:` that doesn't start with inspection, analysis, or demonstration, is a warning too ([requirement-metadata](docs/specs/requirement-metadata.md)). These warn in every release, and fail in an audited repository.
`--matrix` prints one row per requirement, with its type, source, rationale, and how it is verified, and sends everything else to standard error ([traceability-matrix](docs/decisions/traceability-matrix.md)).

`--history` prints the History items that decision records, specs, and the threat model gained since the last `v*` tag, or since `--since <REF>`, as the Spec changes section Muniment's releases record asks of release notes, and checks nothing else ([spec-history](docs/decisions/spec-history.md)).

`--adopt audited` writes a draft of each of `docs/decisions/audited.md` (proposed), `docs/data-inventory.md`, `docs/threat-model.md`, and `AI-DECLARATION.md` that is missing, adds `type: (to be written)` to each spec without a `type`, prints what it did and the steps it can't take, then checks. It overwrites and commits nothing ([audited-profile-checks](docs/decisions/audited-profile-checks.md)).
`--draft <FILE> --as <PATH>` checks a draft record or spec, read from `FILE` or from stdin when it is `-`, as if it were at `PATH`, and prints only its own problems; it writes nothing, and takes `--tests` but none of the options that write or need a change ([draft-checks](docs/decisions/draft-checks.md)). Lint the draft's Markdown with the repository's own linter.

A requirement may give one `Example:` line beside its `Test:` or `Check:`.
`tend` exits 0 when all is in order, 1 when a rule fails, 2 for wrong usage, and 3 when it fails itself, such as outside a git checkout; anything but 0 fails a CI check.
A repository still on numbered ADRs fails until it moves to topic files.
`--migrate` drafts that move and commits nothing ([tend-migrate](docs/decisions/tend-migrate.md)). Each record still in force becomes a draft topic file, with its decision, options, consequences, and a History linking its last text; the index gets a Former numbers table; and links to the numbered files lead to their topics.
What only a person can write, such as each decision paragraph, is left marked `(to be written: …)`, and `tend` fails until every mark is gone and each record is within the limits.
In CI, the Action in this repository runs it ([Planting](#planting)).

## The grounds file

Hedgewitch is configured in [KDL](https://kdl.dev), in the file `--grounds` names, else `$HEDGEWITCH_GROUNDS`, else `$XDG_CONFIG_HOME/hedgewitch/grounds.kdl`, else `~/.config/hedgewitch/grounds.kdl`:

```kdl
grounds owner="vixygrey" {
    repo "malefica-mcp"   glyph="⚖️"
    repo "hexward-mcp"    glyph="🔮"
    repo "briarcrypt"
    repo "wychhollow"     glyph="🍄"
    repo "hallow"         glyph="🕯️"
}

leavings {
    path ".agent/"
    path "PLAN*.md"
}

drift {
    masthead ".assets/{repo}-masthead.png"
    baseline "vixygrey/quickening" path="templates/base"
    file ".editorconfig"
    file ".markdownlint.jsonc"
    sections "AGENTS.md"
}

slow-roots {
    runs 10
    needed 5
    ratio 3
    floor-seconds 120
}

overgrowth {
    stale-input-days 90
}
```

`leavings` patterns add to the built-in ones; `leavings replace=#true { … }` replaces them.
A repository's description is checked for its `glyph` only where one is given.
`masthead` is where each repository's masthead should be, with `{repo}` standing for its name; this is the default.
`baseline` is the repository holding the estate's copies of the shared files, and `path` the directory they're in; the copy of `.editorconfig` is `dot-editorconfig` there, as Quickening names its templates.
Each `file` must match the baseline's copy byte for byte, and each `sections` file must contain every `##` heading of the baseline's copy, and may add its own ([shared-files](docs/decisions/shared-files.md)).
A file with template markers in the baseline, or one a project's kind replaces, belongs in neither list.
`slow-roots` sets how many successful runs of each workflow are read, how many it needs to be judged, and how many times slower than its workflow's other jobs, and how many seconds at least, a job must be; these are the defaults.
`overgrowth` sets how many days old a flake input's locked revision may be; this is the default.

## What it will and won't do

- **Reads widely, writes narrowly.** Walking needs read access. Pruning and pressing need write access only to the repos you name.
- **Never pushes to your default branch.** Every change is a pull request.
- **Never archives without asking.**
- **Uses your existing GitHub credentials**, from the `gh` CLI or `GITHUB_TOKEN`, with the smallest scopes that work. It stores no tokens itself.

## Permissions

Hedgewitch reaches GitHub only through the [`gh` CLI](https://cli.github.com), so it uses whatever `gh` is logged in as (`gh auth login`), or the token in `GH_TOKEN` or `GITHUB_TOKEN`, and never reads, stores, or logs a token itself.
Its clones authenticate through `gh` too, and live in `$XDG_CACHE_HOME/hedgewitch` or `~/.cache/hedgewitch` (or `HEDGEWITCH_CACHE`); the cache is safe to delete.

What each rite needs, on the repositories in your grounds file:

| Rite | Fine-grained token permissions | Classic token scopes |
| --- | --- | --- |
| `walk` | Metadata: read; Contents: read (also releases); Actions: read (CI timings); Administration: read (whether private vulnerability reporting is on); Issues: read (design markers); Attestations: read (release evidence) | `repo`, or `public_repo` if every repository is public |
| `prune` | `walk`'s, plus Contents: write (also to delete merged branches); Pull requests: write; Issues: write; Workflows: write (only when a cut removes a workflow file) | `repo`, and `workflow` when a cut removes a workflow file |
| `press` | `prune`'s, plus Administration: write (to archive) | `repo` |

The token `gh auth login` creates has the `repo` and `workflow` scopes, which covers all three.
A missing token stops Hedgewitch with an error saying so.
An under-scoped one is reported against each repository it can't read, with an error pointing here, and `walk` goes on with the rest.

## Planting

In GitHub Actions, run `tend` with the Action in this repository, pinned to a full commit SHA with the version in a comment, so Dependabot can move it ([github-action](docs/decisions/github-action.md)):

```yaml
- uses: actions/checkout@<sha> # v7.0.1
  with:
    fetch-depth: 0 # for base: the history back to the base commit
- run: cargo test --workspace --locked -- --list > "$RUNNER_TEMP/tests.txt"
- uses: vixygrey/hedgewitch@<sha> # v<version>, from v0.2.0
  with:
    tests: ${{ runner.temp }}/tests.txt                 # for anchored specs
    base: origin/${{ github.base_ref }}                # on pull requests
```

The Action installs the release binary its commit names, runs it only if it matches the SHA-256 that commit carries, and needs no token and no Rust.
It runs on Linux, on x86-64 or arm64.

Each release carries static Linux binaries for x86-64 and arm64, built by GitHub Actions from a signed tag ([releases](docs/decisions/releases.md)), on the [Releases](https://github.com/vixygrey/hedgewitch/releases) page.

Download the archive for your machine and `SHA256SUMS` from the release, then check both before unpacking:

```sh
sha256sum --check --ignore-missing SHA256SUMS
gh attestation verify hedgewitch-v<version>-x86_64-unknown-linux-musl.tar.gz --repo vixygrey/hedgewitch
```

The attestation shows the archive was built by this repository's release workflow, from the tagged commit.
`gh attestation verify` exits 0 when it verifies; add `--format json` to see the workflow, tag, and commit it names.

To build from source, with Rust 1.100 or newer:

```sh
cargo install --locked --git https://github.com/vixygrey/hedgewitch hedgewitch
```

macOS binaries and Homebrew ([#69](https://github.com/vixygrey/hedgewitch/issues/69)), and `cargo install hedgewitch` from crates.io ([#70](https://github.com/vixygrey/hedgewitch/issues/70)), aren't available yet.
No curl-pipe-to-shell installer.

## Contributing

Start with [CONTRIBUTING.md](CONTRIBUTING.md).
[AGENTS.md](AGENTS.md) has the full rules and the checks, and the decision records in [docs/decisions/](docs/decisions/) say why Hedgewitch works the way it does.

## Part of the estate

Hedgewitch keeps the grounds. Elsewhere on the estate: [Gildframe](https://github.com/vixygrey/gildframe) 🖼️ paints the portraits, and [Wyrdleaf](https://github.com/vixygrey/wyrdleaf) 📖 keeps the library.

## Licence

[MIT](LICENSE).
