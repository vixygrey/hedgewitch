---
spec: specs
type: functional
sources: [Muniment]
paths: [src/requirements.rs]
anchored: false
---

# Specs

Requirements for how `tend` checks specs, in the format Muniment's [specs](https://github.com/vixygrey/muniment/blob/main/docs/decisions/specs.md) sets out.

## Purpose

`tend` checks each `docs/specs/<spec>.md` against Muniment's specs format; [anchored-specs](anchored-specs.md) checks an anchored spec against the repository's tests and a change.
Specs still in `docs/requirements/`, or with `area` for `spec`, warn until v0.7.0, then fail, as [TEND-15](tend.md) sets out.

## Requirements

- **AREAS-1:** `tend` MUST check every `docs/specs/*.md` but `README.md` and `_template.md` as a spec, and fail one not named in lowercase words joined by hyphens.
  Test: `requirements::tests::an_area_in_the_format_passes`
  Why: [spec-checks](../decisions/spec-checks.md)
- **AREAS-2:** The frontmatter of a spec MUST hold `spec` (the file's name), `paths` (a non-empty `[a, b]` list), and `anchored` (`true` or `false`), and MAY also hold any of `type` and `sources` ([META-1](requirement-metadata.md)) and `formats` ([VECTORS-16](vectors.md)), and nothing else but `area` as AREAS-19 reads it.
  Test: `requirements::tests::frontmatter_names_the_area_its_paths_and_whether_it_is_anchored`
  Why: [spec-checks](../decisions/spec-checks.md)
- **AREAS-3:** `tend` MUST require of each spec one `#` title and the sections `Purpose`, `Requirements`, `Non-goals`, and `Related decisions`, in order, with one list under `Requirements`; the History section after them, which [LINES-2](history-lines.md) asks for, follows [IDS-1](requirement-ids.md).
  Test: `requirements::tests::an_areas_sections_come_in_order`
  Why: [spec-checks](../decisions/spec-checks.md)
- **AREAS-4:** `tend` MUST require each requirement to open with `**PREFIX-N:**`, with one prefix per spec, no leading zero, and no ID used twice.
  Test: `requirements::tests::requirements_have_one_prefix_unique_ids_a_keyword_and_one_proof`
  Why: [spec-checks](../decisions/spec-checks.md)
- **AREAS-5:** `tend` MUST require each requirement to say MUST, SHOULD, or MAY, and have exactly one `Test:` line naming tests in backticks or one `Check:` line saying what shows it, and at most one `Example:` line.
  Test: `requirements::tests::requirements_have_one_prefix_unique_ids_a_keyword_and_one_proof`, `requirements::tests::a_requirement_may_give_one_example`
  Why: [spec-checks](../decisions/spec-checks.md)
- **AREAS-6:** `tend` MUST fail a requirement of more than 2 sentences, and a spec of more than 800 words without its frontmatter, its History section, or its `Type:`, `Source:`, `Why:`, and `Vector:` lines.
  Test: `requirements::tests::requirements_have_at_most_two_sentences_and_areas_800_words`
  Why: [spec-checks](../decisions/spec-checks.md)
- **AREAS-7:** If a spec has more than 15 requirements, or more than 700 words counted as for AREAS-6, `tend` MUST warn without changing the exit status, saying to split it by subject rather than trim it.
  Test: `requirements::tests::many_requirements_and_vague_words_warn_without_failing`, `requirements::tests::an_area_past_700_words_is_told_to_split_by_subject`, `tend_checks_anchored_areas_against_a_test_list_from_stdin_or_a_file`
  Why: [spec-checks](../decisions/spec-checks.md)
- **AREAS-12:** If a sentence of a requirement, not counting its `Test:`, `Check:`, `Example:`, `Type:`, `Source:`, `Why:`, or `Vector:` lines, holds a vague word and no run of digits outside the requirement's ID, `tend` MUST warn once for that sentence without changing the exit status.
  Test: `requirements::tests::a_number_counts_only_in_the_vague_words_sentence`
  Why: [spec-checks](../decisions/spec-checks.md)
- **AREAS-13:** The vague words MUST be `fast`, `slow`, `secure`, `robust`, `appropriate`, `efficient`, `reasonable`, `scalable`, `quickly`, `promptly`, `bounded`, `limited`, `minimal`, and `timely`, plus each trimmed non-blank line of the repository's `docs/specs/vague-words.txt`, if that file exists.
  Test: `requirements::tests::a_repository_adds_its_own_vague_words`
  Why: [spec-checks](../decisions/spec-checks.md)
- **AREAS-14:** `tend` MUST match a vague word as a whole word, ignoring case, with a hyphen between words, and never inside code.
  Test: `requirements::tests::vague_words_match_whole_words_outside_code`
  Why: [spec-checks](../decisions/spec-checks.md)
- **AREAS-15:** If a requirement's text before its first keyword, outside code, is in neither EARS form, `tend` MUST warn at its ID's line, naming both: a `When`, `While`, or `If` clause ending at the last comma before the keyword and then a subject, or a subject alone, the subject being one code span or words starting `The` in any case. The keywords are MUST, SHOULD, and MAY, in capitals and as whole words, so MUST NOT is MUST.
  Example: `With --base, tend MUST` and `Every spec MUST` warn, and `If no list is given, the check MUST` doesn't.
  Test: `requirements::tests::a_requirement_opens_in_an_ears_form`
  Why: [specs](https://github.com/vixygrey/muniment/blob/main/docs/decisions/specs.md)
- **AREAS-16:** If the vague-words file exists but can't be read, `tend` MUST stop with exit status 3.
  Test: `requirements::tests::an_unreadable_vague_words_file_stops_tend`
  Why: [spec-checks](../decisions/spec-checks.md)
- **AREAS-17:** If `docs/specs/` holds no file AREAS-1 checks as a spec and `docs/requirements/` holds one, `tend` MUST read `docs/requirements/` wherever a requirement in Hedgewitch's specs names `docs/specs/`, `vague-words.txt` included, and warn once that it moves to `docs/specs/`, failing instead from v0.7.0.
  Test: `requirements::tests::specs_in_docs_requirements_warn_until_v0_7_0`
  Why: [tend](../decisions/tend.md)
- **AREAS-18:** If both `docs/specs/` and `docs/requirements/` hold a file AREAS-1 checks as a spec, or a spec's frontmatter holds both `area` and `spec`, `tend` MUST fail, naming both directories or both keys.
  Test: `requirements::tests::specs_in_both_directories_fail`, `requirements::tests::an_area_and_a_spec_key_fail`
  Why: [specs](https://github.com/vixygrey/muniment/blob/main/docs/decisions/specs.md)
- **AREAS-19:** If a spec's frontmatter holds `area` and no `spec`, `tend` MUST read `area` as `spec`, and warn that it becomes `spec`, failing instead from v0.7.0.
  Test: `requirements::tests::an_area_key_warns_until_v0_7_0`
  Why: [tend](../decisions/tend.md)

## Non-goals

- Conditions after the response, and whether a requirement is one behaviour: cold reads and review find those.
- Judging whether a requirement is right: that is review's.

## Related decisions

- [tend](../decisions/tend.md)
- [Spec checks](../decisions/spec-checks.md)
- Muniment's [specs](https://github.com/vixygrey/muniment/blob/main/docs/decisions/specs.md), whose EARS form AREAS-15 checks

## History

- 2026-12-18: first recorded (#61).
- 2026-12-22: requirements open in an EARS form, link the record that explains them, and say exactly what the code does, because Muniment's requirement-areas and requirement-metadata ask for both and a cold read found them unclear (#129); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/requirement-areas.md).
- 2026-12-25: retired AREAS-8, now ANCHORED-1, because anchored specs gained the `Spec-unchanged:` trailer and a spec of their own (#144); [the old text](https://github.com/vixygrey/hedgewitch/blob/9c056c4bf60acb7928d8d8bc3f3b5911aebdeb9c/docs/requirements/requirement-areas.md).
- 2026-12-25: retired AREAS-9, now ANCHORED-2, for the same reason (#144); [the old text](https://github.com/vixygrey/hedgewitch/blob/9c056c4bf60acb7928d8d8bc3f3b5911aebdeb9c/docs/requirements/requirement-areas.md).
- 2026-12-25: retired AREAS-10, now ANCHORED-3, for the same reason (#144); [the old text](https://github.com/vixygrey/hedgewitch/blob/9c056c4bf60acb7928d8d8bc3f3b5911aebdeb9c/docs/requirements/requirement-areas.md).
- 2026-12-25: retired AREAS-11, now ANCHORED-4 and AREAS-16, for the same reason (#144); [the old text](https://github.com/vixygrey/hedgewitch/blob/9c056c4bf60acb7928d8d8bc3f3b5911aebdeb9c/docs/requirements/requirement-areas.md).
- 2026-12-25: requirement areas become specs, in `docs/specs/` with a `spec` key, and AREAS-17 to AREAS-19 let the old directory and key warn until v0.7.0, because Muniment's specs record renames them (#144); [the old text](https://github.com/vixygrey/hedgewitch/blob/9c056c4bf60acb7928d8d8bc3f3b5911aebdeb9c/docs/requirements/requirement-areas.md).
- 2027-01-01: AREAS-2 accepts `formats`, because Muniment's formats-and-vectors gives a format spec a `formats` key (vixygrey/muniment#85, #166); [the old text](https://github.com/vixygrey/hedgewitch/blob/23b2dc0792c9893d9704e2fd61336875f5d78023/docs/specs/specs.md).
