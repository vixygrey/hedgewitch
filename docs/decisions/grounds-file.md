---
status: accepted
date: 2026-12-18
area: configuration
scope: repo
---

# The grounds file

The grounds file lives in the user's config directory, and anything in it Hedgewitch doesn't know is an error, rather than a warning. A typo can never quietly leave a check on its defaults. The cost is that an older Hedgewitch refuses a newer file.

## Decision

- **Where:** the first of `--grounds <path>`, `$HEDGEWITCH_GROUNDS`, `$XDG_CONFIG_HOME/hedgewitch/grounds.kdl` when `XDG_CONFIG_HOME` is absolute, and `~/.config/hedgewitch/grounds.kdl`, on Linux and macOS alike.
- **Missing:** the error names every place Hedgewitch looked, and shows a minimal file to start from.
- **Strict:** an unknown node or property, a value of the wrong type, a missing required value, or a repeated repository is an error naming the file, line, column, and problem, with the names allowed.

## Options considered

- **The config directory, strict (chosen):** found without being told, and never misread.
- **The current directory:** simple, but Hedgewitch would run only from one place.
- **Warnings for unknown keys:** forward-compatible, but a typo leaves a check on its defaults.

## Consequences

- One file describes the estate wherever Hedgewitch runs.
- A file written for a newer Hedgewitch is rejected by an older one until the user upgrades.
- macOS uses `~/.config`, not `~/Library/Application Support`, like the estate's other tools.

## History

- 2026-12-14: decided as ADR-0007; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0007-grounds-file.md).
- 2026-12-18: moved to this topic file (#65).
