---
area: drift
type: functional
sources: [the maintainer]
paths: [src/drift.rs]
anchored: false
---

# Drift

Requirements for `walk`'s drift check, in the format Muniment's [requirement-areas](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-areas.md) sets out.

## Purpose

Drift is a departure from the house style: a repository's glyph, its masthead, and the shared files every room carries.

## Requirements

- **DRIFT-1:** Every repository MUST be checked for a masthead at the `masthead` path, with `{repo}` replaced by its name, by default `.assets/{repo}-masthead.png`, and for its description's glyph only where `grounds.kdl` gives one.
  Test: `drift::tests::every_repository_is_checked_for_a_masthead`, `drift::tests::the_grounds_file_can_move_mastheads`, `drift::tests::repositories_with_no_glyph_configured_are_not_judged_on_one`
- **DRIFT-2:** `drift` MUST name at most one `baseline "owner/repository"`, with an optional `path` inside it, and a `file` or `sections` without a baseline MUST be an error.
  Test: `grounds::tests::shared_files_are_read_in_order_with_their_baseline`, `grounds::tests::shared_file_mistakes_are_errors`
- **DRIFT-3:** Each shared file MUST be listed once, as a path inside the repository.
  Test: `grounds::tests::shared_file_mistakes_are_errors`
- **DRIFT-4:** The baseline's copy of a shared file MUST be read from the baseline's `path`, with `dot-` in place of the `.` that starts any part of the file's path.
  Test: `drift::tests::baseline_copies_are_named_as_quickening_names_its_templates`
- **DRIFT-5:** A `file` MUST match the baseline's copy byte for byte.
  Test: `drift::tests::a_file_compared_byte_for_byte_must_match_exactly`
- **DRIFT-6:** A `sections` file MUST contain every `##` heading of the baseline's copy, and MAY add its own.
  Test: `drift::tests::a_file_compared_by_sections_needs_every_baseline_heading_and_may_add_its_own`
- **DRIFT-7:** Headings in fenced code, and headings of any other level, MUST NOT count as sections.
  Test: `drift::tests::headings_in_fenced_code_and_deeper_levels_are_not_sections`
- **DRIFT-8:** A shared file a repository lacks MUST be drift, however it is compared.
  Test: `drift::tests::a_missing_shared_file_is_drift_however_it_is_compared`
- **DRIFT-9:** Each shared-file finding MUST name the file, the baseline's copy as `owner/repository:path`, and what to change, and list the missing headings.
  Test: `walk::tests::a_walk_compares_shared_files_with_the_baseline`
- **DRIFT-10:** The baseline MUST be read once for each walk. When it can't be read, or lacks a listed file, every repository's report MUST carry the error.
  Test: `walk::tests::a_shared_file_the_baseline_lacks_is_an_error_in_every_report`

## Non-goals

- Fixing drift: `walk` only reports it.
- Judging a room's own files, its `README.md`, or its brand guide.
- Rebuilding a room's files from Quickening's templates for its kind.

## Related decisions

- [Shared files](../decisions/shared-files.md)
- [The walk report](../decisions/walk-report.md)
- [The grounds file](../decisions/grounds-file.md)

## History

- 2026-12-18: first recorded (#49).
