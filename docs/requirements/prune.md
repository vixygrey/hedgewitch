---
area: prune
type: functional
sources: [the maintainer]
paths: [src/prune.rs, src/vcs.rs, src/change.rs]
anchored: false
---

# Prune

Requirements for `prune`, and the way every rite that changes a repository commits and pushes, in the format Muniment's [requirement-areas](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-areas.md) sets out.

## Purpose

Prune cuts leavings through a Writ and a pull request, each change made as a person on the estate would make it.

## Requirements

- **PRUNE-1:** Prune's Writ MUST be titled `writ: remove leftover files`, its branch `chore/<issue>-prune-leavings`, and its commit and pull request `chore: remove leftover files`, with a `Refs: #<issue>` footer. The Writ's and pull request's bodies list every removal and end with `<!-- hedgewitch:prune:leavings -->`.
  Test: `prune::tests::texts_list_every_cut_and_carry_the_marker`, `prune::tests::a_cut_files_a_writ_pushes_a_signed_commit_and_opens_a_pull_request`
- **PRUNE-2:** A rerun MUST reuse the open Writ with the marker that the running account filed, rewriting its body, and rebuild its branch from the default branch, rewriting an open pull request's body.
  Test: `prune::tests::a_rerun_reuses_the_open_writ_and_pull_request`, `vcs::tests::a_rerun_replaces_the_earlier_cut`
- **PRUNE-3:** With nothing to cut, prune MUST change nothing, and name any open Writ that still lists the cut.
  Test: `prune::tests::nothing_to_cut_changes_nothing`
- **PRUNE-4:** Without `--cut`, prune MUST print every path, the Writ, the branch, and the pull request, and change nothing.
  Test: `prune::tests::a_dry_run_reads_and_changes_nothing`
- **PRUNE-5:** A change MUST refuse a branch named like the default branch, and paths outside its checkout, and push only its own branch.
  Test: `vcs::tests::paths_outside_the_checkout_and_the_default_branch_are_refused`
- **PRUNE-6:** Each commit MUST be made with `git commit --gpg-sign`, and nothing pushed unless the commit object carries a signature.
  Test: `vcs::tests::an_unsigned_commit_is_found_unsigned`, `vcs::tests::without_a_signing_key_no_commit_is_made`
- **PRUNE-7:** `pre-commit run --hook-stage pre-push` MUST run over the new commits before `git push`, and a failing hook stops the push.
  Test: `vcs::tests::the_cut_is_made_signed_and_pushed`, `vcs::tests::a_failing_pre_push_hook_stops_the_git_push`
- **PRUNE-8:** Without pre-commit or a `.pre-commit-config.yaml`, a change MUST stop before filing or changing anything, saying which to add.
  Test: `vcs::tests::a_push_needs_pre_commit_and_a_hook_configuration`, `prune::tests::without_a_scanned_push_nothing_is_filed`
- **PRUNE-9:** A push MUST name the commit it expects the branch to hold, or none for a new branch, and leave a branch that moved alone.
  Test: `vcs::tests::a_branch_that_moved_since_the_fetch_is_not_replaced`
- **PRUNE-10:** Commit messages MUST wrap at 72 columns.
  Test: `press::tests::commit_messages_wrap_at_72_columns`, `change::tests::text_wraps_at_72_columns_by_words`

## Non-goals

- Cutting anything but leavings.
- Handling keys: git signs with the runner's own setup.

## Related decisions

- [Writing changes](../decisions/writing-changes.md)
- [Prune](../decisions/prune.md)

## History

- 2026-12-18: first recorded, from prune-and-press (#65).
