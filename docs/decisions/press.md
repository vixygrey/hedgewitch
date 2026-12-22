---
status: accepted
date: 2026-12-18
area: press
scope: repo
---

# Press

Press presses only a default branch that matches its release, signs any tag it makes, and asks at a terminal before each stage, rather than pressing whatever the branch holds or taking a --yes flag. Every press is deliberate, and an archive is never a surprise. The cost is two runs, and a rollback first when the branch has moved.

## Decision

- `hedgewitch press <repo> --at <version> --reason <text> [--successor <repo>]` retires a repository in the grounds file, in two resumable runs.
- **The default branch must match the release:** press compares every file with the tag's and stops, naming those that differ, aside from the Pressed note and `pressed` status levels. Rolling back is the maintainer's change.
- **The first run** signs and pushes a missing tag, publishes the release, and proposes the Pressed note, with `pressed` status levels, through a Writ and a pull request, as [writing-changes](writing-changes.md) sets.
- **The second run**, once the note has landed, sets the description and archives.
- Press shows its plan and **asks before each stage**, only at a terminal; `--dry-run` asks nothing. Each run does only what isn't done.

## Options considered

- **A matching branch, a signed tag, asking at each stage (chosen):** the archive matches its release.
- **Pressing whatever the default branch holds:** least friction, but the archive wouldn't match.
- **A `--yes` flag:** convenient for scripts, but archiving changes how a repository appears to the world.

## Consequences

- Old, unsigned tags stay as they were made.
- Press needs Administration write, as well as prune's permissions.

## History

- 2026-12-15: decided as ADR-0013; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0013-press-mechanics.md).
- 2026-12-16: ADR-0017 made git its only tool, and refused a repository whose hooks can't scan the push.
- 2026-12-18: moved to this topic file, with its detailed rules in [press.md](../requirements/press.md) (#65).
- 2026-12-22: the first run also sets the status level to `pressed`, because a pressed repository kept claiming its old level (#111); [the old text](https://github.com/vixygrey/hedgewitch/blob/2dfddfb9b97ac3b125765d1adcfe2887613bb5a8/docs/decisions/press.md).
