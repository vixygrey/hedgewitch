# ADR-0003: Hedgewitch reaches GitHub only through gh, and reads repositories from cached partial clones

**Status:** Accepted
**Date:** 2026-12-14, in UTC
**Refs:** [#3](https://github.com/vixygrey/hedgewitch/issues/3), [#4](https://github.com/vixygrey/hedgewitch/issues/4), [#5](https://github.com/vixygrey/hedgewitch/issues/5), [ADR-0005](0005-detecting-overgrowth.md)

## Context

The README promises that Hedgewitch uses existing GitHub credentials and stores no token.
`walk` needs facts only GitHub has, such as repository descriptions and CI run times, and file contents and history from every repository in the grounds file.
Reading files through the API costs a request per path, and #4's last-modified commit would cost another per match, against a rate limit shared across the estate.
Issue #5 runs Cargo, which needs the files on disk (ADR-0005), and prune and press make their commits locally (ADR-0004).
The estate's `land-check` already reaches GitHub through `gh`.

## Decision

- Every GitHub request goes through the `gh` CLI (`gh api`, and `gh`'s other commands where they fit), so `gh auth login`, `GH_TOKEN`, and `GITHUB_TOKEN` all work, and Hedgewitch never reads, stores, or logs a token.
- Repository contents come from one partial clone per repository (`git clone --filter=blob:none`) in Hedgewitch's cache directory, fetched at each walk and shared by all three rites. Hedgewitch shells out to `git` for everything git decides.
- History questions, such as a path's last-modified commit, are answered with `git` on the clone, not the API.
- The README documents the fine-grained token permissions, and the classic scopes, each rite needs.

## Consequences

Hedgewitch inherits whatever authentication the user has set up for `gh`, and can't leak a token it never holds.
A walk makes few API requests, because files and history are local.
`gh` and `git` become runtime requirements, each request costs a process, and errors are read from their output.
The cache takes disk space, roughly each repository's history without old file contents, and the first walk clones everything.

## Alternatives considered

- **An HTTP client with a token** (`reqwest` or `octocrab`): finer control of rate limits and concurrency, no `gh`, but Hedgewitch would hold the token and gain a larger dependency tree with TLS.
- **Files through the API, a clone only for Cargo:** no local copies for most repositories, but a request per path and per history question.
- **Shallow clones:** smaller, but without the history #4 needs.
