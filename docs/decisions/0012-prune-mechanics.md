# ADR-0012: Prune cuts leavings in a temporary checkout, signs and verifies each commit, and pushes only through the estate's secret scan

**Status:** Accepted, amended by [ADR-0017](0017-git-alone.md)
**Date:** 2026-12-15, in UTC
**Refs:** [#8](https://github.com/vixygrey/hedgewitch/issues/8), [#10](https://github.com/vixygrey/hedgewitch/issues/10), [ADR-0004](0004-writing-changes.md), [ADR-0008](0008-clone-cache.md), [ADR-0009](0009-what-walk-reports.md)

## Context

ADR-0004 decided that prune files a Writ, makes commits locally with Jujutsu by default and git as the fallback, signs them with the user's key, pushes through the estate's `jj push`, and opens a pull request.
Building it needs more:

- which findings prune can cut: a glyph is a GitHub setting, not a file; a masthead, licence, or security policy needs content Hedgewitch can't write; a slow job has no mechanical fix; and the static scan's possibly unused crates are sometimes used;
- where the commit is made: the cache holds bare, partial clones (ADR-0008);
- what happens on a machine without the `jj push` alias, which comes from Hallow's jj configuration;
- how prune knows a commit is signed before pushing it, since jj signs on push only when the user configured `git-sign-on-push`;
- how a rerun finds its earlier Writ and pull request.

Tried on 2026-12-15 with jj 0.48.0 and git 2.56.1: `jj git init --colocate` works in a `git worktree` of a bare clone, `jj sign` signs a change with the configured backend, the signed commit's object carries a `gpgsig` header, and `jj push` (the estate's `jj-push` script: gitleaks over the outgoing commits, the repository's pre-push hooks from `.pre-commit-config.yaml`, then `jj git push`) pushed it to a local remote, where git verified the signature.

## Decision

- **Cuts:** prune cuts leavings only, removing each matched file and directory. Other kinds get their own issues when they are wanted.
- **Where:** in a temporary worktree of the cached clone (ADR-0008), checked out at the default branch as just fetched. The cache's fetch also keeps `refs/remotes/origin/*`, so jj and the push scan can tell which commits GitHub already has.
- **Which tool:**
  1. **jj**, when it is installed and the `push` alias is configured: `jj git init --colocate` in the worktree, a new change on the default branch with the files removed, a bookmark, `jj sign`, then `jj push --bookmark <branch>`.
  2. **git**, when jj or its alias is missing, `pre-commit` is installed, and the repository has a `.pre-commit-config.yaml`: a branch, `git rm`, `git commit -S`, then `pre-commit run --hook-stage pre-push` over the new commits, and `git push`, as an installed pre-push hook would.
  3. Otherwise `--cut` stops before changing anything, saying which of the two to set up. A dry run needs neither.
- **Signing:** after signing, prune reads the commit object and stops, having pushed nothing, unless it carries a signature. Hedgewitch never handles a key: jj and git sign with whatever the person running it configured, from their own agent or keychain.
- **Names:** the Writ is titled `writ: remove leftover files`, the branch is `chore/<issue>-prune-leavings`, the commit and pull request are titled `chore: remove leftover files`, and the commit's footer is `Refs: #<issue>`. The Writ's and pull request's bodies list every removal and end with a hidden `<!-- hedgewitch:prune:leavings -->` marker.
- **Reruns:** prune looks for an open issue with the marker, filed by the account running it. If there is one, prune rewrites its body and reuses its number; the branch is rebuilt from the default branch and pushed again, replacing the earlier cut, and an open pull request from it is left open and its body rewritten. If nothing is left to cut, prune changes nothing and says which open Writ still names the cut.
- **Never the default branch:** prune refuses a branch name equal to the default branch, and pushes only its own branch.
- **Dry run** is the default: it prints every path it would remove, the Writ it would file or reuse, the branch, and the pull request, and changes nothing.

## Consequences

Every cut is an ordinary estate change: an issue, a branch, a signed commit, and a pull request that lands through the repository's own process.
`--cut` runs the repository's pre-push hooks, which run tools the repository's `.pre-commit-config.yaml` names: this is the estate's push rule, and the one place a rite other than `walk --build` runs code a repository chooses.
A machine without the `jj push` alias, or without pre-commit for git, can dry-run but not cut.
A repository without a `.pre-commit-config.yaml` can be cut only with jj, whose alias scans for secrets itself.
jj leaves its `refs/jj/keep/*` references in the cached clone, which is safe to delete.
Rerunning replaces the branch's commit with a new one, so a reviewer's comments on the earlier commit stay on the pull request but may point at lines that moved.

## Alternatives considered

- **Leavings and `cargo update`:** Dependabot already opens those pull requests in most rooms.
- **Leavings and possibly unused crates:** the static scan's false positives would become wrong cuts until `walk --build` (#37) confirms them.
- **Running gitleaks from Hedgewitch and pushing plainly:** works without the alias, but duplicates the estate's push script and drifts from it.
- **A plain push without a scan:** simplest, but breaks ADR-0004.
- **Trusting the user's signing configuration:** a machine without `git-sign-on-push` or `commit.gpgsign` would push unsigned commits.
- **A shared clone of the cache:** the cache is partial, and a shared clone can't fetch the file contents it lacks; a worktree fetches them through the cache's own remote.
- **Commits through GitHub's API:** signed with GitHub's key, as ADR-0004 rejected.
