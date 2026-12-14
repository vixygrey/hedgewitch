# ADR-0006: The JSON report carries an integer schema_version and a JSON Schema for each version

**Status:** Accepted
**Date:** 2026-12-14, in UTC
**Refs:** [#7](https://github.com/vixygrey/hedgewitch/issues/7)

## Context

`walk --json` is for agents and scripts, which need to know when the report's shape changes and what it holds.
Issue #7 asks for a documented, versioned schema.

## Decision

- The report's top-level object carries `"schema_version"`, an integer starting at 1.
- Adding a field doesn't change the version. Removing or renaming a field, or changing what a field means, increments it.
- A JSON Schema file for each version is checked into the repository, and a test validates `walk --json` output against the current one.
- The README documents the schema and where to find it.

## Consequences

Consumers check one integer and know whether they understand the report; additions never break them.
Every report change updates the schema file in the same change, and the test fails until it does.
A breaking change means a new version and its own schema file.

## Alternatives considered

- **A semver string:** says more, but it is one more thing to keep right by hand, and consumers mostly check the major version anyway.
- **No version, documentation only:** least work, but consumers can't tell when the report changed.
