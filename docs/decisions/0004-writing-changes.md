# ADR-0004: Prune and press change repositories through a Writ, a pull request, and commits signed locally

**Status:** Accepted, amended by [ADR-0017](0017-git-alone.md)
**Date:** 2026-12-14, in UTC
**Refs:** [#8](https://github.com/vixygrey/hedgewitch/issues/8), [#9](https://github.com/vixygrey/hedgewitch/issues/9), [#10](https://github.com/vixygrey/hedgewitch/issues/10), [ADR-0003](0003-reading-the-estate.md)

## Context

The README promises that Hedgewitch never pushes to a default branch, never archives without asking, and treats git and Jujutsu as equals.
Every estate room adds three rules prune and press must also keep:

- every change starts with an issue, which its branch and pull request name; only Dependabot is exempt;
- every commit is signed with a key on its author's GitHub account; GitHub's API signs the commits it makes with GitHub's own key;
- pull requests land through the room's own process, which is the `Land` workflow across the estate.

Press must add a note to the README, which is a default-branch change, and the note must land before archiving, because an archived repository is read-only.

## Decision

- **Issue first.** `prune --cut` files a Writ in the target repository listing the cuts, then opens a pull request on `chore/<issue>-prune-<kind>` that closes it. An open Writ from an earlier run is the guard against duplicates: prune updates it rather than filing another.
- **Signed, local commits.** Prune and press change files in the cached clone (ADR-0003) with Jujutsu by default and git as the fallback, as every room does, sign with the user's key, and push through the estate's `jj push` so the push-time secret scan runs. Hedgewitch never makes commits through the API.
- **Pull requests only.** Hedgewitch never pushes to a default branch. The user lands each pull request however that repository lands.
- **Press in two resumable stages.** The first run shows the plan, tags and publishes the final release, and files a Writ and opens the pull request that adds the Pressed note. A later run finds the note on the default branch, shows the archive step, asks, and archives. Press detects steps already done and skips them.

## Consequences

Every change Hedgewitch makes looks like any other estate change: an issue, a pull request, and commits signed by their author.
Each cut costs an issue as well as a pull request, and needs permission to write issues.
Prune and press need the user's signing key loaded and `jj` or `git` configured to sign.
Pressing takes two runs, with the user landing the note in between.

## Alternatives considered

- **Exempt prune's pull requests like Dependabot's:** fewer objects, but it changes the estate rule in every room.
- **One standing issue per repository:** fewer issues, but one issue would span unrelated changes.
- **Commits through the contents API:** no clone, but signed with GitHub's key, not the author's.
- **The Pressed note only in the description and release notes:** one run, but readers of the README wouldn't see it.
- **One press run that waits for the note to land:** one command, but it blocks for as long as review takes and dies if interrupted.
