---
status: accepted
area: tend
scope: repo
---

# Audited profile checks

tend treats a repository as audited while its `audited.md` is accepted, failing there the documents and checks Muniment's audited profile lists, and `tend --adopt audited` drafts what is missing, rather than holding every repository to them.
Audited repositories prove what they claim, and the rest only warn.
The cost is two shapes of repository in every check.

## Decision

- Audited means `docs/decisions/audited.md` has `status: accepted` and `scope: repo`, as Muniment's [audited-profile](https://github.com/vixygrey/muniment/blob/main/docs/decisions/audited-profile.md) sets out; its `sources` are the default for areas, and its `adopted` is required.
- Audited repositories need a threat model, a data inventory, `AI-DECLARATION.md`, and `## AI assistance` directly after `## Verification` in the pull request template.
- There, requirement-metadata findings fail at once; elsewhere they warn in every release.
- Threat-model findings fail there too, and elsewhere from v0.6.0 (Muniment's [threat-model](https://github.com/vixygrey/muniment/blob/main/docs/decisions/threat-model.md)).
- `--adopt audited` drafts the missing documents with `--migrate`'s placeholders, which fail until a person finishes them, and lists the steps it can't take; its `audited.md` is proposed, so the profile starts when a person accepts it.
- It commits nothing and overwrites nothing; [audited](../requirements/audited.md) and [adopt](../requirements/adopt.md) have the rules.

## Options considered

- **Profile from the audited record, drafts by `--adopt` (chosen):** one switch, and the documents start written.
- **Every repository held to the profile:** cost where no auditor looks.
- **A flag in CI:** CI and the record could disagree.

## Consequences

- No warn-first release for audited failures: opting in is the warning.
- Each repository otherwise works out by hand what it lacks.
- The data inventory's own checks wait for their own petition.

## History

- 2026-12-21: first recorded (#99).
- 2026-12-22: `adopted` is required, because Muniment's audited-profile dates the evidence there (#121); [the old text](https://github.com/vixygrey/hedgewitch/blob/fa718ec9d7c0e9e137de595510e9f1e2dc5f02a3/docs/decisions/audited-profile-checks.md).
- 2026-12-25: threat-model findings fail outside the profile from v0.6.0, because Muniment's audited-profile now has them fail with or without it (#142); [the old text](https://github.com/vixygrey/hedgewitch/blob/5705966be19afe39f4d010b7019aa8952e240ace/docs/decisions/audited-profile-checks.md).
