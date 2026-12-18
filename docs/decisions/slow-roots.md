---
status: accepted
date: 2026-12-18
area: walk
scope: repo
---

# Slow roots

A slow root is a CI job whose median over the last ten successful runs is at least three times its workflow's other jobs' and over two minutes, rather than any job over a fixed time. Only jobs worth fixing are reported. The cost is that a one-job workflow, or one with too few runs, isn't judged.

## Decision

- A job's **siblings** are the other jobs of its workflow file; each matrix job is a job of its own. A workflow with one job is never judged.
- Hedgewitch reads each active workflow's latest successful runs on the default branch. A job's median is taken over the runs it succeeded in.
- A job is **slow** when its median is at least `ratio` times its siblings' median and at least `floor-seconds`.
- `grounds.kdl`'s `slow-roots` node sets `runs` (10), `needed` (5), `ratio` (3), and `floor-seconds` (120); the report states the settings used, and notes what it couldn't judge.

## Options considered

- **Siblings, a ratio, and a floor (chosen):** matches "far longer than their siblings", and ignores short jobs.
- **A fixed time limit:** simpler, but the right limit differs between repositories.
- **20 runs:** steadier medians, at twice the requests.

## Consequences

- A walk reads up to 1 + W + W × `runs` requests per repository with W workflows, eight at a time; measured on 2026-12-15, six repositories took 47 seconds.
- A slow job in a workflow of its own, or a workflow where every job is slow, is never found.
- It needs the Actions: read permission.

## History

- 2026-12-15: decided as ADR-0010; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0010-slow-roots.md).
- 2026-12-18: moved to this topic file, with its detailed rules in [walk.md](../requirements/walk.md) (#65).
