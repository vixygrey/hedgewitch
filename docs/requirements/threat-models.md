---
area: threat-models
type: functional
sources: [Muniment]
paths: [src/threats.rs]
anchored: false
---

# Threat models

Requirements for how `tend` checks a threat model, as Muniment's [threat-model](https://github.com/vixygrey/muniment/blob/main/docs/decisions/threat-model.md) sets out.

## Purpose

`tend` fails a threat model whose threats can't be read, or cite requirements that don't exist.
Each failure here fails in every repository.

## Requirements

- **THREATS-1:** When `docs/threat-model.md` exists, `tend` MUST check it as THREATS-2 to THREATS-14 set out, and fail on each finding, audited or not.
  Test: `threats::tests::a_threat_model_in_the_format_passes`, `threats::tests::a_repository_without_a_threat_model_passes`, `audited::tests::threat_model_findings_fail_whether_audited_or_not`
  Why: [threat-model-checks](../decisions/threat-model-checks.md)
- **THREATS-2:** If the file has no frontmatter, holds a key other than `reviewed`, lacks `reviewed`, or `reviewed` isn't a calendar date written `YYYY-MM-DD`, `tend` MUST fail.
  Test: `threats::tests::the_frontmatter_holds_a_review_date`
  Why: [threat-model-checks](../decisions/threat-model-checks.md)
- **THREATS-3:** If the file has not exactly one `#` heading, or its first four `##` headings are not `Assets`, `Adversaries and trust boundaries`, `Threats`, and `Out of scope`, in order, `tend` MUST fail.
  Test: `threats::tests::the_sections_come_in_order`
  Why: [threat-model-checks](../decisions/threat-model-checks.md)
- **THREATS-4:** `tend` MUST NOT fail on `##` sections after `Out of scope`, whatever their titles.
  Test: `threats::tests::other_sections_may_follow`
  Why: [threat-model-checks](../decisions/threat-model-checks.md)
- **THREATS-5:** If a `## History` section is not the last `##` section, or is not one list of dated items as [IDS-2](requirement-ids.md) sets out, `tend` MUST fail.
  Example: `- 2026-12-21: retired THREAT-4, merged into THREAT-2 (#12).` retires THREAT-4, as IDS-3 reads it.
  Test: `threats::tests::a_history_retires_threat_ids`
  Why: [threat-model-checks](../decisions/threat-model-checks.md)
- **THREATS-6:** If `Threats` holds no table or more than one, or the header's trimmed cells don't hold each of `ID`, `Threat`, `Type`, `Countered by`, and `Strength` once, `tend` MUST fail.
  Example: a `Name` column for themed names is allowed beside them.
  Test: `threats::tests::the_threats_are_one_table_with_its_columns`
  Why: [threat-model-checks](../decisions/threat-model-checks.md)
- **THREATS-7:** `tend` MUST read each cell trimmed, with a code span around the cell or around each comma-separated item unwrapped, and compare values case-sensitively.
  Test: `threats::tests::cells_are_trimmed_and_unwrapped`
  Why: [threat-model-checks](../decisions/threat-model-checks.md)
- **THREATS-8:** If an ID is not `THREAT-N`, with N a whole number from 1 without a leading zero, `tend` MUST fail.
  Test: `threats::tests::threat_ids_are_numbered_from_1`
  Why: [threat-model-checks](../decisions/threat-model-checks.md)
- **THREATS-9:** If an ID is in two rows, or is retired, `tend` MUST fail.
  Test: `threats::tests::a_threat_id_is_used_once`
  Why: [threat-model-checks](../decisions/threat-model-checks.md)
- **THREATS-10:** If a number from 1 to the highest live or retired one is neither a threat nor retired, `tend` MUST fail, naming the missing `THREAT-N`.
  Test: `threats::tests::a_gap_in_the_threat_ids_needs_a_retirement_line`
  Why: [threat-model-checks](../decisions/threat-model-checks.md)
- **THREATS-11:** If a row's `Type` is not `security`, `privacy`, or `safety`, or its `Strength` is empty, `tend` MUST fail.
  Test: `threats::tests::each_threat_has_a_type_and_a_strength`
  Why: [threat-model-checks](../decisions/threat-model-checks.md)
- **THREATS-12:** If `Countered by` is neither requirement IDs `PREFIX-N` separated by commas nor `Accepted: <reason>; by <who>; review by YYYY-MM-DD`, the reason running to the first `; by`, `tend` MUST fail.
  Example: `UNLOCK-1 to UNLOCK-12` fails; write each ID.
  Test: `threats::tests::a_threat_is_countered_or_accepted`
  Why: [threat-model-checks](../decisions/threat-model-checks.md)
- **THREATS-13:** If an Accepted threat's reason or `<who>` is empty, or its review-by isn't a calendar date written `YYYY-MM-DD`, `tend` MUST fail.
  Test: `threats::tests::an_accepted_threat_names_its_reason_who_and_date`
  Why: [threat-model-checks](../decisions/threat-model-checks.md)
- **THREATS-14:** If a cited ID is a requirement in no `docs/requirements/*.md` area of this repository, `tend` MUST fail, naming the area whose History retired it, if any.
  Test: `threats::tests::a_citation_of_a_missing_or_retired_requirement_fails`
  Why: [threat-model-checks](../decisions/threat-model-checks.md)

## Non-goals

- Requiring a threat model: the audited profile (#99) does that.
- Whether a review date has passed: `walk` reports it (#100).
- Judging a threat, its strength, or a reason: that is review's.

## Related decisions

- [Threat model checks](../decisions/threat-model-checks.md)
- Muniment's [threat-model](https://github.com/vixygrey/muniment/blob/main/docs/decisions/threat-model.md)

## History

- 2026-12-21: first recorded (#90).
- 2026-12-22: requirements link the record that explains them, and THREATS-2 names a missing `reviewed`, because Muniment's requirement-metadata asks for it and a cold read found it unclear (#131); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/threat-models.md).
- 2026-12-25: the Purpose says each failure fails while audited, and elsewhere warns until v0.6.0, because v0.5.0 followed AUDITED-8 and only warned, and Muniment's audited-profile now has threat-model checks fail with or without the profile (#142); [the old text](https://github.com/vixygrey/hedgewitch/blob/5705966be19afe39f4d010b7019aa8952e240ace/docs/requirements/threat-models.md).
- 2026-12-25: each failure fails in every repository, as THREATS-1 now says, because v0.5.x's warning outside an audited one was for one release, as TEND-15 sets out (#144); [the old text](https://github.com/vixygrey/hedgewitch/blob/9c056c4bf60acb7928d8d8bc3f3b5911aebdeb9c/docs/requirements/threat-models.md).
