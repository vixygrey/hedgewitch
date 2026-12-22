---
status: accepted
date: 2026-12-21
area: tend
scope: repo
---

# Status checks

tend reads the status level from one fixed line in the README and one in AGENTS.md, and fails when either is missing, off Muniment's list, or different from the other, rather than comparing free wording. A plain comparison keeps the two files in step. The cost is that the levels are spelled exactly as listed.

## Decision

- The README's level is on its line starting `> **Status: `, and AGENTS.md's on its line starting `**Current status: `, each up to the first `.**`; [status](../requirements/status.md) has the rules.
- The levels are copied into `tend` from Muniment's [status](https://github.com/vixygrey/muniment/blob/main/docs/decisions/status.md) record, and matched exactly.
- A task ID in the paragraph holding either line fails.

## Options considered

- **Two fixed lines, compared exactly (chosen):** no prose to interpret.
- **The level found anywhere in the text:** more wordings pass, but by guessing.
- **The README alone:** AGENTS.md, which agents read first, could still drift.

## Consequences

- Nine repositories rewrite their status lines in their adoption issues, Hedgewitch's in #97.
- A level Muniment adds needs a `tend` release.
- `press` sets each level present to `pressed`, the last on Muniment's list, when it retires a repository ([press](press.md)).

## History

- 2026-12-21: first recorded (#93).
- 2026-12-22: `press` sets the level to `pressed`, because it was the one step that changes it (#111); [the old text](https://github.com/vixygrey/hedgewitch/blob/2dfddfb9b97ac3b125765d1adcfe2887613bb5a8/docs/decisions/status-checks.md).
