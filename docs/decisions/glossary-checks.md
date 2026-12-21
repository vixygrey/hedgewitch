---
status: accepted
date: 2026-12-21
area: tend
scope: repo
---

# Glossary checks

tend checks each glossary entry's shape and links, and warns where a decision record or requirement area uses a phrase an entry lists under `Not:`, rather than judging what entries mean. A second name for one thing shows up in review. The cost is a string match that can't tell a phrase used in another sense.

## Decision

- `docs/glossary.md` is checked where it exists, as Muniment's [glossary](https://github.com/vixygrey/muniment/blob/main/docs/decisions/glossary.md) sets out; [glossaries](../requirements/glossaries.md) has the rules.
- Each top-level list item is an entry: a term in bold, an optional parenthesis, a colon, and its meaning, with an optional `Not:` line.
- `Not:` phrases are matched as whole words, ignoring case, outside code.

## Options considered

- **Shape, links, and `Not:` phrases (chosen):** a plain string match catches the drift that happens.
- **Every term used in its glossary sense:** needs meaning, which no check has.
- **Only the shape:** avoided synonyms go unseen.

## Consequences

- A phrase used rightly in another sense warns, and is written another way or put in code.
- Hexward's glossary moves the colon after the bold term.

## History

- 2026-12-21: first recorded (#89).
