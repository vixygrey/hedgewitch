---
area: tend
type: functional
sources: [Muniment]
paths: [src/tend.rs, src/migrate.rs]
anchored: false
---

# tend

Requirements for `hedgewitch tend` and `tend --migrate`, in the format Muniment's [requirement-areas](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-areas.md) sets out.

## Purpose

`tend` checks a repository's decision records against Muniment's decision-records format, from inside its checkout, and `--migrate` drafts the move from numbered records.

## Requirements

- **TEND-1:** Every `docs/decisions/*.md` but `README.md` and `_template.md` MUST be checked as a record, named in lowercase words joined by hyphens.
  Test: `tend::tests::topic_names_are_lowercase_words`, `tend::tests::a_repository_without_records_passes`
- **TEND-2:** `tend` MUST require frontmatter holding `status` (`proposed` or `accepted`), `area`, and `scope` (`repo` or `estate`), as `key: value` lines, and no other key but `date`, and in `docs/decisions/audited.md` `sources` ([AUDITED-2](audited.md)) and `adopted` ([AUDITED-10](audited.md)).
  Test: `tend::tests::frontmatter_is_checked_key_by_key`, `tend::tests::a_record_without_frontmatter_or_a_key_fails`, `tend::tests::a_record_needs_no_date`
- **TEND-3:** `scope: estate` MUST fail outside Muniment, known by an `origin` of `vixygrey/muniment` on GitHub.
  Test: `tend::tests::estate_records_belong_in_muniment_alone`, `tend::tests::muniment_is_known_by_its_remote`
- **TEND-4:** A record MUST have one `#` title, then a decision paragraph of at most 3 sentences and 60 words, ending with `.`, `!`, or `?`.
  Test: `tend::tests::the_decision_paragraph_is_short`, `tend::tests::sentences_are_counted_at_their_ends`
- **TEND-5:** The sections MUST be `Decision`, `Options considered`, `Consequences`, and `History`, in order, with only the paragraph before them.
  Test: `tend::tests::the_sections_come_in_order`
- **TEND-6:** Options considered MUST be one list of 1 to 3 items, exactly one marked `(chosen)`; History one list whose items start `YYYY-MM-DD: `.
  Test: `tend::tests::options_are_one_to_three_with_one_chosen`, `tend::tests::history_lines_start_with_a_date`
- **TEND-7:** A record MUST have at most 250 words: whitespace-separated tokens with a letter or digit, frontmatter and History aside, headings included.
  Test: `tend::tests::words_are_counted_without_frontmatter_and_history`
- **TEND-8:** Every relative link into `docs/decisions/` or `docs/requirements/` from the Markdown git lists MUST resolve.
  Test: `tend::tests::links_into_the_decisions_must_resolve`, `requirements::tests::links_into_the_requirements_must_resolve`
- **TEND-9:** The index MUST hold, between `<!-- tend:topics -->` and `<!-- /tend:topics -->`, the table `--index` writes: each title linked, with area, scope, and status, or "No decision records yet."; outside Muniment it MUST link Muniment's records.
  Test: `tend::tests::the_index_is_checked`, `tend::tests::an_index_with_no_records_says_so`, `tend::tests::a_record_in_the_format_passes`
- **TEND-10:** Each problem MUST print as `path:line: what is wrong`; `tend` exits 0 clean, 1 when a rule fails, 2 for wrong usage, and 3 when it fails itself.
  Test: `tend_exits_0_for_records_in_order_and_1_for_a_broken_rule`, `tend_exits_3_when_it_fails_itself_and_2_for_wrong_usage`, `tend::tests::outside_a_repository_tend_fails_itself`
- **TEND-11:** A record holding `(to be written` MUST fail.
  Test: `migrate::tests::drafts_fail_tend_until_a_person_finishes_them`
- **TEND-12:** `--migrate` MUST change nothing when the numbered records are uncommitted, `origin` isn't on GitHub, a record's status can't be read, a draft would overwrite a file, a successor is missing, or nothing is left to migrate.
  Test: `migrate::tests::migration_refuses_what_it_cannot_link_or_would_overwrite`, `migrate::tests::a_missing_successor_is_named`, `migrate::tests::a_record_with_no_status_it_can_read_stops_the_migration_before_any_change`, `tend_migrates_only_on_its_own_and_fails_itself_with_nothing_to_migrate`
- **TEND-13:** `--migrate` MUST turn each accepted or proposed record, its header fields one to a line or several to a line, into a draft with no `date`, with its title, status, Decision, Consequences, and options with one chosen, and a History opening `<date>: first recorded, from ADR-<N> ((to be written: the issue, as #N)).`, `<date>` being the numbered record's, then linking at the last commit, oldest first, its own text, those it superseded, and those that amended it.
  Test: `migrate::tests::records_in_force_become_drafts_and_the_rest_are_linked`, `migrate::tests::a_superseded_record_with_its_successors_name_is_drafted_once`, `migrate::tests::headers_with_several_fields_to_a_line_are_read`, `migrate::tests::header_fields_are_split_at_their_labels`
- **TEND-14:** `--migrate` MUST write the index with its markers and a Former numbers table, write a missing `_template.md`, and point relative links to numbered records at their topics, or their last text when they have none.
  Test: `migrate::tests::records_in_force_become_drafts_and_the_rest_are_linked`
- **TEND-15:** A new or stricter rule SHOULD warn for one release before it fails, from the second release on.
  Check: inspection of each release's changes.

## Non-goals

- Judging a paragraph's wording, tense, or subject: that is review's.
- Committing a migration.

## Related decisions

- [tend](../decisions/tend.md)
- [tend --migrate](../decisions/tend-migrate.md)

## History

- 2026-12-18: first recorded, from ADR-0018 and ADR-0020 (#65).
- 2026-12-22: `date` leaves TEND-2 and TEND-13 and is staged to fail ([LINES-9](history-lines.md)), because Muniment's record-format dates a record by its first History line (#121); [the old text](https://github.com/vixygrey/hedgewitch/blob/fa718ec9d7c0e9e137de595510e9f1e2dc5f02a3/docs/requirements/tend.md).
