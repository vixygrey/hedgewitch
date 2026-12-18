---
area: press
paths: [src/press.rs]
anchored: false
---

# Press

Requirements for `press`, which retires a repository, in the format Muniment's [requirement-areas](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-areas.md) sets out.

## Purpose

Press retires a repository on purpose: a signed tag, a release, a Pressed note, and an archive, each stage asked for first. It commits and pushes as [prune.md](prune.md) sets.

## Requirements

- **PRESS-1:** Press MUST take `<repo> --at <version> --reason <text>`, with an optional `--successor`, for a repository in the grounds file; its tag is `v<version>`, or `<version>` when only that exists.
  Test: `press::tests::bad_requests_are_refused_before_anything_is_read`, `press_needs_a_version_and_a_reason`, `press_refuses_a_repository_outside_the_grounds`
- **PRESS-2:** Press MUST stop, naming the files that differ, unless every file on the default branch matches the tag's, the README aside from the Pressed note.
  Test: `press::tests::a_branch_past_its_release_is_refused`, `press::tests::long_lists_of_differing_files_are_cut_short`
- **PRESS-3:** A missing tag MUST be made with `git tag --sign` on the default branch's head, checked for a signature, and pushed alone; an existing tag is used as it is.
  Test: `vcs::tests::tags_are_signed_checked_and_pushed_alone`
- **PRESS-4:** A tag without a release MUST get one through `gh release create --verify-tag`, whose notes say the project is pressed, and why.
  Test: `press::tests::the_first_stage_tags_publishes_and_proposes_the_note`
- **PRESS-5:** The Pressed note MUST go at the README's top, after leading HTML comments, as a block quote with `<!-- hedgewitch:pressed -->`, giving the date, the release, the reason, and any successor, on `chore/<issue>-press`.
  Test: `press::tests::the_note_goes_after_leading_comments_and_comes_out_again`
- **PRESS-6:** Archiving MUST set the description to the glyph and `Pressed at <version>.` before the existing text, unless it already says so.
  Test: `press::tests::descriptions_say_pressed_once`, `press::tests::the_second_stage_describes_and_archives_once_the_note_has_landed`
- **PRESS-7:** Press MUST ask before each stage that writes, only at a terminal, and take anything but yes as no; without a terminal, or with `--dry-run`, it shows the plan and stops.
  Test: `press::tests::saying_no_changes_nothing`
- **PRESS-8:** Each press run MUST read what is done, the tag, release, open Writ, landed note, and archive, and plan only the rest.
  Test: `press::tests::an_open_note_pull_request_is_waited_for`

## Non-goals

- Rolling a branch back to its release: that is the maintainer's change.

## Related decisions

- [Writing changes](../decisions/writing-changes.md)
- [Press](../decisions/press.md)
