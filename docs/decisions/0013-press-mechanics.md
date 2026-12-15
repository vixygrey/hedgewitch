# ADR-0013: Press presses only a default branch that matches its release, signs the tag it makes, and asks before each stage

**Status:** Accepted
**Date:** 2026-12-15, in UTC
**Refs:** [#9](https://github.com/vixygrey/hedgewitch/issues/9), [ADR-0004](0004-writing-changes.md), [ADR-0012](0012-prune-mechanics.md)

## Context

ADR-0004 decided that press runs in two resumable stages: the first shows the plan, tags and publishes the final release, and files a Writ and opens the pull request that adds the Pressed note; a later run finds the note on the default branch, shows the archive step, asks, and archives. Press skips steps already done.
Building it needs more:

- truenorth-mcp, the first repository to be pressed, has a `main` 62 commits past its last release, `v2.0.1`, and will be rolled back before it is pressed;
- that release's tag exists but isn't signed, and the estate signs every commit;
- its description already says "Pressed at 2.0.1", by hand;
- archiving can be undone only from GitHub's settings, so a real trial needs a repository made for it;
- the README and the description, the two places readers see, need a set form.

## Decision

- **Arguments:** `hedgewitch press <repo> --at <version> --reason <text> [--successor <repo>]`, for a repository in the grounds file. The release's tag is `v<version>`, or `<version>` when only that exists.

- **The default branch must match the release.** Press compares every file on the default branch with the tag's, and stops, naming the files that differ, unless they match. The README may differ only by the Pressed note. Press never decides which later commits to undo: rolling back is the maintainer's change, made as any other.

- **The tag:** when it doesn't exist, press makes an annotated tag on the default branch's head with `git tag --sign`, from the signing setup of the person running it, checks that the tag carries a signature, and pushes only the tag. A tag adds no commits, so there is nothing for the secret scan to read. An existing tag is used as it is, signed or not.

- **The release:** when the tag has no GitHub release, press publishes one with `gh release create --verify-tag`, its notes saying the project is pressed and why.

- **The note** goes at the top of the README, after any leading HTML comments, as a block quote with a hidden `<!-- hedgewitch:pressed -->` marker:

  ```markdown
  > **Pressed** (retired on purpose, and archived) on 2026-12-20, at [v2.0.1](<release URL>).
  > <reason>
  > Its successor is [malefica-mcp](https://github.com/vixygrey/malefica-mcp).
  ```

  It lands through a Writ and a pull request, made, signed, and pushed exactly as prune's cuts are (ADR-0012), on `chore/<issue>-press`.

- **The description:** in the archive stage, press shows the description it would set, the repository's glyph from the grounds file and then `Pressed at <version>.` before the existing text, and sets it together with archiving. A description that already says `Pressed at <version>` is left alone.

- **Asking:** press shows its whole plan and asks before each stage that writes anything, on a terminal only; with no terminal to ask on, it shows the plan and stops. `--dry-run` shows the plan and asks nothing.

- **Resuming:** each run reads what is already done (the tag, the release, an open Writ with its marker, the note on the default branch, the archived flag) and plans only the rest.

- **The first real run** is on a public repository made for the trial and deleted after; truenorth-mcp is pressed once it is ready.

## Consequences

A pressed repository's archive matches the release its note names.
A repository past its release can't be pressed until someone rolls it back through the usual review.
New tags are signed by the person pressing; old, unsigned tags stay as they were made.
Pressing can't run unattended: it always ends at a question on a terminal, which is the point of "never archives without asking".
Pressing needs Contents, Issues, and Pull requests write for the note, and Administration write to archive and edit the description.

## Alternatives considered

- **Adding the rollback to the note's pull request:** one review, but a large mechanical revert inside a ceremony, and press would choose what to undo.
- **Pressing whatever the default branch holds:** least friction, but the archive wouldn't match the release it names.
- **Letting GitHub make the tag:** simplest, but unsigned.
- **Leaving the description alone:** fewer writes, but the first thing readers see wouldn't say the project is pressed.
- **A `--yes` flag for unattended pressing:** convenient for scripts, but archiving is the one step that changes how a repository appears to the world.
- **Testing only with local remotes:** the archive and release steps exist only on GitHub.
