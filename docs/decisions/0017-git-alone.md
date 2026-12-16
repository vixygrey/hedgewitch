# ADR-0017: Prune and press use git alone, and refuse a repository whose hooks can't scan the push

**Status:** Accepted
**Date:** 2026-12-16, in UTC
**Refs:** [#52](https://github.com/vixygrey/hedgewitch/issues/52), [vixygrey/quickening#80](https://github.com/vixygrey/quickening/issues/80), amends [ADR-0004](0004-writing-changes.md) and [ADR-0012](0012-prune-mechanics.md), [ADR-0008](0008-clone-cache.md)

## Context

ADR-0004 and ADR-0012 had prune and press make, sign, and push commits with Jujutsu (`jj`) by default, through the `jj push` alias from Hallow's configuration, and with git as the fallback.
On 2026-12-16 the owner decided to drop jj from the estate completely (Quickening's ADR-0021), so the alias is going away.

The `jj push` alias scanned for secrets itself.
The git path scans only through the repository's own pre-push hooks, so it needs a `.pre-commit-config.yaml`.

Dropping jj also showed a fault in the git path, measured on 2026-12-16 with git 2.56.1: a rerun couldn't replace the branch an earlier run pushed.
`git push --force-with-lease` takes the commit it expects from the remote's fetch refspec, the cache's bare clones have none (ADR-0008), and git refused the push as "stale info".
Only the jj path was tested for reruns.

## Decision

- Prune and press use git alone, as ADR-0012's git path describes: a branch from the default branch as fetched, `git commit --gpg-sign`, a check that the commit carries a signature, `pre-commit run --hook-stage pre-push` over the new commits, and `git push`.
- When pre-commit isn't installed, or the repository has no `.pre-commit-config.yaml`, they stop before changing anything and say which to add.
- The push names the commit it expects the branch to hold: the one the cache fetched, or none for a new branch. A branch that has moved since is left alone.
- The rest of ADR-0004 and ADR-0012 stands.

## Consequences

There is one path to test, and CI no longer installs jj.
A rerun replaces its earlier branch with git, and a test covers it.

- A repository without a `.pre-commit-config.yaml` can't be pruned or pressed until it has one, where jj's alias could push it before.
- The scan is only as good as the repository's hooks: Hedgewitch checks that the file exists, not that it runs gitleaks, as the git path always has.
- Cached clones jj has worked in keep its `refs/jj/keep/*` references, which are safe to delete with the cache.

## Alternatives considered

- **Keep jj as an option:** no change for a machine that has it, but two paths to test for a tool the estate no longer uses.
- **Run gitleaks from Hedgewitch when a repository has no hooks:** would keep such repositories prunable, but ADR-0012 rejected a second copy of the estate's scan, and every room is meant to have the file.
- **`git push --force`:** replaces the branch without a lease, but would also overwrite commits someone else pushed to it.
