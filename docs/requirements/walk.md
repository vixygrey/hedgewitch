---
area: walk
paths: [src/walk.rs, src/report.rs, src/terminal.rs, src/leavings.rs, src/drift.rs, src/slow_roots.rs, schema/**]
anchored: false
---

# Walk

Requirements for `hedgewitch walk` and its report, in the format Muniment's [requirement-areas](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-areas.md) sets out.

## Purpose

`walk` surveys every repository in the grounds file and reports what it finds, changing nothing.

## Requirements

- **WALK-1:** Leavings MUST be matched with `.gitignore` syntax against every path on the default branch. The built-in patterns are `.agent/`, `PLAN*.md`, `*.log`, and `scratch/`; patterns in `grounds.kdl` add to them, and `leavings replace=#true` replaces them.
  Test: `leavings::tests::the_built_in_patterns_find_common_debris`, `leavings::tests::anchored_and_negated_patterns_follow_gitignore`, `leavings::tests::the_grounds_file_extends_or_replaces_the_patterns`
- **WALK-2:** Each leaving MUST name the last commit that touched it.
  Test: `leavings::tests::each_leaving_cites_the_last_commit_that_touched_it`
- **WALK-3:** An invalid leavings pattern MUST stop the walk, naming it, before any repository is read.
  Test: `walk::tests::a_bad_leavings_pattern_stops_the_walk_before_any_repository_is_read`
- **WALK-4:** Every repository MUST be checked for a masthead at the `masthead` path, with `{repo}` replaced by its name, by default `.assets/{repo}-masthead.png`, and for its description's glyph only where `grounds.kdl` gives one.
  Test: `drift::tests::every_repository_is_checked_for_a_masthead`, `drift::tests::the_grounds_file_can_move_mastheads`, `drift::tests::repositories_with_no_glyph_configured_are_not_judged_on_one`
- **WALK-5:** `walk` MUST exit 0 when it walks every repository, whatever it finds. A repository it can't read MUST be an error in the report, and the walk goes on and exits 1.
  Test: `report::tests::the_exit_status_is_nonzero_only_when_a_repository_couldnt_be_walked`, `walk::tests::a_repository_that_cant_be_read_is_an_error_and_the_walk_goes_on`
- **WALK-6:** A grounds file that can't be read, or `gh` without credentials, MUST stop the walk at once with exit status 1.
  Test: `walk_stops_when_the_grounds_file_is_missing`, `walk_stops_when_gh_has_no_credentials`
- **WALK-7:** The report's `schema_version` MUST stay the same when a field is added, and increase when one is removed, renamed, or changes meaning.
  Check: review of every change to `schema/`.
- **WALK-8:** Each version's schema MUST forbid fields it doesn't name, and `walk --json` MUST validate against the current one.
  Test: `report::tests::the_report_matches_its_schema`, `report::tests::the_schema_rejects_fields_it_doesnt_name`, `walk_json_matches_its_schema_and_unreadable_repositories_exit_1`
- **WALK-9:** The README MUST document the report's schema and where its file is.
  Check: the README's report section links `schema/`.
- **WALK-10:** A job's siblings MUST be the other jobs of its workflow file, each matrix job counting as its own; a workflow with one job MUST NOT be judged.
  Test: `slow_roots::tests::a_workflow_with_one_job_is_never_judged`
- **WALK-11:** The `slow-roots` check MUST read each active workflow's latest `runs` successful runs on the default branch, and take a job's median over the runs it succeeded in.
  Test: `slow_roots::tests::only_successful_jobs_are_timed`, `slow_roots::tests::medians_ignore_one_slow_run`
- **WALK-12:** A workflow with fewer than `needed` successful runs MUST NOT be judged, and the report MUST note it; a job that succeeded fewer times is neither judged nor a sibling.
  Test: `slow_roots::tests::a_workflow_with_too_few_runs_is_noted_not_judged`, `slow_roots::tests::a_job_with_too_few_successes_is_neither_judged_nor_a_sibling`
- **WALK-13:** A job MUST be reported as a slow root when its median is at least `ratio` times its siblings' median, 3 by default, and at least `floor-seconds`, 120 by default.
  Test: `slow_roots::tests::a_job_three_times_its_siblings_and_over_the_floor_is_slow`, `slow_roots::tests::a_job_under_the_ratio_or_the_floor_is_not_slow`
- **WALK-14:** `runs` MUST be 1 to 100, `needed` 1 to `runs`, `ratio` above 1, and `floor-seconds` 0 or more. The report's `settings` MUST state the values used, and its notes MUST NOT change the exit status.
  Test: `grounds::tests::slow_roots_settings_out_of_range_are_errors`, `grounds::tests::slow_roots_settings_are_read`
- **WALK-15:** Slow roots SHOULD read each run's jobs up to 8 at a time.
  Check: review of `src/slow_roots.rs`.

## Non-goals

- Changing anything: `walk` reports, and prune and press change.
- Failing on findings: gating CI on them means reading the report.

## Related decisions

- [The walk report](../decisions/walk-report.md)
- [Slow roots](../decisions/slow-roots.md)
- [Reading repositories](../decisions/reading-repositories.md)
