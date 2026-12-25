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

An anchored spec's tests exist, and a change to its code touches it, or one of the change's commits says why it doesn't.

## Requirements

- **ANCHORED-1:** `tend` MUST read a test list a name per line, as printed, dropping a trailing `: test` or `: bench`.
  Test: `requirements::tests::test_lists_are_read_as_printed_without_rusts_suffixes`
  Why: [spec-checks](../decisions/spec-checks.md)
- **ANCHORED-2:** `tend` MUST fail each `Test:` name in an anchored spec that isn't in the test list `--tests` gives, from a file or `-` for stdin; without one, an anchored spec that names tests fails.
  Test: `requirements::tests::an_anchored_areas_tests_must_be_in_the_test_list`, `tend_checks_anchored_areas_against_a_test_list_from_stdin_or_a_file`
  Why: [spec-checks](../decisions/spec-checks.md)
- **ANCHORED-3:** When `--base` is given and `git diff <base>...HEAD` changes a file an anchored spec's `paths` match, as glob pathspecs, but not the spec, `tend` MUST fail the spec, unless ANCHORED-5 counts it as touched.
  Test: `requirements::tests::a_change_to_an_anchored_areas_paths_must_touch_the_area`
  Why: [spec-checks](../decisions/spec-checks.md)
- **ANCHORED-4:** If a test list can't be read, or git doesn't know the base, `tend` MUST stop with exit status 3.
  Test: `tend_checks_anchored_areas_against_a_test_list_from_stdin_or_a_file`, `requirements::tests::a_change_to_an_anchored_areas_paths_must_touch_the_area`
  Why: [spec-checks](../decisions/spec-checks.md)
- **ANCHORED-5:** When `--base` is given, `tend` MUST count a spec as touched when a commit `git rev-list <base>..HEAD` lists, merges included, carries a `Spec-unchanged: <spec>, <reason>` trailer naming it, a commit able to carry several. It MUST read trailers as `git interpret-trailers --parse` prints them with no `trailer.*` configuration, the key in any case, and a trailer's spec as its text before the first comma, trimmed and matched case-sensitively.
  Example: `Spec-unchanged: slices, moves parsing into its own module` counts the `slices` spec as touched.
  Test: `requirements::tests::a_spec_unchanged_trailer_counts_as_touching_the_spec`
  Why: [spec-checks](../decisions/spec-checks.md)
- **ANCHORED-6:** When `--base` is given, if a `Spec-unchanged:` trailer in those commits names no spec, anchored or not, or has no comma or nothing after it once trimmed, `tend` MUST fail, naming the commit in place of `path:line`.
  Example: `abc1234: Spec-unchanged: slice, moves parsing: no spec is named slice.`
  Test: `requirements::tests::a_spec_unchanged_trailer_needs_a_spec_and_a_reason`
  Why: [spec-checks](../decisions/spec-checks.md)
- **ANCHORED-7:** When `--base` is given, `tend` MUST print each trailer that passes ANCHORED-6 as a note naming the commit as `git rev-parse --short` does, after [TOUCH-6](touched-tests.md)'s notes and oldest commit first, without changing the exit status.
  Example: `abc1234: note: Spec-unchanged: slices, moves parsing into its own module`
  Test: `requirements::tests::accepted_spec_unchanged_trailers_are_printed_as_notes`
  Why: [spec-checks](../decisions/spec-checks.md)

## Non-goals

- Running the tests: the listing command and CI do that.
- Judging a trailer's reason: review reads the printed notes.

## Related decisions

- [Spec checks](../decisions/spec-checks.md)
- Muniment's [specs](https://github.com/vixygrey/muniment/blob/main/docs/decisions/specs.md)

## History

- 2026-12-25: first recorded, from [specs](specs.md), with the `Spec-unchanged:` trailer (#144).
