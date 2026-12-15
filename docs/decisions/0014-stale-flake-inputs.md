# ADR-0014: A flake input is stale when the revision its flake.lock pins is older than 90 days

**Status:** Accepted
**Date:** 2026-12-15, in UTC
**Refs:** [#36](https://github.com/vixygrey/hedgewitch/issues/36), [ADR-0005](0005-detecting-overgrowth.md), [ADR-0011](0011-overgrowth-scope.md)

## Context

Overgrowth checks Cargo projects (ADR-0011) and notes that Nix flake inputs aren't checked yet.
In the estate, wychhollow commits a `flake.lock`; Hallow has a `flake.nix` but no lockfile.
A `flake.lock` is JSON: a `root` node names the flake's own inputs, each pointing at a node whose `locked` entry records where it was fetched from and, for inputs fetched from a forge or git, a `lastModified` time in seconds since 1970.
An input can instead `follow` another input's lock, as wychhollow's `home-manager` follows its `nixpkgs`.
Nothing about a lockfile says whether a newer revision exists without asking each input's source, and Nix needn't be installed to read one.

## Decision

- **Which flakes:** every committed `flake.lock`, read from the clone; Nix isn't needed and nothing is evaluated.
- **Which inputs:** the inputs the flake names directly. An input that follows another is judged through the one it follows, and inputs of inputs aren't reported, since they move only with their parents. An input with no `lastModified`, such as a local path, isn't judged.
- **Stale:** an input whose `lastModified` is more than 90 days before the walk. The finding gives the input's name, where it is locked to (such as `github:NixOS/nixpkgs`), its revision, the date, and its age in days.
- **Setting:** `grounds.kdl` can change the age in an `overgrowth` node, as `stale-input-days 90`, and the report's `settings` states the one used.
- A repository with a `flake.nix` and no `flake.lock` is noted: its inputs float, so nothing pins them to judge.

## Consequences

The check is fast and offline: one file per flake.
Age stands in for "outdated": an input locked 100 days ago is reported even if its source hasn't changed since, and one locked yesterday to a stale branch isn't.
Updating a stale input stays the maintainer's: `nix flake update <input>`.

## Alternatives considered

- **30 days:** catches drift in fast-moving inputs such as nixpkgs-unstable sooner, but reports more often than most rooms update.
- **Every locked input:** complete, but inputs of inputs can only be moved through their parents.
- **Asking each source for its newest revision:** an exact answer, but a request per input to forges Hedgewitch otherwise doesn't talk to, and Nix's own fetchers to do it properly.
