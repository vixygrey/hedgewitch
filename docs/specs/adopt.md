---
spec: adopt
type: functional
sources: [Muniment]
paths: [src/adopt.rs]
anchored: false
---

# Adopt

Requirements for `tend --adopt audited`, which drafts what a repository adopting Muniment's [audited profile](https://github.com/vixygrey/muniment/blob/main/docs/decisions/audited-profile.md) lacks.

## Purpose

`--adopt audited` drafts the profile's documents for a person to finish, the way [tend --migrate](../decisions/tend-migrate.md) drafts topic files.

## Requirements

- **ADOPT-1:** When `--adopt audited` is given, `tend` MUST write each of `docs/decisions/audited.md`, `docs/data-inventory.md`, `docs/threat-model.md`, and `AI-DECLARATION.md` that is missing, with `(to be written` in every value and section that Muniment's audited-profile, data-inventory, threat-model, or authorship-and-review record requires.
  Check: inspection of the drafts in `src/adopt.rs` against those records.
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)
- **ADOPT-2:** `--adopt audited` MUST write `audited.md` with `status: proposed`, so the profile starts only when a person accepts it, with no `date` and the frontmatter line `adopted: (to be written: the first day releases owe evidence, as YYYY-MM-DD)`.
  Test: `adopt::tests::the_audited_record_starts_proposed`
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)
- **ADOPT-3:** `--adopt audited` MUST add `type: (to be written)` as the last frontmatter key of each spec that has frontmatter but no `type`.
  Test: `adopt::tests::areas_gain_a_type`
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)
- **ADOPT-4:** `--adopt` MUST change nothing else in a file that exists.
  Test: `adopt::tests::nothing_is_overwritten`
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)
- **ADOPT-5:** `--adopt` MUST print to stdout one line per file it considered: `wrote <path>`, `changed <path>`, `left <path>: it exists`, or `left <path>: no frontmatter`.
  Test: `adopt::tests::adopt_reports_what_it_did`
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)
- **ADOPT-6:** `--adopt audited` MUST then print one line for each step it can't take: the licence check, the SBOMs, the attestations, the release evidence assets, and the grievance form's Requirements affected field.
  Test: `adopt::tests::adopt_reports_what_it_did`
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)
- **ADOPT-7:** If AUDITED-5 would fail, `--adopt audited` MUST also print a line asking for the template's `## AI assistance` section.
  Test: `adopt::tests::adopt_reports_what_it_did`
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)
- **ADOPT-8:** `--adopt` MUST run no git command that changes the index or history.
  Test: `adopt::tests::adopt_commits_nothing`
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)
- **ADOPT-9:** When it has written its drafts, `--adopt` MUST check the repository as `tend` does and exit with that status, so a run that wrote a draft exits 1.
  Test: `tend_adopt_drafts_the_audited_documents_then_checks`
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)
- **ADOPT-10:** If the profile is missing or isn't `audited`, `--adopt` MUST write nothing and exit 2.
  Test: `tend_adopt_refuses_an_unknown_profile`
  Why: [audited-profile-checks](../decisions/audited-profile-checks.md)

## Non-goals

- Editing the pull request template, the grievance form, or the release workflow: `--adopt` lists those.
- Whether the drafted documents are true: that is review's.

## Related decisions

- [Audited profile checks](../decisions/audited-profile-checks.md)
- [tend --migrate](../decisions/tend-migrate.md), whose placeholders `--adopt` follows

## History

- 2026-12-21: first recorded (#99).
- 2026-12-22: ADOPT-2 writes `adopted` and no `date`, because Muniment's record-format and audited-profile changed (#121); [the old text](https://github.com/vixygrey/hedgewitch/blob/fa718ec9d7c0e9e137de595510e9f1e2dc5f02a3/docs/requirements/adopt.md).
- 2026-12-22: requirements link the record that explains them, because Muniment's requirement-metadata asks for it (#128); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/adopt.md).
