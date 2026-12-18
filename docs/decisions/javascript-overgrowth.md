---
status: accepted
date: 2026-12-18
area: overgrowth
scope: repo
---

# JavaScript overgrowth

JavaScript overgrowth reads each committed lockfile through pnpm or npm from outside the project, asks the registry for the newest releases, and scans leniently for unused packages, rather than installing them. Nothing from the project runs. The cost is that the newest release isn't always a compatible one.

## Decision

- A **project** is a directory with a committed `package.json` and a `pnpm-lock.yaml`, `package-lock.json`, or `npm-shrinkwrap.json` beside it, with pnpm's workspace members. Any other `package.json` is noted.
- **Locked versions** come from `pnpm list --lockfile-only` or `npm ls --package-lock-only`, run from the cache directory in a temporary checkout, with `.pnpmfile.cjs` ignored and pnpm's version switching off. Nothing is installed, and no script runs.
- **Outdated:** `npm view` gives each direct dependency's newest release, eight at a time.
- **Possibly unused:** a direct dependency named nowhere in its project's files, other than its manifest and lockfiles, counting `@types/x` as used with `x`, and a package as used when one of its commands appears.
- Findings share Cargo's kinds, with an `ecosystem` field.

## Options considered

- **Lockfiles through pnpm or npm, and the registry (chosen):** runs nothing from the project.
- **Installing with scripts off, then `pnpm outdated`:** gives compatible versions, but downloads every package on every walk.
- **A strict import scan:** finds more, but flags every tool used only from a script or configuration file.

## Consequences

- It needs pnpm or npm, and the registry, about 0.4 seconds per dependency.
- With no compatible-update column, a finding can't say whether `pnpm update` fixes it.

## History

- 2026-12-15: decided as ADR-0015; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0015-javascript-overgrowth.md).
- 2026-12-18: moved to this topic file, with its detailed rules in [overgrowth.md](../requirements/overgrowth.md) (#65).
