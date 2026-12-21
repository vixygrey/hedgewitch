---
status: accepted
date: 2026-12-21
area: tend
scope: repo
---

# Test vector checks

tend checks the shape of each test vector manifest and that each vector's file exists, rather than whether each vector gives its expected result. A manifest naming a file that is gone fails in CI, not in an outside verifier. The cost is that a wrong vector still passes `tend`.

## Decision

- Each `docs/formats/vectors/<format>/manifest.json` is checked, as Muniment's [formats-and-vectors](https://github.com/vixygrey/muniment/blob/main/docs/decisions/formats-and-vectors.md) sets out; [vectors](../requirements/vectors.md) has the rules.
- A manifest is an object whose `vectors` lists entries, each with `name`, `file`, and `expected`: `valid` with `hashes`, or `refused` with `reason`.
- Other keys are allowed, for each repository's tests.

## Options considered

- **Shape and files (chosen):** offline, and the same for every format.
- **Running each vector:** needs each format's reader.
- **A JSON Schema file:** a second format to keep in step.

## Consequences

- serde_json, already a dependency, parses manifests.
- Requirements citing refused vectors wait for a citation format.

## History

- 2026-12-21: first recorded (#92).
