---
area: prune-and-press
paths: [src/prune.rs, src/press.rs, src/vcs.rs, src/change.rs]
anchored: false
---

# Prune and press

Requirements for the rites that change repositories, `prune` and `press`, in the format Muniment's [requirement-areas](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-areas.md) sets out.

## Purpose

Prune cuts leavings through a pull request, and press retires a repository, each change made as a person on the estate would make it.

## Requirements

- **RITE-1:** Prune's Writ MUST be titled `writ: remove leftover files`, its branch `chore/<issue>-prune-leavings`, and its commit and pull request `chore: remove leftover files`, with a `Refs: #<issue>` footer. The Writ's and pull request's bodies list every removal and end with `<!-- hedgewitch:prune:leavings -->`.
  Test: `prune::tests::texts_list_every_cut_and_carry_the_marker`, `prune::tests::a_cut_files_a_writ_pushes_a_signed_commit_and_opens_a_pull_request`
- **RITE-2:** A rerun MUST reuse the open Writ with the marker that the running account filed, rewriting its body, and rebuild its branch from the default branch, rewriting an open pull request's body.
  Test: `prune::tests::a_rerun_reuses_the_open_writ_and_pull_request`, `vcs::tests::a_rerun_replaces_the_earlier_cut`
- **RITE-3:** With nothing to cut, prune MUST change nothing, and name any open Writ that still lists the cut.
  Test: `prune::tests::nothing_to_cut_changes_nothing`
- **RITE-4:** Without `--cut`, prune MUST print every path, the Writ, the branch, and the pull request, and change nothing.
  Test: `prune::tests::a_dry_run_reads_and_changes_nothing`
- **RITE-5:** A change MUST refuse a branch named like the default branch, and paths outside its checkout, and push only its own branch.
  Test: `vcs::tests::paths_outside_the_checkout_and_the_default_branch_are_refused`
- **RITE-6:** Each commit MUST be made with `git commit --gpg-sign`, and nothing pushed unless the commit object carries a signature.
  Test: `vcs::tests::an_unsigned_commit_is_found_unsigned`, `vcs::tests::without_a_signing_key_no_commit_is_made`
- **RITE-7:** `pre-commit run --hook-stage pre-push` MUST run over the new commits before `git push`, and a failing hook stops the push.
  Test: `vcs::tests::the_cut_is_made_signed_and_pushed`, `vcs::tests::a_failing_pre_push_hook_stops_the_git_push`
- **RITE-8:** Without pre-commit or a `.pre-commit-config.yaml`, a change MUST stop before filing or changing anything, saying which to add.
  Test: `vcs::tests::a_push_needs_pre_commit_and_a_hook_configuration`, `prune::tests::without_a_scanned_push_nothing_is_filed`
- **RITE-9:** A push MUST name the commit it expects the branch to hold, or none for a new branch, and leave a branch that moved alone.
  Test: `vcs::tests::a_branch_that_moved_since_the_fetch_is_not_replaced`
- **RITE-10:** Press MUST take `<repo> --at <version> --reason <text>`, with an optional `--successor`, for a repository in the grounds file; its tag is `v<version>`, or `<version>` when only that exists.
  Test: `press::tests::bad_requests_are_refused_before_anything_is_read`, `press_needs_a_version_and_a_reason`, `press_refuses_a_repository_outside_the_grounds`
- **RITE-11:** Press MUST stop, naming the files that differ, unless every file on the default branch matches the tag's, the README aside from the Pressed note.
  Test: `press::tests::a_branch_past_its_release_is_refused`, `press::tests::long_lists_of_differing_files_are_cut_short`
- **RITE-12:** A missing tag MUST be made with `git tag --sign` on the default branch's head, checked for a signature, and pushed alone; an existing tag is used as it is.
  Test: `vcs::tests::tags_are_signed_checked_and_pushed_alone`
- **RITE-13:** A tag without a release MUST get one through `gh release create --verify-tag`, whose notes say the project is pressed, and why.
  Test: `press::tests::the_first_stage_tags_publishes_and_proposes_the_note`
- **RITE-14:** The Pressed note MUST go at the README's top, after leading HTML comments, as a block quote with `<!-- hedgewitch:pressed -->`, giving the date, the release, the reason, and any successor, on `chore/<issue>-press`.
  Test: `press::tests::the_note_goes_after_leading_comments_and_comes_out_again`
- **RITE-15:** Archiving MUST set the description to the glyph and `Pressed at <version>.` before the existing text, unless it already says so.
  Test: `press::tests::descriptions_say_pressed_once`, `press::tests::the_second_stage_describes_and_archives_once_the_note_has_landed`
- **RITE-16:** Press MUST ask before each stage that writes, only at a terminal, and take anything but yes as no; without a terminal, or with `--dry-run`, it shows the plan and stops.
  Test: `press::tests::saying_no_changes_nothing`
- **RITE-17:** Each press run MUST read what is done, the tag, release, open Writ, landed note, and archive, and plan only the rest.
  Test: `press::tests::an_open_note_pull_request_is_waited_for`
- **RITE-18:** Commit messages MUST wrap at 72 columns.
  Test: `press::tests::commit_messages_wrap_at_72_columns`, `change::tests::text_wraps_at_72_columns_by_words`

## Non-goals

- Cutting anything but leavings.
- Rolling a branch back to its release: that is the maintainer's change.
- Handling keys: git signs with the runner's own setup.

## Related decisions

- [Writing changes](../decisions/writing-changes.md)
- [Prune](../decisions/prune.md)
- [Press](../decisions/press.md)
