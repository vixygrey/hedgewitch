# ADR-0007: The grounds file lives in the user's config directory, and anything Hedgewitch doesn't know in it is an error

**Status:** Accepted
**Date:** 2026-12-14, in UTC
**Refs:** [#2](https://github.com/vixygrey/hedgewitch/issues/2), [ADR-0002](0002-dependencies-and-libraries.md)

## Context

`grounds.kdl` describes the whole estate: the owner, its repositories, and how to judge them.
Hedgewitch needs to find it without being told each time, and must decide what to do with a node or property it doesn't recognise, such as a typo.
A typo that is silently ignored leaves the check it meant to configure running on defaults, with nothing to say so.

## Decision

- **Where:** the first of `--grounds <path>`, then `HEDGEWITCH_GROUNDS`, then `$XDG_CONFIG_HOME/hedgewitch/grounds.kdl` when `XDG_CONFIG_HOME` is an absolute path, then `~/.config/hedgewitch/grounds.kdl`. The same lookup holds on Linux and macOS. The `--grounds` flag arrives with the first rite that reads the file, since unfinished capabilities stay unwired.
- **When it's missing:** the error names every place Hedgewitch looked and shows a minimal file to start from.
- **Strict:** an unknown node or property, a value of the wrong type, a missing required value, or a repeated repository is an error naming the file, line, column, and problem, with the names that are allowed.

## Consequences

One file describes the estate wherever Hedgewitch runs, and a mistake in it stops Hedgewitch rather than quietly changing what it checks.
A grounds file written for a newer Hedgewitch is rejected by an older one, until the user upgrades.
macOS users get `~/.config` rather than `~/Library/Application Support`, matching the estate's other command-line tools and dotfiles.

## Alternatives considered

- **The current directory:** simple, but Hedgewitch would have to run from one place or be given a path every time.
- **The current directory, then the config directory:** flexible, but which file is in use would depend on where you stand.
- **Warn on unknown keys and continue:** forward-compatible, but a typo would only warn.
