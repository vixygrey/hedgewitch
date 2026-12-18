---
status: accepted
date: 2026-12-18
area: build
scope: repo
---

# Dependencies

Hedgewitch takes a dependency when it saves real work, with a stated reason, and cargo deny checks every one, rather than taking none as Quickening does. Without them, it would hand-write a KDL parser, JSON output, and argument parsing. The cost is builds that need the network, and crates to keep current.

## Decision

- A dependency is allowed when it is well maintained and saves real work, with its reason recorded in a topic file when it shapes the design, or in a comment beside it in `Cargo.toml`.
- `cargo deny check` runs in CI's `Checks` job, checking licences, advisories, duplicate versions, and sources against `deny.toml`. Dependabot keeps dependencies current after its 7-day cooldown.
- The command line is parsed with `clap`, using derive.
- `grounds.kdl` is parsed with the `kdl` crate, which implements KDL 2.0 and keeps source spans, and is mapped onto Hedgewitch's types by hand, so every error names the file, line, column, and problem.

## Options considered

- **Justified dependencies, checked (chosen):** generated help, typed configuration, and good errors without hand-written parsers.
- **No dependencies, like Quickening:** builds offline, but Hedgewitch would hand-write KDL, JSON, and argument parsing.
- **`knus` for KDL:** less code, but it implements KDL 1, not 2.

## Consequences

- Builds need the network, and each dependency is code to keep current and trust; `cargo deny` and Dependabot keep that visible.
- `clap` adds compile time and binary size.
- Mapping KDL by hand is more code, in exchange for every error message.

## History

- 2026-12-14: decided as ADR-0002; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0002-dependencies-and-libraries.md).
- 2026-12-18: moved to this topic file (#65).
