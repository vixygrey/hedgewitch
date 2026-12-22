---
area: branches
type: functional
sources: [the maintainer]
paths: [src/branches.rs]
anchored: false
---

# Branches

Requirements for finding and deleting merged branches, in the format Muniment's [requirement-areas](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-areas.md) sets out.

## Purpose

Merged branches are branches whose work has landed; `walk` reports them and `prune --only branches` deletes them.

## Requirements

- **BRANCH-1:** A branch MUST count as merged only when its tip is reachable from the default branch and isn't one of the default branch's first-parent commits, so a branch with no commits of its own never does.
  Test: `branches::tests::only_landed_unprotected_branches_without_an_open_pull_request_are_merged`
- **BRANCH-2:** The default branch, protected branches, and branches an open pull request in the repository comes from MUST NOT count as merged.
  Test: `branches::tests::only_landed_unprotected_branches_without_an_open_pull_request_are_merged`
- **BRANCH-3:** GitHub MUST be asked about protection and pull requests only when some branch is merged.
  Test: `branches::tests::github_is_asked_only_when_a_branch_is_merged`
- **BRANCH-4:** With 1000 or more open pull requests, no branch MUST be judged merged, and the error MUST say why.
  Test: `branches::tests::too_many_open_pull_requests_to_judge_is_an_error`
- **BRANCH-5:** `walk` MUST report each merged branch with the commit at its tip.
  Test: `walk::tests::a_walk_reports_merged_branches`, `report::tests::the_report_matches_its_schema`
- **BRANCH-6:** Without `--cut`, `prune --only branches` MUST list every branch it would delete, with its tip, and change nothing.
  Test: `branches::tests::only_landed_unprotected_branches_without_an_open_pull_request_are_merged`, `branches::tests::github_is_asked_only_when_a_branch_is_merged`
- **BRANCH-7:** `--cut` MUST delete a branch only while it points at the tip prune read, and report a branch that moved or is gone without deleting it.
  Test: `branches::tests::a_cut_deletes_only_branches_still_where_they_were_read`
- **BRANCH-8:** A repository outside the grounds file MUST be refused.
  Test: `branches::tests::a_repository_outside_the_grounds_file_is_refused`

## Non-goals

- Branches landed by squash or rebase: they never count as merged.
- Branches in forks, or in clones on people's machines.

## Related decisions

- [Merged branches](../decisions/merged-branches.md)
- [Prune](../decisions/prune.md)

## History

- 2026-12-18: first recorded (#48).
