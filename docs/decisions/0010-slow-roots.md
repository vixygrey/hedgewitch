# ADR-0010: A slow root is a job three times slower than its workflow's other jobs and over two minutes, over the last ten successful runs

**Status:** Accepted
**Date:** 2026-12-15, in UTC
**Refs:** [#22](https://github.com/vixygrey/hedgewitch/issues/22), [ADR-0003](0003-reading-the-estate.md), [ADR-0006](0006-json-report-schema.md), [ADR-0009](0009-what-walk-reports.md)

## Context

The README promises that `walk` reports slow roots, "CI jobs that take far longer than their siblings", and issue #22 asks that the threshold and the number of runs considered be stated in the report and set in `grounds.kdl`, and that a repository with too few runs to judge be skipped with a note saying so.
Several things need deciding:

- which jobs a job is compared with;
- when a job counts as slow;
- how many runs are read, and how few are too few;
- where the report states the settings and what it skipped.

GitHub keeps each workflow run's jobs with their start and end times, readable through `gh api` (ADR-0003).
Each run's jobs take one request, so the number of runs read sets the cost of a walk.

## Decision

- **Siblings** are the other jobs of the same workflow file. A job is compared with the median of its siblings' medians. A workflow with one job is never judged. Each job of a matrix, such as `test (ubuntu-latest)`, is a job of its own.

- **Runs:** for each active workflow, Hedgewitch reads its latest successful runs on the default branch, 10 by default. A job's median is taken over the runs in which it succeeded. A workflow with fewer successful runs than needed, 5 by default, isn't judged, and the repository's report gains a note saying so. A job that succeeded in fewer runs than needed is neither judged nor counted as a sibling.

- **Slow:** a job is reported when its median is at least 3 times its siblings' median and at least 120 seconds, so a 40-second job beside 10-second ones isn't reported.

- **Settings:** `grounds.kdl` can change all four in a `slow-roots` node:

  ```kdl
  slow-roots {
      runs 10
      needed 5
      ratio 3
      floor-seconds 120
  }
  ```

  `runs` is 1 to 100 (one page of GitHub's API), `needed` is 1 to `runs`, `ratio` is above 1, and `floor-seconds` is 0 or more.

- **The report** gains a top-level `settings` object holding the slow-roots settings used, and each repository gains a `notes` list of plain sentences about what wasn't judged and why. Both are fields added within version 1 of the JSON report (ADR-0006). Notes don't change the exit status: they're not errors (ADR-0009).

## Consequences

A walk reads up to 1 + W + W × `runs` requests per repository for W workflows: about 34 for a repository with three workflows.
GitHub's limit of 5,000 requests an hour allows walking about 140 such repositories an hour.
Each request takes about half a second, so each run's jobs are read up to 8 at a time: measured on 2026-12-15, walking six of the estate's repositories took 47 seconds this way, and 130 seconds one request at a time.
A slow job in a workflow of its own is never found; nor is a workflow where every job is slow.
Medians over ten runs ignore one slow run caused by a cold cache or a busy runner, but a job that became slow in its last few runs isn't reported until it is slow in most of them.
Reading CI runs needs the Actions: read permission.

## Alternatives considered

- **Every job in the repository as siblings:** finds a slow job in a one-job workflow, but compares unlike work, such as a release build with a lint.
- **A ratio with no floor:** simpler, but reports short jobs nobody would bother to speed up.
- **A fixed time limit, ignoring siblings:** doesn't match "far longer than their siblings", and the right limit differs between repositories.
- **20 runs:** steadier medians at twice the requests and time.
- **Stating the settings only in the terminal report:** scripts reading `--json` couldn't tell which thresholds produced a finding.
