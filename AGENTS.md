# AGENTS.md

Guidance for AI coding agents working in this repository.
People should start with the [README](README.md), [CONTRIBUTING.md](CONTRIBUTING.md), and the decision records in [docs/decisions/](docs/decisions/); this file is the short version for agents.

## What this project is

Hedgewitch is a Rust command-line tool that checks every repository you own for stale dependencies, leftover files, and descriptions that have drifted from the house style, and turns what it finds into pull requests for you to review. It can also retire a project on purpose: a final release, a note saying why, and an archive.

**Current status: released.** The [README](README.md) says what works and what doesn't yet.

## Read before you change anything

| If you are changing... | Read first |
| :--- | :--- |
| Anything | The index in [docs/decisions/](docs/decisions/), and the estate-wide rules in [Muniment's decision records](https://github.com/vixygrey/muniment/tree/main/docs/decisions) |
| A design choice | The relevant record in [docs/decisions/](docs/decisions/) |
| `src/gh.rs`, `src/cache.rs`, or how Hedgewitch reaches GitHub and repositories | [reading-repositories](docs/decisions/reading-repositories.md) |
| `src/grounds.rs` or the grounds file's format | [grounds-file](docs/decisions/grounds-file.md) and [dependencies](docs/decisions/dependencies.md) |
| `src/walk.rs`, `src/report.rs`, `src/terminal.rs`, or `schema/` | [walk-report](docs/decisions/walk-report.md), and the requirements in [walk](docs/specs/walk.md) |
| `src/drift.rs`, or the grounds file's `drift` | [walk-report](docs/decisions/walk-report.md), [shared-files](docs/decisions/shared-files.md), and the requirements in [drift](docs/specs/drift.md) |
| `src/slow_roots.rs` | [slow-roots](docs/decisions/slow-roots.md), and the requirements in [walk](docs/specs/walk.md) |
| `src/overgrowth.rs`, `src/npm.rs`, or `src/flake_inputs.rs` | [cargo-overgrowth](docs/decisions/cargo-overgrowth.md), [javascript-overgrowth](docs/decisions/javascript-overgrowth.md), [stale-flake-inputs](docs/decisions/stale-flake-inputs.md), and the requirements in [overgrowth](docs/specs/overgrowth.md) |
| `src/branches.rs` | [merged-branches](docs/decisions/merged-branches.md), [prune](docs/decisions/prune.md), and the requirements in [branches](docs/specs/branches.md) |
| `src/vcs.rs`, `src/prune.rs`, `src/press.rs`, or anything that writes to a repository | [writing-changes](docs/decisions/writing-changes.md), [prune](docs/decisions/prune.md), [press](docs/decisions/press.md), the requirements in [prune](docs/specs/prune.md) and [press](docs/specs/press.md), and the scope in [SECURITY.md](SECURITY.md) |
| `src/tend.rs`, `src/migrate.rs`, `src/requirements.rs`, `src/matrix.rs`, or the formats they check | [tend](docs/decisions/tend.md), [tend-migrate](docs/decisions/tend-migrate.md), [spec-checks](docs/decisions/spec-checks.md), [traceability-matrix](docs/decisions/traceability-matrix.md), the requirements in [tend](docs/specs/tend.md), [migrate](docs/specs/migrate.md), [specs](docs/specs/specs.md), [anchored-specs](docs/specs/anchored-specs.md), [requirement-ids](docs/specs/requirement-ids.md), and [requirement-metadata](docs/specs/requirement-metadata.md), and Muniment's [decision-records](https://github.com/vixygrey/muniment/blob/main/docs/decisions/decision-records.md) and [specs](https://github.com/vixygrey/muniment/blob/main/docs/decisions/specs.md) |
| `src/threats.rs`, `src/glossary.rs`, `src/vectors.rs`, `src/status.rs`, `src/placement.rs`, or `src/design.rs` | [tend](docs/decisions/tend.md); the records [threat-model-checks](docs/decisions/threat-model-checks.md), [glossary-checks](docs/decisions/glossary-checks.md), [vector-checks](docs/decisions/vector-checks.md), [status-checks](docs/decisions/status-checks.md), [document-placement](docs/decisions/document-placement.md), and [design-document-checks](docs/decisions/design-document-checks.md); the requirements in [threat-models](docs/specs/threat-models.md), [glossaries](docs/specs/glossaries.md), [vectors](docs/specs/vectors.md), [status](docs/specs/status.md), [placement](docs/specs/placement.md), and [design-documents](docs/specs/design-documents.md); and the Muniment record each one names |
| `src/history.rs` | [tend](docs/decisions/tend.md); the record [spec-history](docs/decisions/spec-history.md); the requirements in [history](docs/specs/history.md); and Muniment's [releases](https://github.com/vixygrey/muniment/blob/main/docs/decisions/releases.md) record |
| `src/history_lines.rs` | [tend](docs/decisions/tend.md); the record [history-line-checks](docs/decisions/history-line-checks.md); the requirements in [history-lines](docs/specs/history-lines.md); and Muniment's [record-format](https://github.com/vixygrey/muniment/blob/main/docs/decisions/record-format.md) record |
| `src/touched.rs` | [tend](docs/decisions/tend.md); the record [touched-tests](docs/decisions/touched-tests.md); and the requirements in [touched-tests](docs/specs/touched-tests.md) |
| `src/audited.rs`, `src/adopt.rs` | [tend](docs/decisions/tend.md); the record [audited-profile-checks](docs/decisions/audited-profile-checks.md); the requirements in [audited](docs/specs/audited.md) and [adopt](docs/specs/adopt.md); and Muniment's [audited-profile](https://github.com/vixygrey/muniment/blob/main/docs/decisions/audited-profile.md) record |
| `src/evidence.rs`, `src/reviews.rs`, `src/markers.rs` | [walk-report](docs/decisions/walk-report.md); the record [walk-document-reports](docs/decisions/walk-document-reports.md); and the requirements in [walk-documents](docs/specs/walk-documents.md) |
| `.github/workflows/release.yml`, `action.yml`, `.github/scripts/`, `.github/estate.txt`, or how Hedgewitch is released | [releases](docs/decisions/releases.md) and [github-action](docs/decisions/github-action.md) |
| Any user-facing text, command output, or wording a model reads | The [Theme rules](#theme-rules) below and [.assets/BRAND.md](.assets/BRAND.md) |
| Commits, branches, or pull requests | [CONTRIBUTING.md](CONTRIBUTING.md#version-control) |

Add a row whenever a decision record governs a specific area of the code.

## Document hierarchy

Documents are layered, and a derived document never contradicts its source.

1. `docs/decisions/<topic>.md`, and the estate-wide records in Muniment: the decisions, recorded only above the threshold in Muniment's [decision-records](https://github.com/vixygrey/muniment/blob/main/docs/decisions/decision-records.md), and rewritten in place with a dated History line once the issue approves the new text.
2. `docs/specs/<spec>.md`: each requirement with the test or check that shows it, in Muniment's [specs](https://github.com/vixygrey/muniment/blob/main/docs/decisions/specs.md) format.
3. Everything else, the code included.

Change the source first, and every derived document in the same change.
Write as [CONTRIBUTING.md](CONTRIBUTING.md#writing-style) says, with one sentence per line.

## What a change needs

| Change | What it needs |
| :--- | :--- |
| Wording that changes no meaning, or a dependency or tool update | A pull request |
| A fix or refactor that keeps the intended behavior | A pull request, after an issue only if it needs discussion |
| A new or changed requirement or decision record | An issue, its text approved there, then the pull request |

This is Muniment's [approval](https://github.com/vixygrey/muniment/blob/main/docs/decisions/approval.md) record.
File an issue with the form that fits: Grievance (bug report), Petition (feature request), or Writ (planned work), and put proposed record or requirement text in its "Proposed decision and requirement changes" field.
Start no code before an approval the change needs.

## Theme rules

Hedgewitch is a room in the estate, the shared theme across [vixygrey](https://github.com/vixygrey)'s repositories; each repository is a room in it.
Where the theme may and may not appear is set once for every room, in the [Theme rules](https://github.com/vixygrey/muniment/blob/main/.assets/BRAND.md#theme-rules) of the estate's master guide, which Muniment keeps (Muniment's [brand-guide](https://github.com/vixygrey/muniment/blob/main/docs/decisions/brand-guide.md)).
Follow them, and change them in the master guide, never with a copy here.
If Hedgewitch adopts stricter rules of its own, record them in a decision record and list them here.

## Do it right the first time

The correct solution is the only acceptable one, however much work it takes.

- Fix the root cause. No hacks, workarounds, or `TODO` that papers over a known problem; out-of-scope work gets its own issue.
- Never silence a signal: no skipped or weakened tests, lints, CI checks, or compiler warnings. A suppressed lint says why the lint is wrong in that place.
- Never swallow an error.
- Code never detects or bends around a test.
- If the right fix conflicts with a decision record, stop, propose the record's new text in the issue, and wait for approval.
- If the right fix is bigger than the task, say so and get agreement, rather than ship a smaller workaround.

## Version control

[CONTRIBUTING.md](CONTRIBUTING.md#version-control) has the full rules. The ones agents break most:

- Branch from the latest `origin/main` as `<type>/<issue-number>-<short-slug>`, and rebase on it; never merge `main` into a branch, or use GitHub's **Update branch** button.
- Sign every commit, and never skip the hooks with `--no-verify`.
- One logical change per commit, each one building and passing on its own, as a [Conventional Commit](https://www.conventionalcommits.org/en/v1.0.0/) with a `Refs: #N` footer when there is an issue.
- Never commit secrets, credentials, or build output.
- A pull request's body follows the template, with "None." under a heading rather than deleting it. The maintainer merges.

## GitHub CLI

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
hedgewitch tend       # decision records and specs, with the Hedgewitch release CI pins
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
