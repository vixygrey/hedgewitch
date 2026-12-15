# AGENTS.md

Guidance for AI coding agents working in this repository.
People should start with the [README](README.md), [CONTRIBUTING.md](CONTRIBUTING.md), and the decision records in [docs/decisions/](docs/decisions/); this file is the short version for agents.

## What this project is

Hedgewitch is a Rust command-line tool that checks every repository you own for stale dependencies, leftover files, and descriptions that have drifted from the house style, and turns what it finds into pull requests for you to review. It can also retire a project on purpose: a final release, a note saying why, and an archive.

**Current status: early development.**
`hedgewitch walk` works, reporting leavings, drift, overgrowth in Cargo, pnpm, and npm projects and flake inputs, slow roots, and bare soil; `hedgewitch prune` cuts leavings; and `hedgewitch press` retires a repository. `walk --build` confirms unused crates with the compiler. Other kinds of cut are specified in the README and the issues, and not built yet.
The accepted decisions are in [docs/decisions/](docs/decisions/).
Update this section as soon as that stops being true.

## Read before you change anything

| If you are changing... | Read first |
| :--- | :--- |
| Anything | The index in [docs/decisions/](docs/decisions/) |
| A design choice | The relevant record in [docs/decisions/](docs/decisions/) |
| `src/gh.rs`, `src/cache.rs`, or how Hedgewitch reaches GitHub and repositories | [ADR-0003](docs/decisions/0003-reading-the-estate.md) and [ADR-0008](docs/decisions/0008-clone-cache.md) |
| `src/grounds.rs` or the grounds file's format | [ADR-0007](docs/decisions/0007-grounds-file.md) and [ADR-0002](docs/decisions/0002-dependencies-and-libraries.md) |
| `src/walk.rs`, `src/report.rs`, `src/terminal.rs`, or `schema/` | [ADR-0006](docs/decisions/0006-json-report-schema.md) and [ADR-0009](docs/decisions/0009-what-walk-reports.md) |
| `src/slow_roots.rs` | [ADR-0010](docs/decisions/0010-slow-roots.md) |
| `src/overgrowth.rs` | [ADR-0005](docs/decisions/0005-detecting-overgrowth.md), [ADR-0011](docs/decisions/0011-overgrowth-scope.md), and [ADR-0016](docs/decisions/0016-walk-build.md) |
| `src/flake_inputs.rs` | [ADR-0014](docs/decisions/0014-stale-flake-inputs.md) |
| `src/npm.rs` | [ADR-0011](docs/decisions/0011-overgrowth-scope.md) and [ADR-0015](docs/decisions/0015-javascript-overgrowth.md) |
| `src/vcs.rs`, `src/prune.rs`, `src/press.rs`, or anything that writes to a repository | [ADR-0004](docs/decisions/0004-writing-changes.md), [ADR-0012](docs/decisions/0012-prune-mechanics.md), [ADR-0013](docs/decisions/0013-press-mechanics.md), and the scope in [SECURITY.md](SECURITY.md) |
| Any user-facing text, command output, or wording a model reads | The [Theme rules](#theme-rules) below and [.assets/BRAND.md](.assets/BRAND.md) |

Add a row whenever a decision record governs a specific area of the code.

## Document hierarchy

Documents are layered; derived documents must never contradict their sources.

1. `docs/decisions/NNNN-*.md`: design decisions. **Never edit an accepted decision's substance.** Write a new record that supersedes it, and mark the old one `Superseded by ADR-NNNN`.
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
- **Fix the design when the design is wrong.** If the right solution conflicts with a decision record, stop, write a new record first, then implement.
- **If the right fix is bigger than the task, say so.** Stop, explain what the correct solution requires, and get agreement to widen the scope. Do not ship a smaller workaround in its place.
- Effort, time, and the size of a diff are never reasons to choose a lesser solution. When in doubt, ask rather than compromise.

## Version control

Use [Jujutsu](https://jj-vcs.github.io/jj/) (`jj`) by default, and fall back to `git` only for what jj can't do.
The repository is colocated: `.jj/` and `.git/` sit side by side, so GitHub and every git tool see an ordinary git repository, and jj picks up anything done with `git` on its next command.
The rules below hold whichever tool makes the commit.

### Commands

| Step | jj (default) | git (fallback) |
| :--- | :--- | :--- |
| Start work from the latest `main` | `jj git fetch`, then `jj new main@origin` | `git fetch`, then `git switch -c <branch> origin/main` |
| Write the commit message | `jj describe -m "<message>"` | `git commit -m "<message>"` |
| Start the next commit | `jj new` | Stage and commit again |
| Name the branch | `jj bookmark create <branch> -r <commit>` | Named when created, above |
| Stay current with `main` | `jj git fetch`, then `jj rebase -o main@origin` | `git fetch`, then `git rebase origin/main` |
| Fold a fix into an earlier commit | `jj absorb`, or `jj squash --into <commit>` | `git commit --fixup <commit>`, then `git rebase --autosquash origin/main` |
| Push the branch | `jj push --bookmark <branch>` | `git push -u origin <branch>` |
| Find the commit that broke something | `jj bisect run --range <good>..<bad> -- <test command>` | `git bisect run <test command>` |

jj doesn't read git's configuration, so it needs your identity and signing key in its own (`jj config edit --user`):

```toml
[user]
name = "Your Name"
email = "you@example.com"  # the email GitHub verifies your signatures against

[signing]
behavior = "drop"  # don't sign while working: jj rewrites commits on almost every command
backend = "ssh"    # or "gpg"
key = "/path/to/your-signing-key.pub"

[revsets]
git-sign-on-push = "~signed() & mine()"

[working-copy]
eol-conversion = "input"  # store text with LF line endings, as .gitattributes asks git to
```

With this, `jj git push` signs every unsigned commit of yours before it leaves the machine, so every commit that reaches GitHub is signed.
Commits made with git are signed by git's own settings, as before.
To check signatures locally, set `signing.backends.ssh.allowed-signers` to the same allowed-signers file as git's `gpg.ssh.allowedSignersFile`.
Push with `jj push`, never plain `jj git push`.
`jj push` is the estate's alias: it runs this repository's pre-push hooks from `.pre-commit-config.yaml`, which scan the commits being pushed for secrets with gitleaks, and then runs `jj git push` with the same arguments.
Hallow's jj configuration provides it; on a machine Hallow doesn't manage, copy it from Hallow's `dotfiles/.config/jj/conf.d/estate.toml`.
With git, install the hooks once, so they scan staged changes before each commit and the commits being pushed before each push: `pre-commit install --hook-type pre-commit --hook-type pre-push`.
`eol-conversion` applies only to files jj reads after it is set, so set it before creating or cloning a repository.

### Trunk-based development

- `main` is the trunk. It is always releasable: it builds, every test passes, and the docs are consistent.
- All work happens on short-lived branches (bookmarks, in jj) cut from the latest `main`, merged back within a day or two.
- Name branches `<type>/<issue-number>-<short-slug>`, for example `feat/12-config-loader` or `docs/15-install-guide`.
- Rebase on `main` to stay current; never merge `main` into a branch.
- Every change lands through a pull request, without squashing, so each atomic commit reaches `main` intact.
  The `Land` workflow lands it, never GitHub's merge button, as [Pull requests](#pull-requests) describes.
- Every commit is signed with a key on its author's GitHub account, whichever tool makes it.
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

### Pull requests

- **Title:** a Conventional Commit summary.
- **Body:** `Closes #N`; what changed and why; the decision records affected; how it was verified (tests, lint, manual checks); any follow-up issues opened. The pull request template has a heading for each.
- **Size:** small enough to review in one sitting.
- **Land** with the `Land` workflow, which pushes the pull request's head commit to `main` as a fast-forward, so the commits keep their hashes and their authors' signatures:
  1. Rebase the branch on the current `main`, and wait for every required check to pass on its head commit.
  2. Start `Land` from `main`, in the Actions tab or with `gh workflow run land.yml --ref main -f pull-request=<number>`.
  3. Its `check` job runs `quickening land-check <number>`, which refuses the pull request, saying what to do next, unless every rule on `main` holds for it.
  4. The maintainer approves the `push` job, which pushes the checked commit with the `land` environment's deploy key.
     GitHub marks the pull request merged and closes its issue.
- **Why a workflow.** GitHub's "Rebase and merge" rewrites each commit and can't sign the result, and "Squash and merge" signs with GitHub's key and lands one commit in place of the atomic ones.
  A fast-forward push needs a bypass, and only the deploy key holds one, because a bypass held by an account goes with every credential that acts as it.
- **The cost.** `land-check` stands in for every rule the deploy key bypasses, so it refuses any rule or setting it can't verify, and a new rule on `main` blocks landing until `land-check` verifies it.
  Anyone who can approve the `push` job, or add a deploy key, can still put a commit on `main`; both stay with the maintainer.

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
```

Run all four before every pull request; the CI workflow in `.github/workflows/ci.yml` runs the same commands on every pull request and every push to `main`.

- Dependencies are allowed when justified, with the reason beside each in `Cargo.toml` or in an ADR, and `cargo deny check` enforces `deny.toml`: allowed licences, no advisories or yanked crates, no duplicate versions, crates.io only ([ADR-0002](docs/decisions/0002-dependencies-and-libraries.md)).
- Rust 2024 edition. `rust-toolchain.toml` pins the Rust release the project builds with, and Dependabot moves it to each new stable release. `Cargo.toml`'s `rust-version` is the oldest Rust the project supports; raise it only when the code needs a newer release.
- Every error is typed and carries what happened, why, and what to do next.
- No `unwrap()` or `expect()` outside tests, except for invariants documented in a comment.
- An `#[allow(...)]` needs a comment explaining why the lint is wrong in that exact place.
- Where the project works with git, shell out to `git` for anything git decides, so it agrees with the user's git.

## When you're unsure

- If a request conflicts with an accepted decision, stop and say so instead of quietly diverging.
- If a feature might fall outside the project's scope, ask before building it.
- Prefer a smaller, complete change over a larger, partial one, but never a smaller incorrect one.
