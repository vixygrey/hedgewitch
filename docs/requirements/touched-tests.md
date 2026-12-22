---
area: touched-tests
type: functional
sources: [Muniment]
paths: [src/touched.rs]
anchored: false
---

# Touched tests

Requirements for how `tend --base` notes the requirements whose tests a change touches.

## Purpose

`tend` tells a reviewer which requirements cite a test the change touches, without failing anything.

## Requirements

- **TOUCH-1:** When `--base` is given, `tend` MUST read as changed lines each line that the change from the merge base of `<base>` and `HEAD` to `HEAD` adds or removes, in every file but binary ones, without rename detection.
  Test: `touched::tests::added_and_removed_lines_are_read`
  Why: [touched-tests](../decisions/touched-tests.md)
- **TOUCH-2:** `tend` MUST look for an added line's enclosing lines in its file at `HEAD`, and for a removed line's in its file at the merge base.
  Test: `touched::tests::added_and_removed_lines_are_read`
  Why: [touched-tests](../decisions/touched-tests.md)
- **TOUCH-3:** `tend` MUST take as a changed line's enclosing lines each non-blank line above it with fewer leading space and tab characters, each counting 1, than every non-blank line after it up to and including the changed line.
  Test: `touched::tests::enclosing_lines_are_found_by_indentation`
  Why: [touched-tests](../decisions/touched-tests.md)
- **TOUCH-4:** When a test's short name, its `Test:` name after the last `::` or the whole name when it has none, is in a changed or enclosing line with no Unicode letter, digit, or `_` just before or after it, `tend` MUST treat the test as touched.
  Test: `touched::tests::a_test_is_touched_by_its_short_name`
  Why: [touched-tests](../decisions/touched-tests.md)
- **TOUCH-5:** When a requirement in any area, anchored or not, names a touched test on its `Test:` line, `tend` MUST print one note at the line holding its ID, naming the ID and the full names of its touched tests in the order that line gives them.
  Example: `docs/requirements/slices.md:14: note: SLICE-3 cites tests this change touches: slices::tests::a, slices::tests::b`
  Test: `touched::tests::each_requirement_is_noted_once`
  Why: [touched-tests](../decisions/touched-tests.md)
- **TOUCH-6:** `tend` MUST print notes on the stream it prints problems on, after the problems and warnings, sorted by area path and then by line.
  Test: `touched::tests::each_requirement_is_noted_once`
  Why: [touched-tests](../decisions/touched-tests.md)
- **TOUCH-7:** `tend` MUST exit with the same status whether or not it prints notes.
  Test: `tend_notes_requirements_whose_tests_a_change_touches`
  Why: [touched-tests](../decisions/touched-tests.md)
- **TOUCH-8:** `tend` MUST NOT count notes in its summary line.
  Test: `tend_notes_requirements_whose_tests_a_change_touches`
  Why: [touched-tests](../decisions/touched-tests.md)
- **TOUCH-9:** If `--base` isn't given, `tend` MUST print no notes.
  Test: `touched::tests::no_base_no_notes`
  Why: [touched-tests](../decisions/touched-tests.md)

## Non-goals

- Tests no requirement cites.
- Judging whether a test change weakens a test: that is review's.

## Related decisions

- [Touched tests](../decisions/touched-tests.md)
- [Requirement area checks](../decisions/requirement-area-checks.md)

## History

- 2026-12-21: first recorded (#88).
- 2026-12-22: requirements link the record that explains them, because Muniment's requirement-metadata asks for it (#129); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/touched-tests.md).
