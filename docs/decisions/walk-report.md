---
status: accepted
date: 2026-12-18
area: walk
scope: repo
---

# The walk report

Walk's JSON report carries an integer schema_version and a strict JSON Schema for each version, and walk exits 0 whenever it walks every repository, rather than failing when it finds something. Scripts can rely on the report's shape, and a garden that needs tending isn't an error. The cost is that CI can't gate on findings by exit status alone.

## Decision

- `walk --json` carries `schema_version`, an integer from 1. Adding a field keeps the version; removing, renaming, or changing a field's meaning increments it.
- Each version's JSON Schema is checked in under `schema/`, forbids fields it doesn't name, and is updated with any new field; a test validates `walk --json` against it.
- `walk` exits 0 whenever it walks every repository, whatever it finds. A repository it can't read is an error in the report, the walk goes on, and the exit status is 1; a grounds file it can't read, or a missing `gh` or `git`, stops it at once with 1.
- Leavings use `.gitignore` syntax, and mastheads a path template; [walk.md](../requirements/walk.md) has the details.

## Options considered

- **An integer version, a strict schema, exit 0 (chosen):** dependable to parse, and findings aren't failures.
- **A semver string:** says more, but is one more thing to keep right by hand.
- **A nonzero exit for findings:** easy to gate CI on, but a garden needing tending looks like failure.

## Consequences

- Consumers check one integer, and should ignore fields they don't know.
- Gating CI on findings means reading the report.

## History

- 2026-12-14: decided as ADR-0006; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0006-json-report-schema.md).
- 2026-12-14: decided as ADR-0009; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0009-what-walk-reports.md).
- 2026-12-18: moved to this topic file, with its detailed rules in [walk.md](../requirements/walk.md) (#65).
