# ADR-0008: Clones are bare, kept in the XDG cache directory, and checked out only into temporary worktrees

**Status:** Accepted
**Date:** 2026-12-14, in UTC
**Refs:** [#3](https://github.com/vixygrey/hedgewitch/issues/3), [ADR-0003](0003-reading-the-estate.md), [ADR-0007](0007-grounds-file.md)

## Context

ADR-0003 has Hedgewitch read repositories from cached partial clones shared by all three rites, but leaves where they live and what shape they take.
Walking only reads history and files, which git answers from a bare repository.
Issue #5 runs Cargo, and prune edits files, so both need a checkout; two rites may want the same repository at once.
Repository and owner names come from the grounds file and from GitHub, and a name like `../x` must never reach outside the cache.

## Decision

- **Where:** `$HEDGEWITCH_CACHE` when set, else `$XDG_CACHE_HOME/hedgewitch` when `XDG_CACHE_HOME` is absolute, else `~/.cache/hedgewitch`, on Linux and macOS alike, as ADR-0007 does for the grounds file. Clones live at `clones/<owner>/<repo>` beneath it.
- **Shape:** each clone is bare and partial (`git clone --bare --filter=blob:none`), refreshed with `git fetch --prune` of every branch and tag. Rites read it with `git`.
- **Checkouts:** a rite that needs files on disk adds a temporary `git worktree` (or a jj workspace) from the bare clone and removes it when done. The cache never holds a checkout anyone edits.
- **Credentials:** git authenticates through `gh auth git-credential`, configured for each command, so no token is stored in git's configuration or the clone.
- **Names:** an owner or repository name is used in a path only if it is non-empty, isn't `.` or `..`, and uses only the characters GitHub allows (letters, digits, `-`, `_`, `.`); anything else is an error.

## Consequences

The cache is safe to delete: Hedgewitch clones again on the next run.
Concurrent rites can each have their own worktree of one repository.
Every rite that needs files pays for creating a worktree, and fetching the file contents it reads the first time.
macOS keeps the cache in `~/.cache`, not `~/Library/Caches`, matching the grounds file.

## Alternatives considered

- **One working clone per repository:** simpler to look at by hand, but every refresh rewrites the checkout, prune's edits would happen in the shared copy, and two rites couldn't share it.
- **The platform's cache directory:** native on macOS, but unlike where the grounds file lives.
- **Git's stored credentials:** no `gh` needed for fetches, but a token would sit in git's configuration, which ADR-0003 rules out.
