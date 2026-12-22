---
area: requirement-ids
type: functional
sources: [Muniment]
paths: [src/requirements.rs]
anchored: false
---

# Requirement IDs

Requirements for how `tend` keeps each requirement ID to one meaning, as Muniment's [requirement-ids](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-ids.md) sets out.

## Purpose

`tend` reads retired IDs from an area's History, and fails an ID that was dropped, reused, or removed since the base without a retirement line.

## Requirements

- **IDS-1:** `tend` MUST accept a `## History` section as an area's last section, directly after `Related decisions`.
  Test: `requirements::tests::an_area_may_end_with_a_history`
  Why: [requirement-ids](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-ids.md)
- **IDS-2:** If an area's History is not one non-empty list whose every item starts with a date `YYYY-MM-DD: `, `tend` MUST fail.
  Test: `requirements::tests::a_history_is_one_list_of_dated_items`
  Why: [requirement-ids](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-ids.md)
- **IDS-3:** When a History item holds `retired PREFIX-N`, with N followed by a non-digit or the item's end, `tend` MUST treat that ID as retired, and check nothing after it, `, now OTHER-M` included.
  Test: `requirements::tests::history_lines_retire_ids`
  Why: [requirement-ids](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-ids.md)
- **IDS-4:** If a History item retires an ID whose prefix is not the area's, `tend` MUST fail.
  Test: `requirements::tests::an_area_retires_only_its_own_ids`
  Why: [requirement-ids](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-ids.md)
- **IDS-5:** If a number from 1 to the highest ID used, under `Requirements` or retired, is neither a requirement nor retired, `tend` MUST fail, naming the missing ID as `PREFIX-N`.
  Test: `requirements::tests::a_gap_in_the_ids_needs_a_retirement_line`
  Why: [requirement-ids](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-ids.md)
- **IDS-6:** If a requirement opens with a retired ID, `tend` MUST fail.
  Test: `requirements::tests::a_retired_id_is_never_reused`
  Why: [requirement-ids](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-ids.md)
- **IDS-7:** When `--base <rev>` is given, if an ID under `Requirements` in the area's copy from `git show <rev>:<path>` is neither a requirement nor retired in the area, `tend` MUST fail.
  Test: `requirements::tests::an_id_removed_since_the_base_needs_a_retirement_line`
  Why: [requirement-ids](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-ids.md)
- **IDS-8:** When `--base` is given and the base has no file at an area's path, `tend` MUST NOT compare that area's IDs.
  Test: `requirements::tests::a_new_area_has_no_base_to_compare`
  Why: [requirement-ids](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-ids.md)

## Non-goals

- Threat IDs: `tend` checks them with the threat model (#90).
- An area deleted since the base: review sees the deletion in the diff.
- Judging a retirement's reason: that is review's.

## Related decisions

- [Requirement area checks](../decisions/requirement-area-checks.md)
- Muniment's [requirement-ids](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-ids.md)

## History

- 2026-12-21: first recorded (#87).
- 2026-12-22: requirements link the record that explains them, because Muniment's requirement-metadata asks for it (#130); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/requirement-ids.md).
