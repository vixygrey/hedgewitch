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

Prune cuts leavings through a Writ and a pull request, each change made as a person on the estate would make it. A rite is a run of `prune` that cuts leavings, or of `press`, that commits or pushes; a dry run isn't one, and nor is `prune --only branches`, which deletes branches through GitHub as [branches.md](branches.md) sets.

## Requirements

- **PRUNE-1:** The Writ `prune` files MUST be titled `writ: remove leftover files`, its branch `chore/<issue>-prune-leavings`, and its commit and pull request `chore: remove leftover files`, with a `Refs: #<issue>` footer. The Writ's and pull request's bodies list every removal and end with `<!-- hedgewitch:prune:leavings -->`.
  Test: `prune::tests::texts_list_every_cut_and_carry_the_marker`, `prune::tests::a_cut_files_a_writ_pushes_a_signed_commit_and_opens_a_pull_request`
  Why: [prune](../decisions/prune.md)
- **PRUNE-2:** When an open Writ filed by the running account holds PRUNE-1's marker in its body, `prune` MUST reuse it, the lowest-numbered if several do, rewriting its body, and rebuild its branch from the default branch, rewriting the body of any open pull request from that branch.
  Test: `prune::tests::a_rerun_reuses_the_open_writ_and_pull_request`, `vcs::tests::a_rerun_replaces_the_earlier_cut`
  Why: [prune](../decisions/prune.md)
- **PRUNE-3:** If there is nothing to cut, `prune` MUST change nothing, and name any open Writ PRUNE-2 would reuse.
  Test: `prune::tests::nothing_to_cut_changes_nothing`
  Why: [prune](../decisions/prune.md)
- **PRUNE-4:** When `--cut` isn't given, `prune` MUST print every path, and the Writ, branch, and pull request it would make or reuse, and change nothing.
  Test: `prune::tests::a_dry_run_reads_and_changes_nothing`
  Why: [prune](../decisions/prune.md)
- **PRUNE-5:** The rite MUST refuse a branch whose name equals the default branch's, and paths outside its checkout, and push only its own branch.
  Test: `vcs::tests::paths_outside_the_checkout_and_the_default_branch_are_refused`
  Why: [writing-changes](../decisions/writing-changes.md)
- **PRUNE-6:** The rite MUST make each commit with `git commit --gpg-sign`, and push nothing unless the commit object carries a signature.
  Test: `vcs::tests::an_unsigned_commit_is_found_unsigned`, `vcs::tests::without_a_signing_key_no_commit_is_made`
  Why: [prune](../decisions/prune.md)
- **PRUNE-7:** The rite MUST run `pre-commit run --hook-stage pre-push` over the new commits before `git push`, and MUST NOT push if a hook fails.
  Test: `vcs::tests::the_cut_is_made_signed_and_pushed`, `vcs::tests::a_failing_pre_push_hook_stops_the_git_push`
  Why: [prune](../decisions/prune.md)
- **PRUNE-8:** If `pre-commit --version` fails, or the default branch has no `.pre-commit-config.yaml` at its root, the rite MUST stop before its first change, `press`'s tag included, saying which to add.
  Test: `vcs::tests::a_push_needs_pre_commit_and_a_hook_configuration`, `prune::tests::without_a_scanned_push_nothing_is_filed`
  Why: [prune](../decisions/prune.md)
- **PRUNE-9:** When the rite pushes a branch, the rite MUST name the commit it expects the branch to hold, or none for a new branch, and leave a branch that moved alone.
  Test: `vcs::tests::a_branch_that_moved_since_the_fetch_is_not_replaced`
  Why: [writing-changes](../decisions/writing-changes.md)
- **PRUNE-10:** The rite MUST wrap the commit messages it writes at 72 columns.
  Test: `press::tests::commit_messages_wrap_at_72_columns`, `change::tests::text_wraps_at_72_columns_by_words`
  Why: [writing-changes](../decisions/writing-changes.md)

## Non-goals

- Cutting anything but leavings.
- Handling keys: git signs with the runner's own setup.

## Related decisions

- [Writing changes](../decisions/writing-changes.md)
- [Prune](../decisions/prune.md)

## History

- 2026-12-18: first recorded, from prune-and-press (#65).
- 2026-12-22: requirements open in an EARS form, link the record that explains them, and say exactly what the code does, because Muniment's requirement-areas and requirement-metadata ask for both and a cold read found them unclear (#128); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/prune.md).
