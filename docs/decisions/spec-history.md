---
status: accepted
date: 2026-12-21
area: tend
scope: repo
---

# Spec history

`tend --history` prints the History items that records, areas, and the threat model gained since the last release tag, comparing each file's History then and now, rather than reading dates or diff lines.
Back-dated items, reflowed items, and same-day releases come out right.
The cost is that an old item edited since the tag reads as gained.

## Decision

- The base is the nearest release tag, by commits, reachable from `HEAD`'s first parent, so a tagged release still finds the one before it; a first release compares with an empty base, so every History item is printed.
- `--since <REF>` names another base.
- A file renamed since the base is compared with its old path.
- The output is Markdown for release notes, as Muniment's [releases](https://github.com/vixygrey/muniment/blob/main/docs/decisions/releases.md) asks; [history](../requirements/history.md) has its format.
- It reads committed text only, prints nothing else, and changes nothing.

## Options considered

- **Each History compared with its text at the tag (chosen):** what was added, whatever its date or wrapping.
- **Items dated after the tag:** misses back-dated items and same-day releases.
- **Added lines in the diff:** a reflowed item reads as new, and a wrapped item comes out in pieces.

## Consequences

- The release workflow runs it before tagging, and pastes its output unedited.
- Fixing a typo in an old History item puts that item in the next release's notes.

## History

- 2026-12-21: first recorded (#95).
