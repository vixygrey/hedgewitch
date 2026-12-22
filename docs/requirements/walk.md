---
area: walk
type: functional
sources: [the maintainer]
paths: [src/walk.rs, src/report.rs, src/terminal.rs, src/leavings.rs, src/slow_roots.rs, schema/**]
anchored: false
---

# Walk

Requirements for `hedgewitch walk` and its report, in the format Muniment's [requirement-areas](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-areas.md) sets out.

## Purpose

`walk` surveys every repository in the grounds file and reports what it finds, changing nothing.

## Requirements

- **WALK-1:** `walk` MUST match leavings with `.gitignore` syntax against the path of every file at the tip of the default branch. The built-in patterns are `.agent/`, `PLAN*.md`, `*.log`, and `scratch/`; patterns in `grounds.kdl` follow them for every repository, and `leavings replace=#true` replaces them.
  Test: `leavings::tests::the_built_in_patterns_find_common_debris`, `leavings::tests::anchored_and_negated_patterns_follow_gitignore`, `leavings::tests::the_grounds_file_extends_or_replaces_the_patterns`
  Why: [walk-report](../decisions/walk-report.md)
- **WALK-2:** The report MUST name, for each leaving, the newest commit on the default branch that changed it.
  Test: `leavings::tests::each_leaving_cites_the_last_commit_that_touched_it`
  Why: [walk-report](../decisions/walk-report.md)
- **WALK-3:** If a leavings pattern isn't valid `.gitignore` syntax, `walk` MUST stop as WALK-5 does, naming the pattern, before it reads any repository.
  Test: `walk::tests::a_bad_leavings_pattern_stops_the_walk_before_any_repository_is_read`
  Why: [grounds-file](../decisions/grounds-file.md)
- **WALK-4:** If any repository's report carries an error, such as a repository `walk` can't read, `walk` MUST go on to the rest and exit 1. The `walk` command MUST otherwise exit 0, whatever it finds.
  Test: `report::tests::the_exit_status_is_nonzero_only_when_a_repository_couldnt_be_walked`, `walk::tests::a_repository_that_cant_be_read_is_an_error_and_the_walk_goes_on`
  Why: [walk-report](../decisions/walk-report.md)
- **WALK-5:** If the grounds file can't be read, or `gh` rejects a request for want of credentials, `walk` MUST stop before reading any further repository, with exit status 1.
  Test: `walk_stops_when_the_grounds_file_is_missing`, `walk_stops_when_gh_has_no_credentials`
  Why: [walk-report](../decisions/walk-report.md)
- **WALK-6:** The report's `schema_version` MUST stay the same when a field is added, and increase when one is removed, renamed, or changes meaning.
  Check: inspection of every change to `schema/`.
  Why: [walk-report](../decisions/walk-report.md)
- **WALK-7:** The schema for each `schema_version` MUST forbid fields it doesn't name, and `walk --json` MUST validate against the schema for its own `schema_version`, which [WALKDOCS-14](walk-documents.md) shows is edited in place when a field is added.
  Test: `report::tests::the_report_matches_its_schema`, `report::tests::the_schema_rejects_fields_it_doesnt_name`, `walk_json_matches_its_schema_and_unreadable_repositories_exit_1`
  Why: [walk-report](../decisions/walk-report.md)
- **WALK-8:** The README MUST document the report's schema and where its file is.
  Check: inspection of the README's report section, which links `schema/`.
  Why: [walk-report](../decisions/walk-report.md)
- **WALK-9:** The siblings of a job MUST be the other jobs of its workflow file that WALK-11 lets be judged, each matrix job counting as its own; a workflow with fewer than two such jobs MUST NOT be judged.
  Test: `slow_roots::tests::a_workflow_with_one_job_is_never_judged`
  Why: [slow-roots](../decisions/slow-roots.md)
- **WALK-10:** The `slow-roots` check MUST read each workflow GitHub lists as `active` over its latest `runs` successful runs on the default branch, and take a job's median over the runs it succeeded in. A job's time in a run is its `completed_at` less its `started_at`, and the median of an even count is the mean of the middle two, rounded down to a second.
  Test: `slow_roots::tests::only_successful_jobs_are_timed`, `slow_roots::tests::medians_ignore_one_slow_run`
  Why: [slow-roots](../decisions/slow-roots.md)
- **WALK-11:** If a workflow has fewer than `needed` successful runs, the `slow-roots` check MUST NOT judge it, and the report MUST note it; a job that succeeded fewer times is neither judged nor a sibling.
  Test: `slow_roots::tests::a_workflow_with_too_few_runs_is_noted_not_judged`, `slow_roots::tests::a_job_with_too_few_successes_is_neither_judged_nor_a_sibling`
  Why: [slow-roots](../decisions/slow-roots.md)
- **WALK-12:** When a job's median is at least `ratio` times the median of its siblings' medians, 3 by default, and at least `floor-seconds`, 120 by default, the `slow-roots` check MUST report it as a slow root.
  Test: `slow_roots::tests::a_job_three_times_its_siblings_and_over_the_floor_is_slow`, `slow_roots::tests::a_job_under_the_ratio_or_the_floor_is_not_slow`
  Why: [slow-roots](../decisions/slow-roots.md)
- **WALK-13:** The `slow-roots` node of `grounds.kdl` MUST give `runs` as a whole number from 1 to 100, 10 by default, `needed` from 1 to `runs`, 5 by default, `ratio` as a number above 1, and `floor-seconds` as a whole number of 0 or more; any other value stops the walk as WALK-5 does. The report's `settings` MUST state the values used, and the check's notes MUST NOT change the exit status.
  Test: `grounds::tests::slow_roots_settings_out_of_range_are_errors`, `grounds::tests::slow_roots_settings_are_read`
  Why: [slow-roots](../decisions/slow-roots.md)
- **WALK-14:** The `slow-roots` check SHOULD read the jobs of at most 8 runs at a time.
  Check: inspection of `src/slow_roots.rs`.
  Why: [slow-roots](../decisions/slow-roots.md)

## Non-goals

- Changing anything: `walk` reports, and prune and press change.
- Failing on findings: gating CI on them means reading the report.

## Related decisions

- [The walk report](../decisions/walk-report.md)
- [Slow roots](../decisions/slow-roots.md)
- [Reading repositories](../decisions/reading-repositories.md)
- [The grounds file](../decisions/grounds-file.md)
- Drift, glyphs, mastheads, and shared files: [drift.md](drift.md)

## History

- 2026-12-18: first recorded, from the numbered ADRs (#65).
- 2026-12-22: requirements open in an EARS form, link the record that explains them, and say exactly what the code does, because Muniment's requirement-areas and requirement-metadata ask for both and a cold read found them unclear (#127); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/walk.md).
