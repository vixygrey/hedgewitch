# ADR-0009: Walk matches leavings like .gitignore, judges mastheads by a template, and exits 0 whenever it completes

**Status:** Accepted
**Date:** 2026-12-14, in UTC
**Refs:** [#4](https://github.com/vixygrey/hedgewitch/issues/4), [#6](https://github.com/vixygrey/hedgewitch/issues/6), [#7](https://github.com/vixygrey/hedgewitch/issues/7), [#23](https://github.com/vixygrey/hedgewitch/issues/23), [ADR-0006](0006-json-report-schema.md), [ADR-0008](0008-clone-cache.md)

## Context

The first `walk` reports leavings (#4), drift (#6), and bare soil (#23), and is wired into the command line with its report (#7) once those three work; slow roots (#22) and overgrowth (#5) follow, each adding its line to the README when it lands.
Several of their details are choices:

- what a `leavings` pattern means, and how `grounds.kdl` changes the defaults;
- how the `masthead` setting fits the estate's convention of `.assets/<repo>-masthead.png`;
- what `walk`'s exit status says when it finds things, or can't read a repository;
- how strictly the JSON Schema from ADR-0006 describes the report.

`git check-ignore` matches `.gitignore` patterns, but refuses to run without a working tree, and the cache holds bare clones (ADR-0008).

## Decision

- **Leavings** use `.gitignore` pattern syntax, matched against every path on the default branch: `.agent/` matches a directory anywhere, `PLAN*.md` a file anywhere, and a leading `/` anchors to the repository's root. Matching uses the `ignore` crate's gitignore matcher, from ripgrep. The built-in patterns are `.agent/`, `PLAN*.md`, `*.log`, and `scratch/`. Patterns in `grounds.kdl` add to them; `leavings replace=#true { … }` replaces them.
- **Mastheads:** `masthead` is a path in which `{repo}` is replaced by each repository's name, defaulting to `.assets/{repo}-masthead.png`. Every repository is checked for one, with or without a glyph; the glyph is checked only where `grounds.kdl` gives one.
- **Exit status:** `walk` exits 0 whenever it walks every repository, whatever it finds; findings are the report's job. A repository it can't read (a missing permission, a deleted repository) is listed in the report as an error, the walk continues with the rest, and the exit status is 1. A grounds file that can't be read, or a missing `gh` or `git`, stops the walk at once with exit status 1.
- **The JSON Schema** forbids fields it doesn't name, so the test catches an undocumented field. A new field updates the schema file in the same change without changing `schema_version` (ADR-0006). The test validates with the `jsonschema` crate, a dependency of the tests only, built without fetching schemas over the network.

## Consequences

A grounds file needs no leavings patterns to be useful, and the syntax is one users already know.
One `masthead` line covers every room's file name.
Scripts and agents read findings from `--json`, and a nonzero exit always means Hedgewitch couldn't do what was asked.
Gating CI on findings needs reading the report rather than the exit status.
A consumer validating with an older copy of the version 1 schema rejects reports that gained a field; consumers should ignore fields they don't know.

## Alternatives considered

- **Plain globs with no defaults:** fully predictable, but every grounds file would list the obvious patterns.
- **`git check-ignore`:** git's own matching, but it needs a working tree for every repository.
- **A fixed masthead path:** as the README first showed, but it doesn't fit `<repo>-masthead` names.
- **A nonzero exit when anything is found:** easy to gate CI on, but a successful survey of a garden that needs tending would look like a failure.
- **A schema that allows unknown fields:** forward-compatible for strict consumers, but the test couldn't catch a field the schema doesn't document.
