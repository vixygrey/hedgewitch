---
area: requirement-areas
paths: [src/requirements.rs]
anchored: false
---

# Requirement areas

Requirements for how `tend` checks requirement areas, in the format Muniment's [requirement-areas](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-areas.md) sets out.

## Purpose

`tend` checks each `docs/requirements/<area>.md` against Muniment's requirement-areas format, and an anchored area against the repository's test list and a change's diff.

## Requirements

- **AREAS-1:** Every `docs/requirements/*.md` but `README.md` and `_template.md` MUST be checked as an area, named in lowercase words joined by hyphens.
  Test: `requirements::tests::an_area_in_the_format_passes`
- **AREAS-2:** Frontmatter MUST hold exactly `area` (the file's name), `paths` (a non-empty `[a, b]` list), and `anchored` (`true` or `false`).
  Test: `requirements::tests::frontmatter_names_the_area_its_paths_and_whether_it_is_anchored`
- **AREAS-3:** An area MUST have one `#` title and the sections `Purpose`, `Requirements`, `Non-goals`, and `Related decisions`, in order, with one list under `Requirements`; a History section after them follows [IDS-1](requirement-ids.md).
  Test: `requirements::tests::an_areas_sections_come_in_order`
- **AREAS-4:** Each requirement MUST open with `**PREFIX-N:**`, with one prefix per area, no leading zero, and no ID used twice.
  Test: `requirements::tests::requirements_have_one_prefix_unique_ids_a_keyword_and_one_proof`
- **AREAS-5:** Each requirement MUST say MUST, SHOULD, or MAY, and have exactly one `Test:` line naming tests in backticks or one `Check:` line saying what shows it.
  Test: `requirements::tests::requirements_have_one_prefix_unique_ids_a_keyword_and_one_proof`
- **AREAS-6:** A requirement MUST have at most 2 sentences, and an area at most 800 words without frontmatter or its History section.
  Test: `requirements::tests::requirements_have_at_most_two_sentences_and_areas_800_words`
- **AREAS-7:** An area with more than 15 requirements, and a requirement with a vague word and no number in it, MUST draw a warning that doesn't change the exit status.
  Test: `requirements::tests::many_requirements_and_vague_words_warn_without_failing`, `tend_checks_anchored_areas_against_a_test_list_from_stdin_or_a_file`
- **AREAS-8:** A test list MUST be read a name per line, as printed, dropping a trailing `: test` or `: bench`.
  Test: `requirements::tests::test_lists_are_read_as_printed_without_rusts_suffixes`
- **AREAS-9:** Every `Test:` name in an anchored area MUST be in the test list `--tests` gives, from a file or `-` for stdin; without one, an anchored area that names tests fails.
  Test: `requirements::tests::an_anchored_areas_tests_must_be_in_the_test_list`, `tend_checks_anchored_areas_against_a_test_list_from_stdin_or_a_file`
- **AREAS-10:** With `--base`, an anchored area MUST fail when `git diff <base>...HEAD` changes a file its `paths` match, as glob pathspecs, but not the area.
  Test: `requirements::tests::a_change_to_an_anchored_areas_paths_must_touch_the_area`
- **AREAS-11:** A test list that can't be read, or a base git doesn't know, MUST stop `tend` with exit status 3.
  Test: `tend_checks_anchored_areas_against_a_test_list_from_stdin_or_a_file`, `requirements::tests::a_change_to_an_anchored_areas_paths_must_touch_the_area`

## Non-goals

- Running the tests: the listing command and CI do that.
- Judging whether a requirement is right: that is review's.

## Related decisions

- [tend](../decisions/tend.md)
- [Requirement area checks](../decisions/requirement-area-checks.md)
