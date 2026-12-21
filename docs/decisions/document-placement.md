---
status: accepted
date: 2026-12-21
area: tend
scope: repo
---

# Document placement

tend warns when a document Muniment's project-documents record lists sits under a near name in the root, `docs/`, or `specs/`, naming where it belongs, rather than searching the whole repository or failing. This moves documents to where agents and checks look. The cost is that a document under an unrelated name goes unseen.

## Decision

- A near name is the listed name with case, `_`, spaces, an extension, or a final `s` aside; [placement](../requirements/placement.md) has the rules.
- Format pages named `docs/<name>-format.md` also warn.
- A `tasks.md` anywhere warns, as Muniment's [project-documents](https://github.com/vixygrey/muniment/blob/main/docs/decisions/project-documents.md) retires it.
- These are warnings, now and from v0.5.0.

## Options considered

- **Near names in three places, warning (chosen):** catches the drift the estate has, with no false failures.
- **Every file, by its content:** guesses.
- **Failing:** a document Muniment doesn't list could be failed wrongly.

## Consequences

- Repositories move their documents in their adoption issues.
- Paths git doesn't list are left alone.
- A document Muniment adds needs a `tend` release.

## History

- 2026-12-21: first recorded (#94).
