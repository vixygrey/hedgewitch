---
spec: drafts
type: functional
sources: [Muniment]
paths: [src/draft.rs]
anchored: false
---

# Drafts

Requirements for `hedgewitch tend --draft`, in the format Muniment's [specs](https://github.com/vixygrey/muniment/blob/main/docs/decisions/specs.md) sets out.

## Purpose

A record or spec is drafted in an issue and approved there before a pull request adds it.
`tend --draft <FILE> --as <PATH>` checks the draft as the pull request would, so the approved text passes `tend` as written.
In these requirements, the draft is `FILE`'s text, and `PATH` is relative to the repository's root.

## Requirements

- **DRAFT-1:** When given `--draft <FILE> --as <PATH>`, `tend` MUST run its checks on the repository as if `PATH` held the draft, whether or not `PATH` exists.
  Test: `draft::tests::a_draft_is_checked_as_if_it_were_at_its_path`, `draft::tests::a_draft_replaces_the_file_at_its_path`
  Why: [draft-checks](../decisions/draft-checks.md)
- **DRAFT-2:** When checking a draft, `tend` MUST print only the problems, warnings, and notes at `PATH`, and exit 0 when none of them fails and 1 when one does.
  Test: `draft::tests::only_the_drafts_own_problems_are_printed`
  Why: [draft-checks](../decisions/draft-checks.md)
- **DRAFT-3:** When checking a draft, `tend` MUST print first `<PATH>:0: note: checked as a draft; problems in other files are not shown`.
  Test: `draft::tests::a_draft_check_says_what_it_leaves_out`
  Why: [draft-checks](../decisions/draft-checks.md)
- **DRAFT-4:** When `FILE` is `-`, `tend` MUST read the draft from standard input.
  Test: `tend_reads_a_draft_from_standard_input`
  Why: [draft-checks](../decisions/draft-checks.md)
- **DRAFT-5:** If `PATH` is not a `.md` file directly in `docs/decisions/` or `docs/specs/`, or is `README.md` or `_template.md`, `tend` MUST exit 2.
  Test: `draft::tests::a_path_outside_the_records_and_specs_is_wrong_usage`
  Why: [draft-checks](../decisions/draft-checks.md)
- **DRAFT-6:** If `--draft` comes without `--as`, `--as` without `--draft`, or either with `--index`, `--migrate`, `--adopt`, `--base`, `--matrix`, or `--history`, `tend` MUST exit 2.
  Test: `tend_refuses_a_draft_with_options_that_need_the_repository`
  Why: [draft-checks](../decisions/draft-checks.md)
- **DRAFT-7:** When checking a draft, `tend` MUST NOT create, change, or remove any file.
  Test: `draft::tests::a_draft_check_writes_nothing`
  Why: [draft-checks](../decisions/draft-checks.md)

## Non-goals

- Linting the draft's Markdown: the repository's own linter does that, such as `rumdl check <FILE>`.
- Checking several drafts at once, or a draft design document or threat model.

## Related decisions

- [draft-checks](../decisions/draft-checks.md)
- [tend](../decisions/tend.md)

## History

- 2026-12-26: first recorded (#150).
