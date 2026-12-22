---
area: requirement-areas
type: functional
sources: [Muniment]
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
- **AREAS-2:** Frontmatter MUST hold `area` (the file's name), `paths` (a non-empty `[a, b]` list), and `anchored` (`true` or `false`), and MAY also hold either or both of `type` and `sources` ([META-1](requirement-metadata.md)), and nothing else.
  Test: `requirements::tests::frontmatter_names_the_area_its_paths_and_whether_it_is_anchored`
- **AREAS-3:** An area MUST have one `#` title and the sections `Purpose`, `Requirements`, `Non-goals`, and `Related decisions`, in order, with one list under `Requirements`; a History section after them follows [IDS-1](requirement-ids.md).
  Test: `requirements::tests::an_areas_sections_come_in_order`
- **AREAS-4:** Each requirement MUST open with `**PREFIX-N:**`, with one prefix per area, no leading zero, and no ID used twice.
  Test: `requirements::tests::requirements_have_one_prefix_unique_ids_a_keyword_and_one_proof`
- **AREAS-5:** Each requirement MUST say MUST, SHOULD, or MAY, and have exactly one `Test:` line naming tests in backticks or one `Check:` line saying what shows it, and at most one `Example:` line.
  Test: `requirements::tests::requirements_have_one_prefix_unique_ids_a_keyword_and_one_proof`, `requirements::tests::a_requirement_may_give_one_example`
- **AREAS-6:** A requirement MUST have at most 2 sentences, and an area at most 800 words without frontmatter or its History section.
  Test: `requirements::tests::requirements_have_at_most_two_sentences_and_areas_800_words`
- **AREAS-7:** If an area has more than 15 requirements, or more than 700 words counted as for AREAS-6, `tend` MUST warn without changing the exit status, saying to split it by subject rather than trim it.
  Test: `requirements::tests::many_requirements_and_vague_words_warn_without_failing`, `requirements::tests::an_area_past_700_words_is_told_to_split_by_subject`, `tend_checks_anchored_areas_against_a_test_list_from_stdin_or_a_file`
- **AREAS-8:** A test list MUST be read a name per line, as printed, dropping a trailing `: test` or `: bench`.
  Test: `requirements::tests::test_lists_are_read_as_printed_without_rusts_suffixes`
- **AREAS-9:** Every `Test:` name in an anchored area MUST be in the test list `--tests` gives, from a file or `-` for stdin; without one, an anchored area that names tests fails.
  Test: `requirements::tests::an_anchored_areas_tests_must_be_in_the_test_list`, `tend_checks_anchored_areas_against_a_test_list_from_stdin_or_a_file`
- **AREAS-10:** With `--base`, an anchored area MUST fail when `git diff <base>...HEAD` changes a file its `paths` match, as glob pathspecs, but not the area.
  Test: `requirements::tests::a_change_to_an_anchored_areas_paths_must_touch_the_area`
- **AREAS-11:** A test list or vague-words file that can't be read, or a base git doesn't know, MUST stop `tend` with exit status 3.
  Test: `tend_checks_anchored_areas_against_a_test_list_from_stdin_or_a_file`, `requirements::tests::a_change_to_an_anchored_areas_paths_must_touch_the_area`
- **AREAS-12:** If a sentence of a requirement, not counting its `Test:`, `Check:`, `Example:`, or metadata lines, holds a vague word and no run of digits outside the requirement's ID, `tend` MUST warn once for that sentence without changing the exit status.
  Test: `requirements::tests::a_number_counts_only_in_the_vague_words_sentence`
- **AREAS-13:** The vague words MUST be `fast`, `slow`, `secure`, `robust`, `appropriate`, `efficient`, `reasonable`, `scalable`, `quickly`, `promptly`, `bounded`, `limited`, `minimal`, and `timely`, plus each trimmed non-blank line of the repository's `docs/requirements/vague-words.txt`, if that file exists.
  Test: `requirements::tests::a_repository_adds_its_own_vague_words`
- **AREAS-14:** `tend` MUST match a vague word as a whole word, ignoring case, with a hyphen between words, and never inside code.
  Test: `requirements::tests::vague_words_match_whole_words_outside_code`
- **AREAS-15:** If a requirement's text before its first MUST, SHOULD, or MAY, outside code, is in neither EARS form, `tend` MUST warn, naming both: a `When`, `While`, or `If` clause ending in a comma and then a subject, or a subject alone, the subject being one code span or words starting `The`.
  Example: `With --base, tend MUST` and `Every area MUST` warn, and `If no list is given, the check MUST` doesn't.
  Test: `requirements::tests::a_requirement_opens_in_an_ears_form`

## Non-goals

- Conditions after the response, and whether a requirement is one behaviour: cold reads and review find those.
- Running the tests: the listing command and CI do that.
- Judging whether a requirement is right: that is review's.

## Related decisions

- [tend](../decisions/tend.md)
- [Requirement area checks](../decisions/requirement-area-checks.md)

## History

- 2026-12-18: first recorded (#61).
