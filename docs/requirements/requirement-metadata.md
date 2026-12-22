---
area: requirement-metadata
type: functional
sources: [Muniment]
paths: [src/requirements.rs, src/matrix.rs]
anchored: false
---

# Requirement metadata

Requirements for how `tend` reads each requirement's type, source, rationale, and verification method, as Muniment's [requirement-metadata](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-metadata.md) sets out, and prints them as a traceability matrix.

## Purpose

`tend` warns where metadata is missing, and `--matrix` prints one row per requirement for auditors.

## Requirements

- **META-1:** `tend` MUST accept an area's frontmatter `type`, exactly one of `functional`, `security`, `privacy`, `safety`, `regulatory`, or `performance`, and `sources`, a `[a, b]` list, each optional.
  Test: `requirements::tests::an_area_names_its_type_and_sources`
  Why: [requirement-metadata](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-metadata.md)
- **META-2:** `tend` MUST accept, among a requirement's indented lines and in any order, one `Type:` line from the same list and one `Source:` line, a comma-separated list replacing its area's `sources` for that requirement.
  Test: `requirements::tests::a_requirement_overrides_its_areas_type_and_source`
  Why: [requirement-metadata](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-metadata.md)
- **META-3:** If an area's `type` or a `Type:` line is not on the list, or a requirement has two `Type:` or two `Source:` lines, `tend` MUST fail.
  Test: `requirements::tests::a_type_off_the_list_or_a_second_override_fails`
  Why: [requirement-metadata](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-metadata.md)
- **META-4:** If an area has no `type`, or no or an empty `sources`, `tend` MUST warn, even where every requirement overrides it.
  Test: `requirements::tests::an_area_without_type_or_sources_warns`
  Why: [requirement-metadata](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-metadata.md)
- **META-5:** If a requirement has no Markdown link to a `docs/decisions/*.md` file, in this repository or another, in its sentences or on a `Why:` line, `tend` MUST warn.
  Test: `requirements::tests::a_requirement_without_a_decision_link_warns`
  Why: [requirement-metadata](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-metadata.md)
- **META-6:** If a `Check:` line's first run of letters is not inspection, analysis, or demonstration, compared without regard to case, `tend` MUST warn.
  Test: `requirements::tests::a_check_starts_with_its_method`
  Why: [requirement-metadata](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-metadata.md)
- **META-7:** `tend` MUST NOT count `Type:`, `Source:`, or `Why:` lines toward an area's words, for the 700-word warning or the 800-word limit.
  Test: `requirements::tests::metadata_lines_are_outside_the_word_count`
  Why: [requirement-metadata](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-metadata.md)
- **META-8:** When `--matrix` is given, `tend` MUST print the matrix [traceability-matrix](../decisions/traceability-matrix.md) sets out on standard output, whatever its checks find.
  Test: `matrix::tests::the_matrix_has_a_row_per_requirement`, `tend_prints_a_matrix_in_markdown_or_csv`
- **META-9:** When `--matrix` is given, `tend` MUST run every check it runs without it, print problems on standard error, and exit as it would without it.
  Test: `tend_prints_a_matrix_in_markdown_or_csv`
  Why: [traceability-matrix](../decisions/traceability-matrix.md)
- **META-10:** If `--format` is given without `--matrix`, without a value, twice, or with a value other than exactly `md` or `csv`, `tend` MUST exit with status 2.
  Test: `tend_refuses_a_format_without_a_matrix_or_off_the_list`
  Why: [traceability-matrix](../decisions/traceability-matrix.md)

## Non-goals

- Failing on missing metadata in audited repositories: the audited profile (#99) does that.
- Judging whether a source or rationale is right: that is review's.

## Related decisions

- [Requirement area checks](../decisions/requirement-area-checks.md)
- [Traceability matrix](../decisions/traceability-matrix.md)
- Muniment's [requirement-metadata](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-metadata.md), which META-1 to META-7 check

## History

- 2026-12-21: first recorded (#98).
- 2026-12-22: requirements link the record that explains them, because Muniment's requirement-metadata asks for it (#130); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/requirement-metadata.md).
