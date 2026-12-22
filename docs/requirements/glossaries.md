---
area: glossaries
type: functional
sources: [Muniment]
paths: [src/glossary.rs]
anchored: false
---

# Glossaries

Requirements for how `tend` checks a glossary, as Muniment's [glossary](https://github.com/vixygrey/muniment/blob/main/docs/decisions/glossary.md) sets out.

## Purpose

`tend` fails a badly formed glossary, and warns where records and areas use a name the glossary says to avoid.
Each failure here warns until v0.5.0, then fails, as [TEND-15](tend.md) sets out; GLOSS-9 only ever warns.

## Requirements

- **GLOSS-1:** When `docs/glossary.md` exists, `tend` MUST check it as GLOSS-2 to GLOSS-10 set out.
  Test: `glossary::tests::a_glossary_in_the_format_passes`, `glossary::tests::a_repository_without_a_glossary_passes`
  Why: [glossary-checks](../decisions/glossary-checks.md)
- **GLOSS-2:** `tend` MUST read every top-level list item in the glossary, bulleted or numbered, under any heading, as an entry, and nothing else as one.
  Test: `glossary::tests::every_top_level_item_is_an_entry`
  Why: [glossary-checks](../decisions/glossary-checks.md)
- **GLOSS-3:** If an entry doesn't start with a non-empty term in `**` bold, then optionally a space and one balanced pair of parentheses, then a colon, a space, and meaning on the same line, `tend` MUST fail.
  Example: `**Store** (\`Store\`): the SQLite database.` passes, and `**Store:** the database.` fails.
  Test: `glossary::tests::an_entry_is_a_bold_term_and_its_meaning`
  Why: [glossary-checks](../decisions/glossary-checks.md)
- **GLOSS-4:** If an entry's term equals an earlier entry's, ignoring case, `tend` MUST fail on the later one, naming the earlier one's line.
  Test: `glossary::tests::a_term_is_defined_once`
  Why: [glossary-checks](../decisions/glossary-checks.md)
- **GLOSS-5:** `tend` MUST read a line of an entry that has no list marker and starts `Not:` after its indent as phrases to avoid: the text between commas, trimmed, with a final full stop dropped.
  Test: `glossary::tests::not_lines_list_phrases_to_avoid`
  Why: [glossary-checks](../decisions/glossary-checks.md)
- **GLOSS-6:** If an entry has two `Not:` lines, or one with an empty phrase, such as a bare `Not:` or a stray comma, `tend` MUST fail.
  Test: `glossary::tests::a_second_not_line_or_an_empty_phrase_fails`
  Why: [glossary-checks](../decisions/glossary-checks.md)
- **GLOSS-7:** If a relative link in the glossary, resolved as [TEND-8](tend.md) resolves links, leads to nothing on disk in the repository, `tend` MUST fail, unless TEND-8 already reports it.
  Test: `glossary::tests::links_in_the_glossary_must_resolve`
  Why: [glossary-checks](../decisions/glossary-checks.md)
- **GLOSS-8:** `tend` MUST look for `Not:` phrases in the files it checks as records ([TEND-1](tend.md)) and areas ([AREAS-1](requirement-areas.md)), outside frontmatter, History as [IDS-1](requirement-ids.md) places it, code, and link targets.
  Test: `glossary::tests::avoided_phrases_are_sought_in_records_and_areas`
  Why: [glossary-checks](../decisions/glossary-checks.md)
- **GLOSS-9:** When such a file uses a phrase from any entry's `Not:` line, `tend` MUST warn once for each phrase on each line, naming the term of the first entry that lists it.
  Test: `glossary::tests::avoided_phrases_warn_in_records_and_areas`
  Why: [glossary-checks](../decisions/glossary-checks.md)
- **GLOSS-10:** `tend` MUST match a phrase as whole words, ignoring case, with a hyphen read as a space, across line breaks in a paragraph, whether or not its sentence has a number.
  Example: with `Not: object store`, "an Object-store write" warns, and "the store" doesn't.
  Test: `glossary::tests::avoided_phrases_match_whole_words_outside_code`
  Why: [glossary-checks](../decisions/glossary-checks.md)

## Non-goals

- Requiring a glossary.
- Whether an entry's meaning is right, or a term is used in its glossary sense: that is review's.
- Avoided phrases in the README, design, or code.

## Related decisions

- [Glossary checks](../decisions/glossary-checks.md)
- Muniment's [glossary](https://github.com/vixygrey/muniment/blob/main/docs/decisions/glossary.md)

## History

- 2026-12-21: first recorded (#89).
- 2026-12-22: requirements link the record that explains them, because Muniment's requirement-metadata asks for it (#131); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/glossaries.md).
