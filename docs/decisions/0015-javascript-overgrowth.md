# ADR-0015: JavaScript overgrowth reads each committed lockfile through pnpm or npm, asks the registry for the newest releases, and scans leniently for unused packages

**Status:** Accepted
**Date:** 2026-12-15, in UTC
**Refs:** [#35](https://github.com/vixygrey/hedgewitch/issues/35), [ADR-0005](0005-detecting-overgrowth.md), [ADR-0011](0011-overgrowth-scope.md)

## Context

Overgrowth checks Cargo projects (ADR-0011) and notes that npm dependencies aren't checked yet.
The estate's JavaScript projects use pnpm (vixentec-site, hallow, wychhollow's `cdk/`) and npm (truenorth-mcp); Quickening's templates commit no lockfile.
Measured on 2026-12-15 with pnpm 12.3.4 and npm 11.21.3, on vixentec-site, hallow, wychhollow, truenorth-mcp, and quickening: run from outside the project, `pnpm list --lockfile-only --json -r --dir <project>` and `npm ls --package-lock-only --json --prefix <project>` print each direct dependency's locked version without installing anything or running scripts, and `npm view <package> version` answers in about 0.4 seconds.
Package managers obey project configuration: pnpm can switch itself to the version a `packageManager` field names, downloading it, and runs a `.pnpmfile.cjs` from the project.
Unlike Cargo's, npm's version ranges have no dry-run resolver Hedgewitch could ask for the newest compatible version without reimplementing them.
Many JavaScript packages are used without being imported: command-line tools named in scripts, plugins named in configuration, type packages.

## Decision

- **Projects:** every directory with a committed `package.json` and a `pnpm-lock.yaml`, `package-lock.json`, or `npm-shrinkwrap.json` beside it. With pnpm, the lockfile's workspace members are checked too. Any other `package.json` isn't checked, and the report notes it: unlike Cargo's, an npm lockfile doesn't cover a package in a directory below it unless that package is a workspace member.
- **Locked versions:** read in a temporary checkout with `pnpm list --lockfile-only --json -r` or `npm ls --package-lock-only --json`, run from the cache directory, with pnpm's `.pnpmfile.cjs` ignored and its switching to other pnpm versions turned off. Nothing is installed and no script runs.
- **Outdated:** for each direct dependency with a registry version, `npm view` gives the newest release and the commands the package installs, up to 8 at a time. A dependency behind it is reported with its locked and newest versions. There is no "compatible update" for JavaScript. A package the registry doesn't have, such as a private one, is noted.
- **Possibly unused:** a direct dependency whose name appears in none of its project's text files and file names, other than its `package.json`'s dependency lists and the lockfiles. A `@types/x` package counts as used when `x` appears, and any package counts as used when one of its commands appears, such as typescript's `tsc`. The finding names this method, and calls the dependency possibly unused.
- **Findings** share Cargo's `outdated` and `possibly_unused` kinds, with a new `ecosystem` field, `cargo` or `npm`, and `optional` among dependency kinds.
- **pnpm or npm missing** is an error for that repository, and the walk goes on.

## Consequences

Every JavaScript project with a lockfile in the estate is checked; template `package.json` files without one are noted on every walk.
The check needs pnpm or npm installed, and the registry over the network: about 0.4 seconds per dependency, eight at a time.
Without a compatible-update column, a report can't say whether `pnpm update` would fix a finding or whether `package.json` needs a new range.
The name scan rarely flags a used package, since nearly every use names the package somewhere; it misses a package whose name appears only in an unrelated word or a comment.

## Alternatives considered

- **Installing with scripts off, then `pnpm outdated`:** gives compatible and newest versions, but downloads every package of every project on every walk.
- **Reading the lockfiles in Rust and asking the registry over HTTP:** no pnpm or npm needed, but a YAML parser and an HTTP client as new dependencies, and two lockfile formats to keep up with.
- **Outdated only:** no false positives, but forgotten packages would go unreported.
- **A strict import scan:** finds more unused packages, but flags every tool used only from a script or a configuration file.
