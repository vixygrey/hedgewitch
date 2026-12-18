---
status: accepted
date: 2026-12-18
area: prune
scope: repo
---

# Prune

Prune cuts only leavings, in a temporary worktree, and signs, verifies, and scans each commit before it is pushed, rather than cutting findings with no mechanical fix or trusting the user's signing setup. No unsigned or unscanned commit leaves the machine. The cost is that only leavings can be cut so far.

## Decision

- Prune cuts **leavings only**, removing each matched file and directory. Other kinds of cut get their own issues when wanted.
- It works in a temporary worktree of the cached clone, at the default branch as just fetched, and commits as [writing-changes](writing-changes.md) sets.
- Hedgewitch never handles a key: git signs with the runner's own setup, and prune stops, having pushed nothing, unless the commit carries a signature.
- A **dry run** is the default, printing every path, the Writ, the branch, and the pull request, and changing nothing; `--cut` makes the change.
- A **rerun** finds its open Writ by a hidden marker, rewrites it, and rebuilds and pushes its branch again; with nothing left to cut, it changes nothing.

## Options considered

- **Leavings only, verified and scanned (chosen):** every cut is safe to make mechanically.
- **Leavings and possibly unused crates:** the static scan's false positives would become wrong cuts.
- **Trusting the user's signing configuration:** a machine without it would push unsigned commits.

## Consequences

- `--cut` runs the repository's pre-push hooks, the one place a rite other than `walk --build` runs code a repository chooses.
- A rerun replaces the branch's commit, so review comments may point at lines that moved.

## History

- 2026-12-15: decided as ADR-0012; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0012-prune-mechanics.md).
- 2026-12-16: ADR-0017 made git its only tool, and refused a repository whose hooks can't scan the push.
- 2026-12-18: moved to this topic file, with its detailed rules in [prune-and-press.md](../requirements/prune-and-press.md) (#65).
