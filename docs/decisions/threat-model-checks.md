---
status: accepted
date: 2026-12-21
area: tend
scope: repo
---

# Threat model checks

tend reads a threat model's threats from one table with fixed column labels, and fails a threat whose cited requirement doesn't exist or is retired, rather than reading threats from free prose. A table says which threat cites what, so broken citations show in CI when an area changes. The cost is a table every threat model must adopt.

## Decision

- `docs/threat-model.md` is checked where it exists, as Muniment's [threat-model](https://github.com/vixygrey/muniment/blob/main/docs/decisions/threat-model.md) sets out; [threat-models](../requirements/threat-models.md) has the rules.
- The Threats section holds one table with the columns `ID`, `Threat`, `Type`, `Countered by`, and `Strength`, in any order, among any others.
- `Countered by` lists requirement IDs, or says `Accepted: <reason>; by <who>; review by YYYY-MM-DD`.
- Threat IDs are retired in a History section, as requirement IDs are.

## Options considered

- **One table with fixed column labels (chosen):** Hexward's and Briarcrypt's threat models are tables already.
- **A list, like requirement areas:** one parser, but every threat model rewritten.
- **IDs found anywhere in the prose:** no format to adopt, but nothing to say which threat cites what.

## Consequences

- Extra columns, such as a themed name, stay free.
- Ranges such as `UNLOCK-1 to UNLOCK-12` are written out ID by ID.
- Whether a review date has passed is `walk`'s, in #100.

## History

- 2026-12-21: first recorded (#90).
