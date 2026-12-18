---
status: accepted
date: 2026-12-18
area: prune
scope: repo
---

# Merged branches

prune deletes merged branches directly after its dry run, not through a Writ and pull request: deleting a branch has no commit to review. It cuts only unprotected branches, with no open pull request, whose tips are on the default branch and unmoved. The cost is that branches landed by squash or rebase never count as merged.

## Decision

- A branch is **merged** when its tip is reachable from the default branch without being one of the default branch's own first-parent commits, read from the cached clone, so a branch with no commits of its own isn't.
- Protected branches, by branch protection or a ruleset, and branches an open pull request comes from, are never merged.
- `walk` reports merged branches; `prune --only branches` lists them, and with `--cut` deletes each with a git push that expects its tip, so a branch that moved is left alone.
- [branches.md](../requirements/branches.md) has the details.

## Options considered

- **Direct deletion, leased on the tip (chosen):** nothing to review, and nothing deleted that changed.
- **A Writ and pull request for each cut:** a review with no diff to read.
- **GitHub's automatic branch deletion:** covers only branches merged after it is turned on, by the button.

## Consequences

- Deleting a branch needs Contents: write, as prune's commits already do.
- A deleted branch can be restored from GitHub's pull request page, or pushed again from any clone.

## History

- 2026-12-18: decided (#48).
