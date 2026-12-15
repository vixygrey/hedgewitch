# ADR-0011: Overgrowth checks each committed Cargo.lock's project, reports direct dependencies, and runs Cargo from outside the checkout

**Status:** Accepted
**Date:** 2026-12-15, in UTC
**Refs:** [#5](https://github.com/vixygrey/hedgewitch/issues/5), [#35](https://github.com/vixygrey/hedgewitch/issues/35), [#36](https://github.com/vixygrey/hedgewitch/issues/36), [#37](https://github.com/vixygrey/hedgewitch/issues/37), [ADR-0005](0005-detecting-overgrowth.md), [ADR-0008](0008-clone-cache.md), [ADR-0009](0009-what-walk-reports.md)

## Context

ADR-0005 decided how overgrowth is found in Cargo projects: `cargo update --dry-run` for outdated crates, a static scan for possibly unused ones, and `--build` to confirm them with the compiler.
Building it raised questions ADR-0005 left open:

- The estate isn't only Cargo: vixentec-site, hallow, truenorth-mcp, and wychhollow use npm, and hallow and wychhollow pin Nix flake inputs.
- `cargo update --dry-run` lists every crate in `Cargo.lock` it could move, often dozens of indirect ones.
- A repository can hold several Cargo projects, such as truenorth-mcp's `runtime/` and wychhollow's `agent/`, or template manifests that aren't projects, such as Quickening's `templates/rust/`.
- Running `cargo` inside a checkout obeys the repository's `rust-toolchain.toml`, which can make rustup download a toolchain, and its `.cargo/config.toml`, which can change how Cargo behaves.

Measured on 2026-12-15 against briarcrypt's checkout, with cargo 1.97.1: run from outside the checkout with `--manifest-path`, `cargo update --dry-run --verbose` took 0.7 seconds, used the default toolchain rather than the repository's pinned 1.100.1, and printed `Updating <crate> v<old> -> v<new>` and `Unchanged <crate> v<current> (available: v<newest>)` lines.

## Decision

- **Projects:** every directory with a committed `Cargo.lock` and a `Cargo.toml` beside it is a Cargo project, with its workspace members found by `cargo metadata --no-deps`. A `Cargo.toml` with no `Cargo.lock` beside it or in any directory above it isn't checked, and the repository's report notes it.
- **Outdated:** one finding per direct dependency from the registry that `cargo update --dry-run --verbose` would update or reports as behind the newest release, giving the current version, the newest compatible one, and the newest one. Indirect dependencies it would update are counted in a note.
- **Possibly unused:** one finding per direct dependency of a package, whether normal, dev, or build, whose name as Rust writes it (its rename, or its name with `-` as `_`) appears as a whole word in none of the package's `.rs` files, excluding nested packages' files. The finding names this method, and says the crate is possibly unused.
- **`--build`** (ADR-0005) comes later, in #37, and isn't offered until it works.
- **Other ecosystems:** a repository with a committed `package.json` or `flake.lock` gets a note saying those dependencies aren't checked yet; npm (#35) and Nix flake inputs (#36) get their own decisions.
- **Running Cargo:** in a temporary worktree of the clone (ADR-0008), only when the default branch has a `Cargo.lock`, and always with the cache directory as the working directory and the project's manifest named by `--manifest-path`, so the repository's toolchain file and Cargo configuration don't apply. A missing `cargo` is an error for each repository with a Cargo project, and the walk goes on.

## Consequences

A clean overgrowth report never implies that npm or Nix dependencies were checked.
Findings stay few enough to act on: direct dependencies are the ones a person changes, and `cargo update` moves the indirect ones in one go.
The default toolchain must be new enough to read each project's manifest; a project that needs a newer Cargo is reported as an error naming it.
Checking a Rust repository fetches every file's contents into the clone the first time, as ADR-0008 expects.
`cargo update` reads the crates.io index, and any git dependencies a manifest names, over the network.
The static scan judges a crate correctly only when code names it: a crate whose library name differs from its package name, or that is used only through a re-export, is flagged as possibly unused although it is used, and a crate's name appearing in a comment or as another identifier hides that it is unused.
Template manifests without a lockfile are noted on every walk.

## Alternatives considered

- **Every lockfile entry as a finding:** complete, but 20 to 60 findings per repository bury the ones a person acts on.
- **Only a `Cargo.toml` at the repository's root:** misses projects in subdirectories.
- **Every `Cargo.toml`:** template manifests with placeholders fail, and would show as errors.
- **Checking npm in the same change:** npm's outdated check needs the registry and, to be accurate, installed packages with install scripts disabled; it deserves its own decision.
- **Saying nothing about other ecosystems:** simplest, but a clean report would hide unchecked dependencies.
- **Running Cargo inside the checkout:** simpler, but lets a repository choose the toolchain rustup downloads and how Cargo is configured.
