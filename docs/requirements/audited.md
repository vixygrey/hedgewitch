---
area: audited
type: functional
sources: [Muniment]
paths: [src/audited.rs]
anchored: false
---

# Audited

Requirements for how `tend` checks repositories under Muniment's [audited profile](https://github.com/vixygrey/muniment/blob/main/docs/decisions/audited-profile.md).

## Purpose

`tend` holds audited repositories to the profile's documents and checks, and lets other repositories treat them as warnings.
AUDITED-4 to AUDITED-7 fail from v0.4.0, and AUDITED-10 from v0.4.1, since a repository opts in by accepting its record; AUDITED-2 and AUDITED-9 warn until v0.5.0, then fail, as [TEND-15](tend.md) sets out.

## Requirements

- **AUDITED-1:** When `docs/decisions/audited.md` has frontmatter `status: accepted` and `scope: repo`, `tend` MUST treat the repository as audited.
  Test: `audited::tests::an_accepted_audited_record_switches_the_profile_on`
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)
- **AUDITED-2:** `tend` MUST accept `sources` in `audited.md`'s frontmatter when it is a non-empty `[a, b]` list of names, and fail it otherwise.
  Test: `audited::tests::the_audited_record_may_name_sources`
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)
- **AUDITED-3:** While the repository is audited, `tend` MUST give each area without `sources` the audited record's, and not warn that the area lacks them.
  Test: `audited::tests::areas_default_to_the_audited_records_sources`
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)
- **AUDITED-4:** While the repository is audited, if `docs/threat-model.md`, `docs/data-inventory.md`, or `AI-DECLARATION.md` at the root is missing, `tend` MUST fail, naming it.
  Test: `audited::tests::audited_documents_must_exist`
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)
- **AUDITED-5:** While the repository is audited, if there is no pull request template, it has no `## Verification` heading, or the next level-2 heading after that isn't exactly `## AI assistance`, `tend` MUST fail.
  Test: `audited::tests::the_template_asks_about_ai_assistance`
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)
- **AUDITED-6:** `tend` MUST take as the pull request template the first of `.github/pull_request_template.md`, `pull_request_template.md`, and `docs/pull_request_template.md`, in that order, that git lists, matching names ignoring case.
  Test: `audited::tests::the_template_is_found_where_github_looks`
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)
- **AUDITED-7:** While the repository is audited, `tend` MUST fail on each finding of a [requirement-metadata](requirement-metadata.md) requirement, from v0.4.0.
  Test: `audited::tests::metadata_findings_fail_only_when_audited`
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)
- **AUDITED-8:** While the repository isn't audited, `tend` MUST warn on each finding of a [requirement-metadata](requirement-metadata.md) requirement, in every release.
  Test: `audited::tests::metadata_findings_fail_only_when_audited`
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)
- **AUDITED-9:** If any `docs/requirements/*.md` other than `README.md` and `_template.md`, `docs/threat-model.md`, `docs/data-inventory.md`, or `AI-DECLARATION.md` holds `(to be written` outside code, frontmatter included, `tend` MUST fail, as [TEND-11](tend.md) fails a record.
  Test: `audited::tests::placeholders_fail_in_every_drafted_document`
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)
- **AUDITED-10:** While the repository is audited, if `audited.md`'s `adopted` is missing or isn't a real calendar date written `YYYY-MM-DD`, `tend` MUST fail.
  Test: `audited::tests::an_audited_record_names_the_day_it_was_adopted`
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)

## Non-goals

- Templates in a `PULL_REQUEST_TEMPLATE/` directory.
- The data inventory's table checks: a petition of their own.
- Checking the release workflow, licences, or SBOMs: CI and `walk` do that.

## Related decisions

- [Audited profile checks](../decisions/audited-profile-checks.md)

## History

- 2026-12-21: first recorded (#99).
- 2026-12-22: AUDITED-10 reads `adopted`, because Muniment's audited-profile names the day evidence starts there now that records carry no `date` (#121); [the old text](https://github.com/vixygrey/hedgewitch/blob/fa718ec9d7c0e9e137de595510e9f1e2dc5f02a3/docs/requirements/audited.md).
- 2026-12-22: requirements link the record that explains them, because Muniment's requirement-metadata asks for it (#128); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/audited.md).
- 2026-12-25: AUDITED-7 and AUDITED-8 cover requirement-metadata findings only, because Muniment's audited-profile now has threat-model checks fail with or without the profile, as [threat-models](threat-models.md) sets out (#142); [the old text](https://github.com/vixygrey/hedgewitch/blob/5705966be19afe39f4d010b7019aa8952e240ace/docs/requirements/audited.md).
