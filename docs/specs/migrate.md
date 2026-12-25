---
spec: migrate
type: functional
sources: [Muniment]
paths: [src/migrate.rs]
anchored: false
---

# tend --migrate

Requirements for `tend --migrate`, which drafts the move from numbered decision records to topic files, as Muniment's [decision-records](https://github.com/vixygrey/muniment/blob/main/docs/decisions/decision-records.md) sets out.

## Purpose

`--migrate` drafts each topic file from the numbered records in force, and links the rest at their last text.

## Requirements

- **MIGRATE-1:** `--migrate` MUST change nothing when the numbered records are uncommitted, `origin` isn't on GitHub, a record's status can't be read, a draft would overwrite a file, a successor is missing, or nothing is left to migrate.
  Test: `migrate::tests::migration_refuses_what_it_cannot_link_or_would_overwrite`, `migrate::tests::a_missing_successor_is_named`, `migrate::tests::a_record_with_no_status_it_can_read_stops_the_migration_before_any_change`, `tend_migrates_only_on_its_own_and_fails_itself_with_nothing_to_migrate`
  Why: [tend-migrate](../decisions/tend-migrate.md)
- **MIGRATE-2:** `--migrate` MUST turn each accepted or proposed record, its header fields one to a line or several to a line, into a draft with no `date`, with its title, status, Decision, Consequences, and options with one chosen, and a History opening `<date>: first recorded, from ADR-<N> ((to be written: the issue, as #N)).`, `<date>` being the earliest of the numbered record's date and the dates of those it superseded, then linking at the last commit, oldest first, its own text, those it superseded, and those that amended it.
  Test: `migrate::tests::records_in_force_become_drafts_and_the_rest_are_linked`, `migrate::tests::a_superseded_record_with_its_successors_name_is_drafted_once`, `migrate::tests::headers_with_several_fields_to_a_line_are_read`, `migrate::tests::header_fields_are_split_at_their_labels`
  Why: [tend-migrate](../decisions/tend-migrate.md)
- **MIGRATE-3:** `--migrate` MUST write the index with its markers and a Former numbers table, write a missing `_template.md`, and point relative links to numbered records at their topics, or their last text when they have none.
  Test: `migrate::tests::records_in_force_become_drafts_and_the_rest_are_linked`
  Why: [tend-migrate](../decisions/tend-migrate.md)

## Non-goals

- Committing a migration.

## Related decisions

- [tend --migrate](../decisions/tend-migrate.md)

## History

- 2026-12-25: first recorded, from [tend](tend.md) (#144).
