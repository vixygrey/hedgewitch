---
status: accepted
date: 2026-12-18
area: reading
scope: repo
---

# Reading repositories

Hedgewitch reaches GitHub only through gh, and reads repositories from bare partial clones in its cache, checked out only into temporary worktrees, rather than through an HTTP client with a token. It stores no token, and reads history without a request per file. The cost is a dependency on gh and a cache on disk.

## Decision

- Every GitHub request goes through `gh`, so `gh auth login`, `GH_TOKEN`, and `GITHUB_TOKEN` all work; Hedgewitch never reads, stores, or logs a token. git authenticates through `gh auth git-credential`, set for each command.
- Each repository is one bare, partial clone (`--bare --filter=blob:none`) at `clones/<owner>/<repo>` in the cache: `$HEDGEWITCH_CACHE`, else `$XDG_CACHE_HOME/hedgewitch` when absolute, else `~/.cache/hedgewitch`, on Linux and macOS alike. Each walk refreshes it with `git fetch --prune` of every branch and tag.
- History questions are answered with `git` on the clone, not the API.
- A rite needing files adds a temporary worktree and removes it after; nobody edits the cache.
- An owner or repository name reaches a path only if it is non-empty, isn't `.` or `..`, and uses only letters, digits, `-`, `_`, and `.`.
- The README lists the token permissions each rite needs.

## Options considered

- **gh and bare partial clones (chosen):** no token held, and few requests.
- **An HTTP client with a token:** finer control, but Hedgewitch would hold a token.

## Consequences

- `gh` and `git` are runtime requirements, and errors are read from their output.
- The cache is safe to delete; the next run clones again.

## History

- 2026-12-14: decided as ADR-0003; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0003-reading-the-estate.md).
- 2026-12-14: decided as ADR-0008; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0008-clone-cache.md).
- 2026-12-18: moved to this topic file (#65).
