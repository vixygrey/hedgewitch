---
status: accepted
date: 2026-12-18
area: writing
scope: repo
---

# Writing changes

Prune and press change a repository as a person on the estate would: a Writ, a pull request, and commits made and signed locally with git, pushed through the repository's own hooks. GitHub's API isn't used, because it signs commits with GitHub's key. Each change costs an issue, and a repository whose hooks can't scan the push is refused.

## Decision

- **Issue first:** each change files a Writ in the target repository, which its branch and pull request name; an earlier run's open Writ is reused.
- **Signed, local commits:** changes are made with git in a temporary worktree, signed by the person running Hedgewitch, and checked for a signature before any push. Hedgewitch never makes commits through GitHub's API.
- **Scanned pushes:** `pre-commit run --hook-stage pre-push` runs over the new commits before `git push`. Without pre-commit or a `.pre-commit-config.yaml`, Hedgewitch stops before changing anything and says which to add.
- **Pull requests only:** Hedgewitch never pushes to a default branch, and replaces its own branch only if it hasn't moved since the fetch.

## Options considered

- **A Writ, a pull request, and local signed commits (chosen):** like any other estate change.
- **Exempting prune's pull requests, like Dependabot's:** fewer objects, but breaks issue first.
- **Keeping jj as an option:** no change for a machine that has it, but two paths to test.

## Consequences

- Each change needs issue permissions and the user's signing key.
- The scan is only as good as the repository's hooks: Hedgewitch checks the file exists, not what it runs.

## History

- 2026-12-14: decided as ADR-0004; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0004-writing-changes.md).
- 2026-12-16: decided as ADR-0017; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0017-git-alone.md).
- 2026-12-18: moved to this topic file, with its detailed rules in [prune-and-press.md](../requirements/prune-and-press.md) (#65).
