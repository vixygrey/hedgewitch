---
status: accepted
area: tend
scope: repo
---

# Draft checks

`tend --draft <FILE> --as <PATH>` checks a draft record or spec as if it were at `PATH`, reporting only its problems, over writing the draft into the checkout and reverting it.
Approved text then passes `tend` as written.
The cost is a second way to run every check, and unseen problems the draft causes elsewhere.

## Decision

- The draft stands in for `PATH` in memory, and every check runs on the repository as usual; only problems at `PATH` print ([drafts](../specs/drafts.md)).
- Options that write, or that need a change or the whole repository (`--index`, `--migrate`, `--adopt`, `--base`, `--matrix`, `--history`), are wrong usage with `--draft`.
- Markdown lint stays with the repository's own linter.

## Options considered

- **An in-memory draft (chosen):** every rule applies as it would in the pull request, and nothing is written.
- **Writing the draft into the checkout:** needs a clean worktree, and risks committing a draft.
- **Checking the file alone:** link and test-name rules need the repository.

## Consequences

- A problem the draft causes in another file, such as an index without its title, shows only in the pull request.
- A draft design document or threat model isn't covered.

## History

- 2026-12-26: first recorded (#150).
