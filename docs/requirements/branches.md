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

Merged branches are the branches BRANCH-1 and BRANCH-2 count as merged; `walk` reports them and `prune --only branches` deletes them. The branch check is how both decide.

## Requirements

- **BRANCH-1:** The branch check MUST count a branch as merged only when its tip is reachable from the default branch and isn't one of the default branch's first-parent commits, so a branch with no commits of its own never counts.
  Test: `branches::tests::only_landed_unprotected_branches_without_an_open_pull_request_are_merged`
  Why: [merged-branches](../decisions/merged-branches.md)
- **BRANCH-2:** The branch check MUST NOT count as merged the default branch, a protected branch, or a branch an open pull request in the repository comes from.
  Test: `branches::tests::only_landed_unprotected_branches_without_an_open_pull_request_are_merged`
  Why: [merged-branches](../decisions/merged-branches.md)
- **BRANCH-3:** The branch check MUST ask GitHub about protection and pull requests only when some branch meets BRANCH-1.
  Test: `branches::tests::github_is_asked_only_when_a_branch_is_merged`
  Why: [merged-branches](../decisions/merged-branches.md)
- **BRANCH-4:** If the repository has 1000 or more open pull requests, the branch check MUST judge no branch merged, and its error MUST say why.
  Test: `branches::tests::too_many_open_pull_requests_to_judge_is_an_error`
  Why: [merged-branches](../decisions/merged-branches.md)
- **BRANCH-5:** `walk` MUST report each merged branch with the commit at its tip.
  Test: `walk::tests::a_walk_reports_merged_branches`, `report::tests::the_report_matches_its_schema`
  Why: [merged-branches](../decisions/merged-branches.md)
- **BRANCH-6:** When `--cut` isn't given, `prune --only branches` MUST print to stdout every branch it would delete, with its tip, and change nothing.
  Test: `branches::tests::only_landed_unprotected_branches_without_an_open_pull_request_are_merged`, `branches::tests::github_is_asked_only_when_a_branch_is_merged`
  Why: [merged-branches](../decisions/merged-branches.md)
- **BRANCH-7:** `prune --only branches --cut` MUST delete a branch only while it points at the tip prune read, and report a branch that moved or is gone without deleting it.
  Test: `branches::tests::a_cut_deletes_only_branches_still_where_they_were_read`
  Why: [merged-branches](../decisions/merged-branches.md)
- **BRANCH-8:** `prune --only branches` MUST refuse a repository outside the grounds file.
  Test: `branches::tests::a_repository_outside_the_grounds_file_is_refused`
  Why: [merged-branches](../decisions/merged-branches.md)

## Non-goals

- Branches landed by squash or rebase: they never count as merged.
- Branches in forks, or in clones on people's machines.

## Related decisions

- [Merged branches](../decisions/merged-branches.md)
- [Prune](../decisions/prune.md)

## History

- 2026-12-18: first recorded (#48).
- 2026-12-22: requirements open in an EARS form, link the record that explains them, and say exactly what the code does, because Muniment's requirement-areas and requirement-metadata ask for both and a cold read found them unclear (#128); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/branches.md).
