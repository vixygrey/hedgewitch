---
status: accepted
area: tend
scope: repo
---

# Test vector checks

tend checks the shape of each test vector manifest and that each vector's file exists, rather than whether each vector gives its expected result. A manifest naming a file that is gone fails in CI, not in an outside verifier. The cost is that a wrong vector still passes `tend`.

## Decision

- Each `docs/formats/vectors/<format>/manifest.json` is checked, as Muniment's [formats-and-vectors](https://github.com/vixygrey/muniment/blob/main/docs/decisions/formats-and-vectors.md) sets out; [vectors](../specs/vectors.md) has the rules.
- A manifest is an object whose `vectors` lists entries, each with `name`, `file`, and `expected`: `valid` with `hashes`, or `refused` with `reason`.
- Other keys are allowed, for each repository's tests.
- A requirement cites a refused vector on a `Vector: <format>/<name>` line; in a spec listing formats in `formats`, a `MUST refuse` requirement without one fails, and so does a refused entry no such requirement cites.

## Options considered

- **Shape and files (chosen):** offline, and the same for every format.
- **Running each vector:** needs each format's reader.
- **A JSON Schema file:** a second format to keep in step.

## Consequences

- serde_json, already a dependency, parses manifests.
- Refusals are found by `MUST refuse` as VECTORS-13 reads it, in a format spec, as Muniment words the rule.

## History

- 2026-12-21: first recorded (#92).
- 2026-12-22: requirements and refused vectors cite each other, because vixygrey/muniment#54 gave the citation a format (#112); [the old text](https://github.com/vixygrey/hedgewitch/blob/fa718ec9d7c0e9e137de595510e9f1e2dc5f02a3/docs/decisions/vector-checks.md).
- 2027-01-01: only a format spec's refusals need vectors, because vixygrey/muniment#85 limits the rule to them (#166); [the old text](https://github.com/vixygrey/hedgewitch/blob/23b2dc0792c9893d9704e2fd61336875f5d78023/docs/decisions/vector-checks.md).
