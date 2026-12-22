---
status: accepted
date: 2026-12-21
area: walk
scope: repo
---

# Walk document reports

walk reports audited releases missing evidence, threat models and data inventories past their review dates, and design markers whose issue is closed or missing, asking GitHub, rather than leaving these to tend, which runs offline.
What an auditor checks first, and design marked unbuilt after it was built, show in one report.
The cost is more GitHub requests per walk.

## Decision

- Release evidence is checked for audited repositories' releases published on or after their `audited.md` `adopted` date, by asset name and by GitHub's attestation store.
- Review dates and design markers are checked in every repository that has those documents.
- These are findings: they don't change `walk`'s exit status, and the report gains fields under the same `schema_version`.
- Asset names, dates, and limits are in [walk-documents](../requirements/walk-documents.md).

## Options considered

- **walk, reading the default branch and GitHub (chosen):** CI stays offline, and one report covers the estate.
- **tend with a token:** every CI run needs network and a token.
- **A separate command:** one more thing to run.

## Consequences

- An audited release workflow names its assets as walk expects.
- Releases from before a repository adopted the profile aren't reported.

## History

- 2026-12-21: first recorded (#100), with the closed-marker report moved from #91.
- 2026-12-22: evidence starts at `adopted`, because records no longer carry `date` (#121); [the old text](https://github.com/vixygrey/hedgewitch/blob/fa718ec9d7c0e9e137de595510e9f1e2dc5f02a3/docs/decisions/walk-document-reports.md).
