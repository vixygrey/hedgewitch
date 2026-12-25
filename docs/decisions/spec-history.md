---
status: accepted
area: tend
scope: repo
---

# Spec history

`tend --history` prints the History items that records, specs, and the threat model gained since the last release tag, comparing each file's History then and now, rather than reading dates or diff lines.
Back-dated items, reflowed items, and same-day releases come out right.
The cost is that an old item edited since the tag reads as gained.

## Decision

- The base is the nearest release tag, by commits, reachable from `HEAD`'s first parent, so a tagged release still finds the one before it; a first release compares with an empty base, so every History item is printed.
- `--since <REF>` names another base.
- A file renamed since the base is compared with its old path, found by git or, failing that, by its first History item.
- Items compare without link targets, so moving a linked file gains no item.
- The output is Markdown for release notes, as Muniment's [releases](https://github.com/vixygrey/muniment/blob/main/docs/decisions/releases.md) asks; [history](../specs/history.md) has its format.
- It reads committed text only, prints nothing else, and changes nothing.

## Options considered

- **Each History compared with its text at the tag (chosen):** what was added, whatever its date or wrapping.
- **Items dated after the tag:** misses back-dated items and same-day releases.
- **Added lines in the diff:** a reflowed item reads as new, and a wrapped item comes out in pieces.

## Consequences

- The release workflow runs it before tagging, and pastes its output unedited.
- Fixing a typo in an old History item puts that item in the next release's notes; changing only a link target doesn't.

## History

- 2026-12-21: first recorded (#95).
- 2026-12-25: a rename git misses pairs by its first History item, and items compare without link targets, because v0.6.0's notes listed 14 old items that moving `docs/requirements/` had renamed or relinked (#148); [the old text](https://github.com/vixygrey/hedgewitch/blob/cfd9d19c498daa83b7d25fabc1c1629a7dfdb755/docs/decisions/spec-history.md).
