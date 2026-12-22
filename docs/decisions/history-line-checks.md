---
status: accepted
date: 2026-12-22
area: tend
scope: repo
---

# History line checks

tend checks each History line's form, its order, and, where git holds the commit, its old-text link, rather than only that each line starts with a date. Release notes are built from these lines, so they read alike, and a broken old-text link fails in CI. The cost is that lines dated before the format stay as written.

## Decision

- Every History, in records and areas, opens with a `first recorded` line; areas without a History fail.
- Lines dated on or after 2026-12-22, a fixed date, end with their refs and an old-text link to a commit; earlier lines stay as written.
- An old-text link into this repository is checked when git has its commit: an ancestor of `HEAD`, holding the file.
- [history-lines](../requirements/history-lines.md) has the rules.

## Options considered

- **Form, order, and local links (chosen):** offline, and fair to old lines.
- **Every line, whatever its date:** rewrites History that was true when written.
- **Asking GitHub about every link:** needs a token and the network in every CI run.

## Consequences

- A commit a shallow clone lacks, or one in another repository, isn't checked.
- The `because` clause is review's to judge.

## History

- 2026-12-22: first recorded (#121).
