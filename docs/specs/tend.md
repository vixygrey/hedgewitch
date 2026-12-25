---
spec: tend
type: functional
sources: [Muniment]
paths: [src/tend.rs]
anchored: false
---

# tend

Requirements for `hedgewitch tend`, in the format Muniment's [specs](https://github.com/vixygrey/muniment/blob/main/docs/decisions/specs.md) sets out.

## Purpose

`tend` checks a repository's decision records against Muniment's decision-records format, from inside its checkout; [migrate](migrate.md) covers `--migrate`.

## Requirements

- **TEND-1:** `tend` MUST check every `docs/decisions/*.md` but `README.md` and `_template.md` as a record, and fail one not named in lowercase words joined by hyphens.
  Test: `tend::tests::topic_names_are_lowercase_words`, `tend::tests::a_repository_without_records_passes`
  Why: [tend](../decisions/tend.md)
- **TEND-2:** `tend` MUST require frontmatter holding `status` (`proposed` or `accepted`), `area`, and `scope` (`repo` or `estate`), as `key: value` lines, and no other key but `date` and `long` (TEND-16), and in `docs/decisions/audited.md` `sources` ([AUDITED-2](audited.md)) and `adopted` ([AUDITED-10](audited.md)).
  Test: `tend::tests::frontmatter_is_checked_key_by_key`, `tend::tests::a_record_without_frontmatter_or_a_key_fails`, `tend::tests::a_record_needs_no_date`
  Why: [tend](../decisions/tend.md)
- **TEND-3:** `tend` MUST fail a record with `scope: estate` outside Muniment, known by an `origin` of `vixygrey/muniment` on GitHub.
  Test: `tend::tests::estate_records_belong_in_muniment_alone`, `tend::tests::muniment_is_known_by_its_remote`
  Why: [tend](../decisions/tend.md)
- **TEND-4:** `tend` MUST require of each record one `#` title, then a decision paragraph of at most 3 sentences and 60 words, ending with `.`, `!`, or `?`.
  Test: `tend::tests::the_decision_paragraph_is_short`, `tend::tests::sentences_are_counted_at_their_ends`
  Why: [tend](../decisions/tend.md)
- **TEND-5:** The sections MUST be `Decision`, `Options considered`, `Consequences`, and `History`, in order, with only the paragraph before them.
  Test: `tend::tests::the_sections_come_in_order`
  Why: [tend](../decisions/tend.md)
- **TEND-6:** `tend` MUST require Options considered to be one list of 1 to 3 items, exactly one marked `(chosen)`, and History one list whose items start `YYYY-MM-DD: `.
  Test: `tend::tests::options_are_one_to_three_with_one_chosen`, `tend::tests::history_lines_start_with_a_date`
  Why: [tend](../decisions/tend.md)
- **TEND-7:** `tend` MUST fail a record of more than 250 words, or of more than 400 when its frontmatter holds a non-empty `long`: whitespace-separated tokens with a letter or digit, frontmatter and History aside, headings included.
  Test: `tend::tests::words_are_counted_without_frontmatter_and_history`
  Why: [tend](../decisions/tend.md)
- **TEND-8:** `tend` MUST fail each relative link into `docs/decisions/` or `docs/specs/`, from the Markdown files git tracks or would track, that doesn't resolve.
  Test: `tend::tests::links_into_the_decisions_must_resolve`, `requirements::tests::links_into_the_requirements_must_resolve`
  Why: [tend](../decisions/tend.md)
- **TEND-9:** The index MUST hold, between `<!-- tend:topics -->` and `<!-- /tend:topics -->`, the table `--index` writes: each title linked, with area, scope, and status, or "No decision records yet."; outside Muniment it MUST link Muniment's records.
  Test: `tend::tests::the_index_is_checked`, `tend::tests::an_index_with_no_records_says_so`, `tend::tests::a_record_in_the_format_passes`
  Why: [tend](../decisions/tend.md)
- **TEND-10:** `tend` MUST print each problem as `path:line: what is wrong`, and exit 0 clean, 1 when a rule fails, 2 for wrong usage, and 3 when it fails itself.
  Test: `tend_exits_0_for_records_in_order_and_1_for_a_broken_rule`, `tend_exits_3_when_it_fails_itself_and_2_for_wrong_usage`, `tend::tests::outside_a_repository_tend_fails_itself`
  Why: [tend](../decisions/tend.md)
- **TEND-11:** `tend` MUST fail a record holding `(to be written` anywhere, code included.
  Test: `migrate::tests::drafts_fail_tend_until_a_person_finishes_them`
  Why: [tend-migrate](../decisions/tend-migrate.md)
- **TEND-15:** The rules each release after the first adds or makes stricter SHOULD warn in that release and fail from the next.
  Check: inspection of each release's changes.
  Why: [tend](../decisions/tend.md)
- **TEND-16:** If a record's `long` is empty once trimmed, `tend` MUST fail; otherwise it MUST print a note at the `long` line giving the reason, whatever the record's length, before [TOUCH-6](touched-tests.md)'s notes and sorted by path, without changing the exit status.
  Example: `docs/decisions/sync.md:4: note: long: compares five formats`
  Test: `tend::tests::a_long_record_names_its_reason`
  Why: [tend](../decisions/tend.md)

## Non-goals

- Judging a paragraph's wording, tense, or subject: that is review's.

## Related decisions

- [tend](../decisions/tend.md)

## History

- 2026-12-18: first recorded, from ADR-0018 and ADR-0020 (#65).
- 2026-12-22: `date` leaves TEND-2 and TEND-13 and is staged to fail ([LINES-9](history-lines.md)), because Muniment's record-format dates a record by its first History line (#121); [the old text](https://github.com/vixygrey/hedgewitch/blob/fa718ec9d7c0e9e137de595510e9f1e2dc5f02a3/docs/requirements/tend.md).
- 2026-12-22: requirements open in an EARS form, link the record that explains them, and say exactly what the code does, because Muniment's requirement-areas and requirement-metadata ask for both and a cold read found them unclear (#129); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/tend.md).
- 2026-12-22: a migrated topic's History opens with the earliest date among its record and those it superseded, because opening with the record's own date put an older item after a newer one, which [LINES-3](history-lines.md) fails from v0.5.0 (#138); [the old text](https://github.com/vixygrey/hedgewitch/blob/9f1b7cb3489b45705b219815e855633a6c9e0465/docs/requirements/tend.md).
- 2026-12-25: retired TEND-12, now MIGRATE-1, because the long-record allowance needed room and `--migrate` is a subject of its own (#144); [the old text](https://github.com/vixygrey/hedgewitch/blob/9c056c4bf60acb7928d8d8bc3f3b5911aebdeb9c/docs/requirements/tend.md).
- 2026-12-25: retired TEND-13, now MIGRATE-2, for the same reason (#144); [the old text](https://github.com/vixygrey/hedgewitch/blob/9c056c4bf60acb7928d8d8bc3f3b5911aebdeb9c/docs/requirements/tend.md).
- 2026-12-25: retired TEND-14, now MIGRATE-3, for the same reason (#144); [the old text](https://github.com/vixygrey/hedgewitch/blob/9c056c4bf60acb7928d8d8bc3f3b5911aebdeb9c/docs/requirements/tend.md).
- 2026-12-25: a record with `long: <reason>` may run to 400 words, and `tend` prints it (TEND-16), because Muniment's record-format allows it (#144); [the old text](https://github.com/vixygrey/hedgewitch/blob/9c056c4bf60acb7928d8d8bc3f3b5911aebdeb9c/docs/requirements/tend.md).
