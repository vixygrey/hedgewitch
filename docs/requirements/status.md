---
area: status
type: functional
sources: [Muniment]
paths: [src/status.rs]
anchored: false
---

# Status

Requirements for how `tend` checks a repository's status, as Muniment's [status](https://github.com/vixygrey/muniment/blob/main/docs/decisions/status.md) record sets out.

## Purpose

`tend` fails when the README and AGENTS.md don't state the same level from Muniment's list.
Each failure here warns until v0.5.0, then fails, as [TEND-15](tend.md) sets out.

## Requirements

- **STATUS-1:** `tend` MUST read the levels from `README.md` and `AGENTS.md` at the repository's root, spelled in that case, and from no other file.
  Test: `status::tests::the_level_is_read_from_each_file`
  Why: [status-checks](../decisions/status-checks.md)
- **STATUS-2:** `tend` MUST take as a status line each line outside fenced code that starts exactly `> **Status: ` in the README, or `**Current status: ` in AGENTS.md, its level being the text from there to the first `.**` on that line.
  Test: `status::tests::the_level_is_read_from_each_file`
  Why: [status-checks](../decisions/status-checks.md)
- **STATUS-3:** If either file is missing, has no status line or more than one, or has a status line without `.**`, `tend` MUST fail.
  Test: `status::tests::a_missing_file_or_status_line_fails`
  Why: [status-checks](../decisions/status-checks.md)
- **STATUS-4:** If a level is not exactly, without trimming or case folding, `pre-implementation`, `early development`, `working`, `released`, `deployed`, `in use`, or `pressed`, `tend` MUST fail.
  Test: `status::tests::a_level_off_the_list_fails`
  Why: [status-checks](../decisions/status-checks.md)
- **STATUS-5:** When each file has one status line, if the two levels differ, `tend` MUST fail on AGENTS.md's line, naming both levels.
  Example: `AGENTS.md:10: the level is "early development", but README.md:22 says "seedling".`
  Test: `status::tests::the_two_levels_must_match`
  Why: [status-checks](../decisions/status-checks.md)
- **STATUS-6:** If the paragraph holding a status line, up to a blank line or a line that is only `>`, holds a task ID, `tend` MUST fail.
  Test: `status::tests::a_status_paragraph_names_no_task_ids`
  Why: [status-checks](../decisions/status-checks.md)
- **STATUS-7:** `tend` MUST read as a task ID `T`, or `task` or `tasks` in any case and a space, then digit runs joined by at least one dot, with no letter or digit just before it.
  Example: `T1.12` and `Task 1.1` are task IDs; `T1`, `t1.1`, and `subtask 1.1` are not.
  Test: `status::tests::task_ids_are_read_as_written`
  Why: [status-checks](../decisions/status-checks.md)

## Non-goals

- Whether the details after the closing `.**` are true: that is review's.
- Themed wording after the closing `.**`.

## Related decisions

- [Status checks](../decisions/status-checks.md)
- Muniment's [status](https://github.com/vixygrey/muniment/blob/main/docs/decisions/status.md) record

## History

- 2026-12-21: first recorded (#93).
- 2026-12-22: requirements link the record that explains them, because Muniment's requirement-metadata asks for it (#131); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/status.md).
