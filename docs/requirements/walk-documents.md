---
area: walk-documents
type: functional
sources: [Muniment]
paths: [src/evidence.rs, src/reviews.rs, src/markers.rs]
anchored: false
---

# Walk documents

Requirements for what `walk` reports from each repository's documents and releases, as Muniment's [release-evidence](https://github.com/vixygrey/muniment/blob/main/docs/decisions/release-evidence.md), [threat-model](https://github.com/vixygrey/muniment/blob/main/docs/decisions/threat-model.md), [data-inventory](https://github.com/vixygrey/muniment/blob/main/docs/decisions/data-inventory.md), and [design-documents](https://github.com/vixygrey/muniment/blob/main/docs/decisions/design-documents.md) records set out.

## Purpose

`walk` reports missing release evidence, overdue reviews, and stale design markers, changing nothing.

## Requirements

- **WALKDOCS-1:** `walk` MUST read `docs/decisions/audited.md`, `docs/threat-model.md`, `docs/data-inventory.md`, and the design files [DESIGN-1](design-documents.md) names from each repository's default branch, through its cache.
  Test: `walk::tests::documents_are_read_from_the_default_branch`
  Why: [walk-document-reports](../decisions/walk-document-reports.md)
- **WALKDOCS-2:** `walk` MUST check release evidence only in repositories that [AUDITED-1](audited.md) makes audited.
  Test: `evidence::tests::only_audited_repositories_are_checked`
  Why: [walk-document-reports](../decisions/walk-document-reports.md)
- **WALKDOCS-3:** `walk` MUST check each release, prereleases included, that isn't a draft and whose `published_at`, as a UTC date, is on or after its repository's `audited.md` `adopted`.
  Test: `evidence::tests::releases_since_the_adopted_date_are_checked`
  Why: [walk-document-reports](../decisions/walk-document-reports.md)
- **WALKDOCS-4:** If `audited.md`'s `adopted` is missing or isn't a real calendar date written `YYYY-MM-DD`, `walk` MUST check none of that repository's releases.
  Test: `evidence::tests::releases_since_the_adopted_date_are_checked`
  Why: [walk-document-reports](../decisions/walk-document-reports.md)
- **WALKDOCS-5:** When a checked release has no asset named `SHA256SUMS` or `tend.txt`, none matching `junit*.xml`, or none matching `*.cdx.json`, each name and glob case-sensitive, `walk` MUST report each one missing, with the repository, tag, and the name or glob.
  Test: `evidence::tests::missing_assets_are_reported`
  Why: [walk-document-reports](../decisions/walk-document-reports.md)
- **WALKDOCS-6:** When a checked release has neither `matrix.md` nor `matrix.csv`, `walk` MUST report one finding naming both.
  Test: `evidence::tests::missing_assets_are_reported`
  Why: [walk-document-reports](../decisions/walk-document-reports.md)
- **WALKDOCS-7:** When the repository's attestation store holds no attestation for the digest of a checked release's asset with predicate type exactly `https://slsa.dev/provenance/v1`, or none with exactly `https://cyclonedx.org/bom`, `walk` MUST report the asset once for each type missing, skipping the evidence files WALKDOCS-5 and WALKDOCS-6 name.
  Test: `evidence::tests::assets_without_attestations_are_reported`
  Why: [walk-document-reports](../decisions/walk-document-reports.md)
- **WALKDOCS-8:** If GitHub gives an asset WALKDOCS-7 checks no digest, `walk` MUST report it as lacking both attestations.
  Test: `evidence::tests::assets_without_attestations_are_reported`
  Why: [walk-document-reports](../decisions/walk-document-reports.md)
- **WALKDOCS-9:** If GitHub doesn't answer a request these checks make, `walk` MUST treat the repository as one it can't read, as [WALK-4](walk.md) sets out.
  Test: `evidence::tests::a_failed_lookup_is_an_error_not_a_finding`
  Why: [walk-document-reports](../decisions/walk-document-reports.md)
- **WALKDOCS-10:** When the frontmatter `reviewed` date of `docs/threat-model.md` or `docs/data-inventory.md` is more than 12 months before the walk's UTC date, `walk` MUST report the document with the repository and that date.
  Example: on 2026-12-22, `reviewed: 2025-12-21` is reported, and `reviewed: 2025-12-22` isn't; `reviewed: 2024-02-29` is reported from 2025-03-01
  Test: `reviews::tests::reviews_older_than_12_months_are_reported`
  Why: [walk-document-reports](../decisions/walk-document-reports.md)
- **WALKDOCS-11:** When a threat's Countered by cell reads `Accepted: <reason>; by <who>; review by YYYY-MM-DD`, as [THREATS](threat-models.md) sets out, with a date before the walk's UTC date, `walk` MUST report the threat with its ID and that date.
  Test: `reviews::tests::accepted_threats_past_review_are_reported`
  Why: [walk-document-reports](../decisions/walk-document-reports.md)
- **WALKDOCS-12:** When a design file's `> **Target design, not built:**` marker names, as `#N` or `owner/repo#N`, an issue that is closed, is a pull request, or GitHub answers 404 for, `walk` MUST report the marker with the repository, file, line, and issue.
  Test: `markers::tests::markers_for_closed_or_missing_issues_are_reported`
  Why: [walk-document-reports](../decisions/walk-document-reports.md)
- **WALKDOCS-13:** If a `reviewed` or review-by date is missing or isn't a real calendar date written `YYYY-MM-DD`, `walk` MUST NOT report that document or threat.
  Test: `reviews::tests::unreadable_dates_are_left_to_tend`
  Why: [walk-document-reports](../decisions/walk-document-reports.md)
- **WALKDOCS-14:** `walk` MUST put these findings in the report fields `release_evidence`, `overdue_reviews`, and `stale_markers`, added to the version 1 schema without changing `schema_version`.
  Test: `report::tests::the_report_matches_its_schema`
  Why: [walk-document-reports](../decisions/walk-document-reports.md)
- **WALKDOCS-15:** `walk` MUST exit with the same status whether or not it finds any of these.
  Test: `evidence::tests::findings_dont_change_the_exit_status`
  Why: [walk-document-reports](../decisions/walk-document-reports.md)

## Non-goals

- Releases published before a repository's `audited.md` `adopted`.
- Checking the evidence's contents, such as whether `SHA256SUMS` lists every asset, or verifying attestations' signatures.
- Changing anything: `walk` reports.

## Related decisions

- [Walk document reports](../decisions/walk-document-reports.md)
- [The walk report](../decisions/walk-report.md)
- [Reading repositories](../decisions/reading-repositories.md)

## History

- 2026-12-21: first recorded (#100).
- 2026-12-22: WALKDOCS-3 and WALKDOCS-4 read `adopted` in place of `date`, because Muniment's audited-profile moved the day evidence starts there (#121); [the old text](https://github.com/vixygrey/hedgewitch/blob/fa718ec9d7c0e9e137de595510e9f1e2dc5f02a3/docs/requirements/walk-documents.md).
- 2026-12-22: requirements link the record that explains them, and four say exactly what the code checks, because Muniment's requirement-areas and requirement-metadata ask for both and a cold read found them unclear (#127); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/walk-documents.md).
