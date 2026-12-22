# AGENTS.md

Guidance for AI coding agents working in this repository.
People should start with the [README](README.md), [CONTRIBUTING.md](CONTRIBUTING.md), and the decision records in [docs/decisions/](docs/decisions/); this file is the short version for agents.

## What this project is

Hedgewitch is a Rust command-line tool that checks every repository you own for stale dependencies, leftover files, and descriptions that have drifted from the house style, and turns what it finds into pull requests for you to review. It can also retire a project on purpose: a final release, a note saying why, and an archive.

**Current status: early development.**
`hedgewitch walk` works, reporting leavings, drift, overgrowth in Cargo, pnpm, and npm projects and flake inputs, slow roots, and bare soil; `hedgewitch prune` cuts leavings; and `hedgewitch press` retires a repository. `walk --build` confirms unused crates with the compiler. `hedgewitch tend` checks a repository's decision records, their index, and its requirement areas from inside its checkout, and `tend --migrate` drafts topic files from numbered records; `action.yml` runs `tend` in other repositories' CI. Other kinds of cut are specified in the README and the issues, and not built yet.
The accepted decisions are in [docs/decisions/](docs/decisions/).
Update this section as soon as that stops being true.

## Read before you change anything

| If you are changing... | Read first |
| :--- | :--- |
| Anything | The index in [docs/decisions/](docs/decisions/), and the estate-wide rules in [Muniment's decision records](https://github.com/vixygrey/muniment/tree/main/docs/decisions) |
| A design choice | The relevant record in [docs/decisions/](docs/decisions/) |
| `src/gh.rs`, `src/cache.rs`, or how Hedgewitch reaches GitHub and repositories | [reading-repositories](docs/decisions/reading-repositories.md) |
| `src/grounds.rs` or the grounds file's format | [grounds-file](docs/decisions/grounds-file.md) and [dependencies](docs/decisions/dependencies.md) |
| `src/walk.rs`, `src/report.rs`, `src/terminal.rs`, or `schema/` | [walk-report](docs/decisions/walk-report.md), and the requirements in [walk](docs/requirements/walk.md) |
| `src/drift.rs`, or the grounds file's `drift` | [walk-report](docs/decisions/walk-report.md), [shared-files](docs/decisions/shared-files.md), and the requirements in [drift](docs/requirements/drift.md) |
| `src/slow_roots.rs` | [slow-roots](docs/decisions/slow-roots.md), and the requirements in [walk](docs/requirements/walk.md) |
| `src/overgrowth.rs`, `src/npm.rs`, or `src/flake_inputs.rs` | [cargo-overgrowth](docs/decisions/cargo-overgrowth.md), [javascript-overgrowth](docs/decisions/javascript-overgrowth.md), [stale-flake-inputs](docs/decisions/stale-flake-inputs.md), and the requirements in [overgrowth](docs/requirements/overgrowth.md) |
| `src/branches.rs` | [merged-branches](docs/decisions/merged-branches.md), [prune](docs/decisions/prune.md), and the requirements in [branches](docs/requirements/branches.md) |
| `src/vcs.rs`, `src/prune.rs`, `src/press.rs`, or anything that writes to a repository | [writing-changes](docs/decisions/writing-changes.md), [prune](docs/decisions/prune.md), [press](docs/decisions/press.md), the requirements in [prune](docs/requirements/prune.md) and [press](docs/requirements/press.md), and the scope in [SECURITY.md](SECURITY.md) |
| `src/tend.rs`, `src/migrate.rs`, `src/requirements.rs`, `src/matrix.rs`, or the formats they check | [tend](docs/decisions/tend.md), [tend-migrate](docs/decisions/tend-migrate.md), [requirement-area-checks](docs/decisions/requirement-area-checks.md), [traceability-matrix](docs/decisions/traceability-matrix.md), the requirements in [tend](docs/requirements/tend.md), [requirement-areas](docs/requirements/requirement-areas.md), [requirement-ids](docs/requirements/requirement-ids.md), and [requirement-metadata](docs/requirements/requirement-metadata.md), and Muniment's [decision-records](https://github.com/vixygrey/muniment/blob/main/docs/decisions/decision-records.md) and [requirement-areas](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-areas.md) |
| `src/threats.rs`, `src/glossary.rs`, `src/vectors.rs`, `src/status.rs`, `src/placement.rs`, or `src/design.rs` | [tend](docs/decisions/tend.md); the records [threat-model-checks](docs/decisions/threat-model-checks.md), [glossary-checks](docs/decisions/glossary-checks.md), [vector-checks](docs/decisions/vector-checks.md), [status-checks](docs/decisions/status-checks.md), [document-placement](docs/decisions/document-placement.md), and [design-document-checks](docs/decisions/design-document-checks.md); the requirements in [threat-models](docs/requirements/threat-models.md), [glossaries](docs/requirements/glossaries.md), [vectors](docs/requirements/vectors.md), [status](docs/requirements/status.md), [placement](docs/requirements/placement.md), and [design-documents](docs/requirements/design-documents.md); and the Muniment record each one names |
| `src/history.rs` | [tend](docs/decisions/tend.md); the record [spec-history](docs/decisions/spec-history.md); the requirements in [history](docs/requirements/history.md); and Muniment's [releases](https://github.com/vixygrey/muniment/blob/main/docs/decisions/releases.md) record |
| `src/history_lines.rs` | [tend](docs/decisions/tend.md); the record [history-line-checks](docs/decisions/history-line-checks.md); the requirements in [history-lines](docs/requirements/history-lines.md); and Muniment's [record-format](https://github.com/vixygrey/muniment/blob/main/docs/decisions/record-format.md) record |
| `src/touched.rs` | [tend](docs/decisions/tend.md); the record [touched-tests](docs/decisions/touched-tests.md); and the requirements in [touched-tests](docs/requirements/touched-tests.md) |
| `src/audited.rs`, `src/adopt.rs` | [tend](docs/decisions/tend.md); the record [audited-profile-checks](docs/decisions/audited-profile-checks.md); the requirements in [audited](docs/requirements/audited.md) and [adopt](docs/requirements/adopt.md); and Muniment's [audited-profile](https://github.com/vixygrey/muniment/blob/main/docs/decisions/audited-profile.md) record |
| `src/evidence.rs`, `src/reviews.rs`, `src/markers.rs` | [walk-report](docs/decisions/walk-report.md); the record [walk-document-reports](docs/decisions/walk-document-reports.md); and the requirements in [walk-documents](docs/requirements/walk-documents.md) |
| `.github/workflows/release.yml`, `action.yml`, `.github/scripts/`, `.github/estate.txt`, or how Hedgewitch is released | [releases](docs/decisions/releases.md) and [github-action](docs/decisions/github-action.md) |
| Any user-facing text, command output, or wording a model reads | The [Theme rules](#theme-rules) below and [.assets/BRAND.md](.assets/BRAND.md) |

Add a row whenever a decision record governs a specific area of the code.

## Document hierarchy

Documents are layered; derived documents must never contradict their sources.

1. `docs/decisions/<topic>.md`, and the estate-wide records in Muniment: design decisions, recorded only above the threshold in Muniment's [decision-records](https://github.com/vixygrey/muniment/blob/main/docs/decisions/decision-records.md).
   **A changed decision is rewritten in place**, after the maintainer approves its decision paragraph in the issue, with a dated History line that links the last commit holding the old text.
   Requirements, where an area needs them, live in `docs/requirements/<area>.md` (Muniment's [requirement-areas](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-areas.md)).
2. Everything else: the other documents and the code.

Behavior changes start in the documents. Code follows.
When you change a source document, update every derived document **in the same change**.

## Writing style

- **One sentence per line** in prose, so diffs stay readable.
- State targets as targets and measurements as measurements. Never present an unmeasured figure as a result.
- Put costs and limitations next to the feature they belong to. Be candid about weak spots.
- Plain, direct language. Avoid "magic", "seamless", "simply", "just", and "AI-powered".
- Every themed word has a plain meaning nearby, and the [Theme rules](#theme-rules) below decide where the theme may appear.

## Theme rules

Hedgewitch is a room in the estate, the shared theme across [vixygrey](https://github.com/vixygrey)'s repositories; each repository is a room in it.
Where the theme may and may not appear is set once for every room, in the [Theme rules](https://github.com/vixygrey/vixygrey/blob/main/.assets/BRAND.md#theme-rules) of the estate's master guide.
Follow them, and change them in the master guide, never with a copy here.
If Hedgewitch adopts stricter rules of its own, record them in a decision record and list them here.

## Do it right the first time

Quality is not traded for speed or effort in this repository.
The correct solution is the only acceptable solution, however much work it takes.

- **No hacks, workarounds, or shortcuts.** Fix the root cause, not the symptom.
- **No deferred correctness.** Do not leave `TODO`, `FIXME`, or "temporary" code that papers over a known problem. If something is out of scope, it gets its own issue, and the current change stays correct without it.
- **Never silence a signal.** Do not disable, skip, or weaken tests, lints, CI checks, or compiler warnings to get a change through. A suppressed lint needs a comment explaining why the lint is wrong in that exact place.
- **Never swallow errors.** No ignored results, empty catch-alls, or fallbacks that hide a failure.
- **No special cases to pass a test.** Tests verify behavior; code never detects or bends around them.
- **Fix the design when the design is wrong.** If the right solution conflicts with a decision record, stop, change the record first, then implement.
- **If the right fix is bigger than the task, say so.** Stop, explain what the correct solution requires, and get agreement to widen the scope. Do not ship a smaller workaround in its place.
- Effort, time, and the size of a diff are never reasons to choose a lesser solution. When in doubt, ask rather than compromise.

## Version control

Use `git`, and no other version control tool.

### Commands

| Step | Command |
| :--- | :--- |
| Start work from the latest `main` | `git fetch`, then `git switch -c <branch> --no-track origin/main` |
| Commit | Stage the change, then `git commit` |
| Stay current with `main` | `git fetch`, then `git rebase origin/main` |
| Fold a fix into an earlier commit | `git commit --fixup <commit>`, then `git rebase --autosquash origin/main` |
| Push the branch | `git push -u origin <branch>` |
| Push it again after a rebase | `git push --force-with-lease` |
| Find the commit that broke something | `git bisect start <bad> <good>`, then `git bisect run <test command>` |

Every commit must be signed, so set up signing once on each machine (`git config --global --edit`):

```gitconfig
[user]
    name = Your Name
    email = you@example.com  # the email GitHub verifies your signatures against
    signingkey = /path/to/your-signing-key.pub

[gpg]
    format = ssh  # or "openpgp"

[commit]
    gpgsign = true

[tag]
    gpgsign = true
```

Install the hooks once in each clone, before the first commit: `pre-commit install --hook-type pre-commit --hook-type pre-push`.
They scan staged changes before each commit, and the commits being pushed before each push, for secrets with gitleaks.
Cloning doesn't install them, and without them nothing scans on your machine.
Never skip them with `--no-verify`.

### Trunk-based development

- `main` is the trunk. It is always releasable: it builds, every test passes, and the docs are consistent.
- All work happens on short-lived branches cut from the latest `main`, merged back within a day or two.
- Name branches `<type>/<issue-number>-<short-slug>`, for example `feat/12-config-loader` or `docs/15-install-guide`.
- Rebase on `main` to stay current; never merge `main` into a branch.
- Every change lands through a pull request, without squashing, so each atomic commit reaches `main` intact.
  It lands as a merge commit of a branch that is up to date with `main`, as [Pull requests](#pull-requests) describes.
- Every commit is signed with a key on its author's GitHub account.
- Unfinished capabilities stay unwired from user-facing surfaces (not registered as commands, tools, or config keys) until they are done.

### Issue before code

Every change, including documentation, starts with a GitHub issue.

1. **Open or find the issue first.** File it with the form that fits: Grievance (bug report), Petition (feature request), or Writ (planned work). It states the problem, why it matters, the acceptance criteria, and the decision records it touches.
2. **Agree on the approach** in the issue when the change involves a design choice, before writing code.
3. **Branch from `main`** using the issue number in the branch name.
4. **Link everything back:** commits reference the issue in a `Refs: #N` footer, and the pull request closes it with `Closes #N`.

If you cannot create or find an issue, stop and ask a human to create one. Do not start the work without it.
The one exception is Dependabot's update pull requests, which describe themselves.

### Atomic commits

- One logical change per commit. Every commit builds, passes lint, and passes all tests on its own, so bisecting always works.
- Documents and the code that implements them go in the same commit when they change together.
- Separate refactors from behavior changes: the refactor commit first, then the change.
- Fold fixes into the commit they belong to before opening a pull request, so no `wip` or `address review` commits reach `main`.
- Never commit secrets, credentials, or generated build output.

### Conventional Commits

Follow [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/):

```text
<type>(<optional scope>): <imperative summary, lowercase, no period>

<body: what changed and why, wrapped at 72 columns>

Refs: #<issue>
```

- **Types:** `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `build`, `ci`, `chore`, `revert`, and `sec` for a change made for security, such as a fix for a vulnerability or a hardening.
- **Scopes:** a package or component, or a document area such as `adr` or `docs`.
- **Breaking changes:** add `!` after the type or scope, and a `BREAKING CHANGE:` footer describing the migration.
- **Merge commits** keep GitHub's default message, "Merge pull request #N from <branch>", and are the one exception: changelog tools skip them, so each change is counted once, from its own commits.

### Pull requests

- **Title:** a Conventional Commit summary.
- **Body:** `Closes #N`; what changed and why; the decision records affected; how it was verified (tests, lint, manual checks); any follow-up issues opened. The pull request template has a heading for each.
- **Size:** small enough to review in one sitting.
- **Land** with GitHub's **Create a merge commit** button, the only merge method the repository allows:
  1. Rebase the branch on the current `main`, so the merge commit holds the same files CI tested.
     Never use the **Update branch** button to merge `main` into the branch.
  2. Wait for every required check to pass on the head commit.
  3. The maintainer merges it, with GitHub's default message.
     The branch's commits land unchanged, with their hashes and their authors' signatures, and GitHub signs the merge commit.
- **Why merge commits.** GitHub's "Rebase and merge" rewrites each commit and can't sign the result, and "Squash and merge" signs with GitHub's key and lands one commit in place of the atomic ones.
  A merge commit keeps both, with no bypass of the rules on `main`, so GitHub enforces every one of them.
- **The cost.** History on `main` isn't linear.
  Use `git log --first-parent` to see one line for each pull request, and `git bisect --first-parent` to find the pull request that broke something before the commit.
  The rules on `main` can't refuse merge commits, so the `Checks` job refuses a pull request that contains one.

### GitHub CLI

These `gh` commands run without asking first:

- every `gh issue` command except `gh issue delete` and `gh issue transfer`;
- `gh pr create`, `gh pr checkout`, `gh pr status`, `gh pr checks`, `gh pr view`, and `gh pr list`;
- `gh run list`, `gh run watch`, and `gh run view`.

Every other `gh` command needs the user's approval, each time, before it runs: for example `gh pr merge`, `gh pr edit`, `gh pr comment`, `gh issue delete`, `gh repo`, `gh release`, and `gh api`.
Say what the command will do and wait for a yes; approval for one command never covers the next.

## Rust checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo deny check
hedgewitch tend       # decision records and requirement areas, with the Hedgewitch release CI pins
```

Run all five before every pull request; the CI workflow in `.github/workflows/ci.yml` runs the same commands on every pull request and every push to `main`.

- Dependencies are allowed when justified, with the reason beside each in `Cargo.toml` or in a decision record, and `cargo deny check` enforces `deny.toml`: allowed licences, no advisories or yanked crates, no duplicate versions, crates.io only ([dependencies](docs/decisions/dependencies.md)).
- Rust 2024 edition. `rust-toolchain.toml` pins the Rust release the project builds with, and Dependabot moves it to each new stable release. `Cargo.toml`'s `rust-version` is the oldest Rust the project supports; raise it only when the code needs a newer release.
- Every error is typed and carries what happened, why, and what to do next.
- No `unwrap()` or `expect()` outside tests, except for invariants documented in a comment.
- An `#[allow(...)]` needs a comment explaining why the lint is wrong in that exact place.
- Where the project works with git, shell out to `git` for anything git decides, so it agrees with the user's git.

## Releasing

1. In a pull request, set `version` in `Cargo.toml` to the new version, run `cargo check` so `Cargo.lock` follows, and set `HEDGEWITCH_VERSION` in `action.yml` to match.
   The release workflow's `Action` job then fails, printing the SHA-256 of each binary it built: set `action.yml`'s checksums to them in a second commit.
   Its next run must reproduce them ([github-action](docs/decisions/github-action.md)).
2. Once it has landed, tag the merge commit on `main` with a signed, annotated tag whose message is the release notes: `git tag --sign v<version> <commit>`.
3. Push the tag alone: `git push origin v<version>`.
   `.github/workflows/release.yml` checks the tag, builds, checks the builds reproduce `action.yml`'s checksums, and publishes the release ([releases](docs/decisions/releases.md)).

A tag the workflow refuses publishes nothing: delete it (`git push origin :refs/tags/v<version>`, then `git tag -d v<version>`), fix what it named, and tag again.

## When you're unsure

- If a request conflicts with an accepted decision, stop and say so instead of quietly diverging.
- If a feature might fall outside the project's scope, ask before building it.
- Prefer a smaller, complete change over a larger, partial one, but never a smaller incorrect one.
