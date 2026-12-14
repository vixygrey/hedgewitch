# ADR-0002: Dependencies are allowed when justified and checked by cargo deny, starting with clap and kdl

**Status:** Accepted
**Date:** 2026-12-14, in UTC
**Refs:** [#1](https://github.com/vixygrey/hedgewitch/issues/1), [#2](https://github.com/vixygrey/hedgewitch/issues/2)

## Context

Hedgewitch parses a KDL configuration, prints JSON, compares versions, and has three subcommands with many flags.
Quickening, the estate's other Rust command-line tool, has no dependencies so it builds offline, but it only writes templates; Hedgewitch would have to hand-write a KDL parser, JSON, and argument handling to match it.
No estate room has chosen a KDL parser yet, so this choice is likely to become Gildframe's too.
hexward-mcp already parses its command line with `clap` using derive.

## Decision

- A dependency is allowed when it is well maintained and saves real work, and the reason for each is recorded: in an ADR when it shapes the design, or in a comment beside it in `Cargo.toml`.
- `cargo deny check` runs in CI's `Checks` job, checking licences, security advisories, and duplicate versions, with its policy in `deny.toml`. Dependabot keeps dependencies current after its 7-day cooldown.
- The command line is parsed with `clap`, using derive.
- `grounds.kdl` is parsed with the `kdl` crate, which implements KDL 2.0 and keeps source spans. Hedgewitch maps the document onto its own configuration types by hand, so every error names the file, line, column, and problem.

## Consequences

Hedgewitch gets generated help, typed configuration, and good errors without writing its own parsers.
Builds need the network for crates, and each dependency is code to keep current and trust; `cargo deny` and Dependabot keep that visible.
`clap` adds compile time and binary size.
Mapping the KDL document by hand is more code than derive-based decoding, in exchange for control of every error message.

## Alternatives considered

- **No dependencies, like Quickening:** builds offline, but Hedgewitch would own a KDL parser, argument parsing, and JSON output.
- **Dependencies with no gate:** less process, but licences and advisories would go unchecked.
- **`lexopt` or hand-rolled argument parsing:** smaller, but help text and validation by hand across three subcommands.
- **`knus` for KDL:** derive-based and less code, but it implements KDL 1.0, the older spec, and forks the unmaintained `knuffel`.
