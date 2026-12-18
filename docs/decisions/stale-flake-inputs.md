---
status: accepted
date: 2026-12-18
area: overgrowth
scope: repo
---

# Stale flake inputs

A flake input is stale when the revision its flake.lock pins is more than 90 days old, judged from the lockfile alone, rather than by asking each input's source. Nix needn't be installed, and nothing is fetched. The cost is that an old input with nothing newer is still reported.

## Decision

- Every committed `flake.lock` is read from the clone; Nix isn't needed, and nothing is evaluated.
- Only the flake's direct inputs are judged; one that follows another is judged through it, and an input with no `lastModified`, such as a local path, isn't judged.
- An input is **stale** when its `lastModified` is more than 90 days before the walk. The finding gives its name, where it is locked to, its revision, the date, and its age.
- `grounds.kdl`'s `overgrowth` node can set `stale-input-days`, and the report states the one used.
- A `flake.nix` with no `flake.lock` is noted.

## Options considered

- **90 days, from the lockfile (chosen):** fast and offline.
- **30 days:** catches drift in fast-moving inputs sooner, but reports more often than most repositories update.
- **Asking each source for its newest revision:** exact, but a request per input to forges Hedgewitch otherwise doesn't talk to.

## Consequences

- Age stands in for "outdated": an input locked long ago is reported even if nothing newer exists.
- Updating a stale input stays the maintainer's: `nix flake update <input>`.

## History

- 2026-12-15: decided as ADR-0014; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0014-stale-flake-inputs.md).
- 2026-12-18: moved to this topic file, with its detailed rules in [overgrowth.md](../requirements/overgrowth.md) (#65).
