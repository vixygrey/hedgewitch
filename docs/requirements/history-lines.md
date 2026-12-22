---
area: history-lines
type: functional
sources: [Muniment]
paths: [src/history_lines.rs, src/tend.rs, src/requirements.rs]
anchored: false
---

# History lines

Requirements for how `tend` checks the History of records and areas, as Muniment's [record-format](https://github.com/vixygrey/muniment/blob/main/docs/decisions/record-format.md) sets out.

## Purpose

`tend` fails History lines out of the estate's two forms, so release notes, built from them, read alike, and fails a record dated in frontmatter as well as by its first History line.
LINES-1 to LINES-9 are the whole of what `tend` enforces of Muniment's record-format.
Each failure here warns in versions before v0.5.0 and fails from it, as [TEND-15](tend.md) sets out.

## Requirements

- **LINES-1:** `tend` MUST check the History items of each `docs/decisions/*.md` and `docs/requirements/*.md` other than `README.md` and `_template.md`, as LINES-2 to LINES-9 set out, an item being read as [HISTORY-8](history.md) reads it, and a failure naming its first line.
  Test: `history_lines::tests::records_and_areas_are_checked`
  Why: [history-line-checks](../decisions/history-line-checks.md)
- **LINES-2:** If an area has no `## History` heading, or its History has no items, `tend` MUST fail, saying it needs a first item such as `YYYY-MM-DD: first recorded (#N).`
  Test: `history_lines::tests::an_area_needs_a_history`
  Why: [history-line-checks](../decisions/history-line-checks.md)
- **LINES-3:** If an item's date is earlier than the item before it, `tend` MUST fail on that item, whatever the items' dates; equal dates pass.
  Test: `history_lines::tests::items_run_oldest_first`
  Why: [history-line-checks](../decisions/history-line-checks.md)
- **LINES-4:** If the first item isn't its date, a colon and a space, `first recorded`, optionally a comma and any text, then a space and `(<refs>).` ending the item, `(<refs>)` being its last parenthesised group, `tend` MUST fail, matching case-sensitively.
  Example: `2026-12-21: first recorded, from [requirement-areas](requirement-areas.md) (#15).` passes.
  Test: `history_lines::tests::the_first_item_is_first_recorded`
  Why: [history-line-checks](../decisions/history-line-checks.md)
- **LINES-5:** `tend` MUST read `<refs>` as one or more refs joined by a comma and a space, each `#N`, `owner/repo#N`, or a Markdown link whose text is `#N`, `repo#N`, or `owner/repo#N`, N being a positive integer and a link's target unchecked.
  Test: `history_lines::tests::refs_are_read_as_written`
  Why: [history-line-checks](../decisions/history-line-checks.md)
- **LINES-6:** If an item after the first, dated on or after the fixed date 2026-12-22, doesn't end with a space and `(<refs>); [the old text](<link>).`, its link text exactly `the old text`, `tend` MUST fail on it, checking nothing before `(<refs>)`.
  Test: `history_lines::tests::later_items_end_with_the_old_text`
  Why: [history-line-checks](../decisions/history-line-checks.md)
- **LINES-7:** If an item matching LINES-6 has a `<link>` that isn't `https://github.com/<owner>/<repo>/blob/<commit>/<path>`, with no query or fragment, each part non-empty and `<commit>` 40 lowercase hex digits, `tend` MUST fail on it.
  Test: `history_lines::tests::old_text_links_name_a_commit`
  Why: [history-line-checks](../decisions/history-line-checks.md)
- **LINES-8:** If such a link's `<owner>/<repo>` matches `origin` as [TEND-3](tend.md) reads it, ignoring case, git holds `<commit>` without fetching, and `<commit>` isn't `HEAD` or an ancestor of it, or holds no file at `<path>`, `tend` MUST fail on the item.
  Test: `history_lines::tests::old_text_commits_are_checked_when_git_has_them`
  Why: [history-line-checks](../decisions/history-line-checks.md)
- **LINES-9:** If a record's frontmatter holds `date`, whatever its value, `tend` MUST fail, saying its first History line dates it.
  Test: `history_lines::tests::a_date_in_frontmatter_is_staged`
  Why: [history-line-checks](../decisions/history-line-checks.md)

## Non-goals

- Whether a change line's `because` clause gives a real reason: review checks that.
- The ending of items dated before 2026-12-22, other than a first item: Muniment's record-format leaves them as written.
- `date` in an area's frontmatter: areas have none.
- Links into other repositories, and commits a shallow clone lacks: `tend` runs offline.

## Related decisions

- [History line checks](../decisions/history-line-checks.md)
- Muniment's [record-format](https://github.com/vixygrey/muniment/blob/main/docs/decisions/record-format.md)

## History

- 2026-12-22: first recorded (#121).
- 2026-12-22: requirements link the record that explains them, because Muniment's requirement-metadata asks for it (#130); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/history-lines.md).
