---
spec: anchored-specs
type: functional
sources: [Muniment]
paths: [src/requirements.rs]
anchored: false
---

# Anchored specs

Requirements for how `tend` checks an anchored spec against the repository's tests and a change, as Muniment's [specs](https://github.com/vixygrey/muniment/blob/main/docs/decisions/specs.md) sets out.

## Purpose

An anchored spec's tests exist, and a change to its code touches it.

## Requirements

- **ANCHORED-1:** `tend` MUST read a test list a name per line, as printed, dropping a trailing `: test` or `: bench`.
  Test: `requirements::tests::test_lists_are_read_as_printed_without_rusts_suffixes`
  Why: [spec-checks](../decisions/spec-checks.md)
- **ANCHORED-2:** `tend` MUST fail each `Test:` name in an anchored spec that isn't in the test list `--tests` gives, from a file or `-` for stdin; without one, an anchored spec that names tests fails.
  Test: `requirements::tests::an_anchored_areas_tests_must_be_in_the_test_list`, `tend_checks_anchored_areas_against_a_test_list_from_stdin_or_a_file`
  Why: [spec-checks](../decisions/spec-checks.md)
- **ANCHORED-3:** When `--base` is given and `git diff <base>...HEAD` changes a file an anchored spec's `paths` match, as glob pathspecs, but not the spec, `tend` MUST fail the spec.
  Test: `requirements::tests::a_change_to_an_anchored_areas_paths_must_touch_the_area`
  Why: [spec-checks](../decisions/spec-checks.md)
- **ANCHORED-4:** If a test list can't be read, or git doesn't know the base, `tend` MUST stop with exit status 3.
  Test: `tend_checks_anchored_areas_against_a_test_list_from_stdin_or_a_file`, `requirements::tests::a_change_to_an_anchored_areas_paths_must_touch_the_area`
  Why: [spec-checks](../decisions/spec-checks.md)

## Non-goals

- Running the tests: the listing command and CI do that.

## Related decisions

- [Spec checks](../decisions/spec-checks.md)
- Muniment's [specs](https://github.com/vixygrey/muniment/blob/main/docs/decisions/specs.md)

## History

- 2026-12-25: first recorded, from [specs](specs.md) (#144).
