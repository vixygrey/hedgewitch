---
status: accepted
date: 2026-12-18
area: walk
scope: repo
---

# Shared files

walk compares the shared files the grounds file lists with a baseline repository's copies, byte for byte or by section headings, rather than rebuilding each room's files from Quickening's templates. Hedgewitch stays independent of how Quickening layers its kinds, and a room's own additions are never drift. The cost is a list in the grounds file to keep current.

## Decision

- `drift` names one `baseline "owner/repository"`, with an optional `path` to the directory holding its copies, and lists each shared file once, as `file` or `sections`.
- The baseline's copy of `.github/dependabot.yml` is `dot-github/dependabot.yml` in that directory, as Quickening names its templates.
- `file` must match the baseline's copy byte for byte; `sections` must contain every `##` heading of the baseline's copy, outside fenced code, and may add its own.
- A missing file is drift; an unreadable baseline, or one lacking a listed file, is an error in every repository's report.
- [drift.md](../requirements/drift.md) has the details.

## Options considered

- **A listed set of files, compared with a baseline (chosen):** simple, and independent of Quickening's code.
- **Each room's whole template set, by kind:** finds more, but copies Quickening's layering rules into Hedgewitch, where they can fall out of step.
- **Hashes in the grounds file:** no baseline to read, but each change to a shared file means new hashes by hand.

## Consequences

- A convention that changes in Quickening's templates shows up as drift in every room that hasn't taken it yet.
- A file a kind replaces, or one with template markers, can't be a `file`.

## History

- 2026-12-18: decided (#49).
