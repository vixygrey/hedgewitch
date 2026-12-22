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

- **DRIFT-1:** `walk` MUST check that every repository has a file at the `masthead` path on its default branch, with `{repo}` replaced by its name without the owner, by default `.assets/{repo}-masthead.png`, and, only where `grounds.kdl` gives a glyph, that its GitHub description starts with it.
  Test: `drift::tests::every_repository_is_checked_for_a_masthead`, `drift::tests::the_grounds_file_can_move_mastheads`, `drift::tests::repositories_with_no_glyph_configured_are_not_judged_on_one`
  Why: [walk-report](../decisions/walk-report.md)
- **DRIFT-2:** If `drift` names more than one `baseline "owner/repository"`, or a `file` or `sections` without one, `walk` MUST stop with an error naming it; the baseline's optional `path` is a directory inside it, its root by default.
  Test: `grounds::tests::shared_files_are_read_in_order_with_their_baseline`, `grounds::tests::shared_file_mistakes_are_errors`
  Why: [shared-files](../decisions/shared-files.md)
- **DRIFT-3:** If the grounds file lists a shared file twice, or as a path that isn't relative and inside the repository, `walk` MUST stop with an error naming it.
  Test: `grounds::tests::shared_file_mistakes_are_errors`
  Why: [shared-files](../decisions/shared-files.md)
- **DRIFT-4:** The baseline's copy of a shared file MUST be read from the baseline's `path`, with `dot-` in place of the `.` that starts any part of the file's path.
  Example: `.github/workflows/ci.yml` is read as `dot-github/workflows/ci.yml`
  Test: `drift::tests::baseline_copies_are_named_as_quickening_names_its_templates`
  Why: [shared-files](../decisions/shared-files.md)
- **DRIFT-5:** When a `file` differs from the baseline's copy in any byte, `walk` MUST report it as drift.
  Test: `drift::tests::a_file_compared_byte_for_byte_must_match_exactly`
  Why: [shared-files](../decisions/shared-files.md)
- **DRIFT-6:** When a `sections` file lacks a `##` heading of the baseline's copy, compared by its trimmed text, `walk` MUST report it as drift; headings it adds MUST NOT be.
  Test: `drift::tests::a_file_compared_by_sections_needs_every_baseline_heading_and_may_add_its_own`
  Why: [shared-files](../decisions/shared-files.md)
- **DRIFT-7:** The `sections` comparison MUST NOT count headings in code fenced with backticks or tildes, or headings of any other level, as sections.
  Test: `drift::tests::headings_in_fenced_code_and_deeper_levels_are_not_sections`
  Why: [shared-files](../decisions/shared-files.md)
- **DRIFT-8:** When a repository lacks a shared file, `walk` MUST report it as drift, however it is compared.
  Test: `drift::tests::a_missing_shared_file_is_drift_however_it_is_compared`
  Why: [shared-files](../decisions/shared-files.md)
- **DRIFT-9:** The finding for a shared file MUST name the file, the baseline's copy as `owner/repository:path`, and what to change, and list the missing headings.
  Test: `walk::tests::a_walk_compares_shared_files_with_the_baseline`
  Why: [shared-files](../decisions/shared-files.md)
- **DRIFT-10:** The baseline MUST be read once for each walk. When it can't be read, or lacks a listed file, every repository's report MUST carry the error.
  Test: `walk::tests::a_shared_file_the_baseline_lacks_is_an_error_in_every_report`
  Why: [shared-files](../decisions/shared-files.md)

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
- 2026-12-22: requirements open in an EARS form, link the record that explains them, and say exactly what the code does, because Muniment's requirement-areas and requirement-metadata ask for both and a cold read found them unclear (#127); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/drift.md).
