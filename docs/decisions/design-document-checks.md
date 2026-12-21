---
status: accepted
date: 2026-12-21
area: tend
scope: repo
---

# Design document checks

tend checks each design file's size, frontmatter, and not-built markers, and writes the design index, offline, rather than asking GitHub whether a marker's issue is still open. CI needs no token for it. The cost is that a closed issue behind a marker shows only in `walk`'s report.

## Decision

- `docs/design.md` and `docs/design/*.md` are checked, as Muniment's [design-documents](https://github.com/vixygrey/muniment/blob/main/docs/decisions/design-documents.md) sets out; [design-documents](../requirements/design-documents.md) has the rules.
- Words are counted as records' are, without fenced or indented code.
- `decisions` names records in `docs/decisions/`, and `areas` areas in `docs/requirements/`, by file name without `.md`.
- `--index` writes `docs/design/README.md`'s table, as it writes the decision index.

## Options considered

- **Offline checks in `tend` (chosen):** CI needs no token, and `walk` already reads GitHub.
- **Asking GitHub from `tend`:** a token in every CI run.
- **Links instead of topic names:** longer frontmatter, same check.

## Consequences

- Design files over 2,500 words are split in the issues that adopt these checks, not by `tend`.
- A marker's closed issue is reported later, by `walk`.

## History

- 2026-12-21: first recorded (#91).
