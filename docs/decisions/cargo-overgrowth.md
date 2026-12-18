---
status: accepted
date: 2026-12-18
area: overgrowth
scope: repo
---

# Cargo overgrowth

Cargo overgrowth comes from cargo update --dry-run, run from outside the checkout on each committed Cargo.lock's direct dependencies, and a static scan for unused crates, with the compiler only under walk --build, rather than always compiling. Walks stay quick and run no repository code. The cost is possibly unused findings that the compiler would clear.

## Decision

- A **Cargo project** is a directory with a committed `Cargo.lock` and `Cargo.toml`, with its workspace members; a manifest no lockfile covers is noted.
- **Outdated** comes from `cargo update --dry-run --verbose`: one finding per direct registry dependency behind, with its current, newest compatible, and newest versions; indirect updates are counted in a note.
- **Possibly unused** comes from scanning each package's `.rs` files for the crate's name, labelled with its method.
- **`walk --build`** replaces the scan with the compiler's verdict, from `cargo check`; without it, no repository's code runs.
- Cargo runs in a temporary worktree, from the cache directory with `--manifest-path`, so the repository's toolchain file and Cargo configuration don't apply.

## Options considered

- **Dry-run, a static scan, the compiler on request (chosen):** quick, and runs no repository code by default.
- **Only the compiler:** accurate, but every walk compiles everything.
- **cargo-udeps:** accurate, but needs a nightly toolchain.

## Consequences

- The static scan misflags crates used through a re-export or another library name, and the report says it may.
- `--build` runs build scripts and procedural macros: use it on repositories you trust.
- The default toolchain must be new enough to read every manifest.

## History

- 2026-12-14: decided as ADR-0005; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0005-detecting-overgrowth.md).
- 2026-12-15: decided as ADR-0011; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0011-overgrowth-scope.md).
- 2026-12-15: decided as ADR-0016; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0016-walk-build.md).
- 2026-12-18: moved to this topic file, with its detailed rules in [overgrowth.md](../requirements/overgrowth.md) (#65).
