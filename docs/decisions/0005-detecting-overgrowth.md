# ADR-0005: Overgrowth comes from cargo update --dry-run and a static scan, with the compiler opt-in

**Status:** Accepted
**Date:** 2026-12-14, in UTC
**Refs:** [#5](https://github.com/vixygrey/hedgewitch/issues/5), [ADR-0003](0003-reading-the-estate.md)

## Context

Issue #5 reports outdated and unused dependencies, starting with Cargo, and asks that the detection method be stated so false positives can be judged.
Walking must not run a repository's code unless the user asks: building runs build scripts and procedural macros.
Each repository is on disk as a cached clone (ADR-0003).

## Decision

- **Outdated:** run `cargo update --dry-run` in the clone. Cargo's own resolver lists every compatible update and, for incompatible ones, the newest version available, without running the repository's code. Each finding gives the current and the available version.
- **Unused, by default:** a static scan for each dependency's crate name in the package's sources, taking renamed dependencies and known macro-only use into account, reported as "possibly unused" with the method named.
- **Unused, with `--build`:** confirm the static findings with rustc's `unused_crate_dependencies` lint through `cargo check`. The report says which method produced each finding.
- Other ecosystems plug in behind the same finding types later.

## Consequences

The default walk is fast and never executes a repository's code.
The static scan misflags some crates, such as those used only through a re-export, and the report says it may.
`--build` is accurate per target but compiles each repository, runs its build scripts, and takes far longer, so it is opt-in.
Cargo must be installed for Rust repositories to be checked.

## Alternatives considered

- **Query the crates.io index directly:** no clone, but an HTTP client, crates.io's crawler policy, and version resolution reimplemented.
- **Only the compiler lint:** accurate, but every walk would compile and run every repository's build scripts.
- **cargo-udeps:** accurate, but needs a nightly toolchain.
