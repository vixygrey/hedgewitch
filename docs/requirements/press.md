---
area: press
type: functional
sources: [the maintainer]
paths: [src/press.rs]
anchored: false
---

# Press

Requirements for `press`, which retires a repository, in the format Muniment's [requirement-areas](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-areas.md) sets out.

## Purpose

Press retires a repository on purpose: a signed tag, a release, a Pressed note, and an archive, each stage asked for first. It commits and pushes as [prune.md](prune.md) sets.

## Requirements

- **PRESS-1:** `press` MUST take `<repo> --at <version> --reason <text>`, with an optional `--successor`, for a repository in the grounds file; its tag is `v<version>`, or `<version>` when only that exists.
  Test: `press::tests::bad_requests_are_refused_before_anything_is_read`, `press_needs_a_version_and_a_reason`, `press_refuses_a_repository_outside_the_grounds`
  Why: [press](../decisions/press.md)
- **PRESS-2:** If any file on the default branch differs from the tag's, aside from the README's Pressed note and status lines that differ from the tag's only in a level of `pressed`, `press` MUST stop, naming the files, or the first 10 and how many more.
  Test: `press::tests::a_branch_past_its_release_is_refused`, `press::tests::long_lists_of_differing_files_are_cut_short`, `press::tests::pressed_status_lines_may_differ_from_the_tag`
  Why: [press](../decisions/press.md)
- **PRESS-3:** If the tag is missing, `press` MUST make it with `git tag --sign` on the default branch's head, check it for a signature, and push it alone; an existing tag is used as it is.
  Test: `vcs::tests::tags_are_signed_checked_and_pushed_alone`
  Why: [press](../decisions/press.md)
- **PRESS-4:** If the tag has no release, `press` MUST create one through `gh release create --verify-tag`, with notes saying the project is pressed, and why.
  Test: `press::tests::the_first_stage_tags_publishes_and_proposes_the_note`
  Why: [press](../decisions/press.md)
- **PRESS-5:** The Pressed note MUST go at the README's top, after leading HTML comments, as a block quote with `<!-- hedgewitch:pressed -->`, giving the date, the release, the reason, and any successor, on `chore/<issue>-press`.
  Test: `press::tests::the_note_goes_after_leading_comments_and_comes_out_again`
  Why: [press](../decisions/press.md)
- **PRESS-6:** When it archives the repository, `press` MUST put the glyph and `Pressed at <version>.` before the description's existing text, unless the description already contains `Pressed at <version>`.
  Test: `press::tests::descriptions_say_pressed_once`, `press::tests::the_second_stage_describes_and_archives_once_the_note_has_landed`
  Why: [press](../decisions/press.md)
- **PRESS-7:** `press` MUST ask before each stage that writes, only at a terminal, and take only `y` or `yes`, in any case and trimmed, as yes; without a terminal, or with `--dry-run`, it shows the plan and stops.
  Test: `press::tests::saying_no_changes_nothing`
  Why: [press](../decisions/press.md)
- **PRESS-8:** `press` MUST read on each run what is done, the tag, release, open Writ, landed note, and archive, and plan only the rest.
  Test: `press::tests::an_open_note_pull_request_is_waited_for`
  Why: [press](../decisions/press.md)
- **PRESS-9:** When it writes the Pressed note's commit, `press` MUST set the level of each status line in `README.md` and `AGENTS.md` at the repository's root to `pressed`, replacing only the text between the line's prefix and its first `.**`; a level already `pressed` stays.
  A status line is one [STATUS-2](status.md) reads: outside fenced code, starting `> **Status:` and a space in the README, or `**Current status:` and a space in AGENTS.md.
  Example: `> **Status: released.**` becomes `> **Status: pressed.**`, and `**Current status: released.** v1.2 is the last.` becomes `**Current status: pressed.** v1.2 is the last.`
  Test: `press::tests::status_lines_are_set_to_pressed`
  Why: [press](../decisions/press.md), [status-checks](../decisions/status-checks.md)
- **PRESS-10:** If either file is absent or has no status line, `press` MUST leave it as it is.
  Test: `press::tests::a_file_without_a_status_line_is_left_alone`
  Why: [press](../decisions/press.md), [status-checks](../decisions/status-checks.md)
- **PRESS-11:** If either file on the default branch's head has more than one status line, `press` MUST show the plan naming each line's file and number, then stop with a non-zero exit before any stage, `--dry-run` included.
  Test: `press::tests::several_status_lines_stop_press`
  Why: [press](../decisions/press.md), [status-checks](../decisions/status-checks.md)
- **PRESS-12:** When the plan includes the Pressed note, the plan MUST give one indented line per file, naming its old level, or saying it is absent or has no status line.
  Example: `set README.md's status level to pressed (was "released")` and `leave AGENTS.md as it is: it has no status line`
  Test: `press::tests::the_plan_names_the_status_lines`
  Why: [press](../decisions/press.md), [status-checks](../decisions/status-checks.md)

## Non-goals

- Rolling a branch back to its release: that is the maintainer's change.
- Adding a status line where a file has none: where and how it reads is the repository's choice.
- Status lines once the Pressed note has landed: press doesn't change them.

## Related decisions

- [Writing changes](../decisions/writing-changes.md)
- [Press](../decisions/press.md)
- [Status checks](../decisions/status-checks.md), whose status lines PRESS-9 to PRESS-12 set

## History

- 2026-12-18: first recorded, from prune-and-press (#65).
- 2026-12-22: the first run sets the status level to `pressed` (PRESS-2, PRESS-9 to PRESS-12), because a pressed repository kept claiming its old level, and PRESS-7 says what counts as yes (#111); [the old text](https://github.com/vixygrey/hedgewitch/blob/2dfddfb9b97ac3b125765d1adcfe2887613bb5a8/docs/requirements/press.md).
- 2026-12-22: requirements open in an EARS form, link the record that explains them, and say exactly what the code does, because Muniment's requirement-areas and requirement-metadata ask for both and a cold read found them unclear (#128); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/press.md).
