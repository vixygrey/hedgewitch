# ADR-0016: walk --build finds unused crates with the compiler's lint, counting a crate unused only where every unit that receives it says so

**Status:** Accepted
**Date:** 2026-12-15, in UTC
**Refs:** [#37](https://github.com/vixygrey/hedgewitch/issues/37), [ADR-0005](0005-detecting-overgrowth.md), [ADR-0011](0011-overgrowth-scope.md)

## Context

ADR-0005 decided that `walk --build` confirms unused crates with rustc's `unused_crate_dependencies` lint through `cargo check`, which compiles each project and runs its build scripts and procedural macros, so it is opt-in.
The static scan it replaces flags crates used under a different library name or only through a re-export (ADR-0011).
Measured on 2026-12-15 on a workspace with a library, a binary, an integration test, normal dependencies used and unused, a renamed one, and dev-dependencies used and unused:

- **With cargo 1.97.1,** `cargo check --all-targets --message-format=json` with the lint turned on reports it once per compiled unit, and a target can be compiled twice, as itself and as its unit tests. Every dev-dependency is reported unused in the library, which doesn't receive it outside its tests, and a normal dependency the library uses is reported unused in the binary. Crates are named as rustc sees them, the library name after any rename, which `cargo metadata`'s resolve graph maps back to the package.
- **With cargo 1.100.1,** Cargo has its own `cargo::unused_dependencies` lint, warning by default, which does that bookkeeping itself and absorbs rustc's per-unit reports: the JSON carries none. It prints `warning: unused dependency` with the key as written and the manifest's path from the workspace's root, on stderr only, and it didn't report an unused dev-dependency.

Compiling the estate's Rust projects from scratch takes minutes each.

## Decision

- **`walk --build`** runs, for each Cargo project (ADR-0011), `cargo check --workspace --all-targets --locked --message-format=json` in its temporary checkout, from the cache directory, with the `unused_crate_dependencies` lint turned on through `CARGO_ENCODED_RUSTFLAGS`.

- **Unused** means unused everywhere it is received, read from whichever source the installed Cargo gives:
  - **Cargo's `unused_dependencies` lint,** where Cargo has it: each `unused dependency` warning names the key and the manifest, and the manifest's table gives its kind.
  - **rustc's per-unit reports,** where it doesn't: a dependency is reported only when every unit of its package that receives it flags it. A normal dependency is received by every unit, a dev-dependency by unit tests, integration tests, benchmarks, and examples, and a build dependency by the build script. A dependency no compiled unit received, such as one for another platform, isn't judged.

  Each Cargo gives only one of the two, so walk reads both and keeps every crate either names.

- **Findings** are `possibly_unused` with the method `compiler`, in place of the static scan's for that project. If the project doesn't compile, the walk reports the error for that repository and keeps the static scan's findings, labelled as such.

- **Build output** is kept in the cache, in `targets/<owner>/<repo>`, so later `--build` walks compile only what changed; the cache stays safe to delete.

- **Without `--build`**, nothing changes: no repository's code runs during a walk.

## Consequences

`--build` runs each repository's build scripts and procedural macros on the machine walking it, with the walker's permissions: use it on repositories you trust.
It uses your default toolchain, not the repository's pin (ADR-0011), so a project that needs a newer Rust fails to compile and falls back to the static scan, with an error saying so.
`CARGO_ENCODED_RUSTFLAGS` replaces any `RUSTFLAGS` or `build.rustflags` you set, for these builds only.
Build output can reach gigabytes across the estate; the README says where it is.
A crate needed only for its side effects, such as linking a native library, is reported as unused, since nothing names it; the finding says it was the compiler's verdict, and such crates usually carry a `use name as _;`.
With a Cargo that has its own lint, unused dev-dependencies aren't reported, as that lint doesn't report them.
Reading Cargo's lint means reading its human-readable warnings, whose wording a later Cargo could change; a test fails if the wording this reads disappears.

## Alternatives considered

- **Counting a crate unused when any unit flags it:** reports every dev-dependency and most normal ones.
- **Checking only the library:** misses binaries' and tests' dependencies, and flags every dev-dependency.
- **cargo-udeps:** does this bookkeeping, but needs a nightly toolchain.
- **A temporary target directory per walk:** no disk left behind, but every `--build` walk compiles everything from scratch.
