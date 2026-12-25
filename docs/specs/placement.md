---
spec: placement
type: functional
sources: [Muniment]
paths: [src/placement.rs]
anchored: false
---

# Document placement

Requirements for how `tend` finds listed documents out of place, as Muniment's [project-documents](https://github.com/vixygrey/muniment/blob/main/docs/decisions/project-documents.md) sets out.

## Purpose

`tend` warns when a listed document is under a near name elsewhere, and on a `tasks.md`.
These only ever warn: [TEND-15](tend.md)'s move to failing doesn't apply.

## Requirements

- **PLACE-1:** `tend` MUST consider only the paths `git ls-files -z` lists from the repository's root, and every directory above them.
  Test: `placement::tests::only_paths_git_lists_are_considered`
  Why: [document-placement](../decisions/document-placement.md)
- **PLACE-2:** `tend` MUST treat exactly these as the listed documents, by near name and location: `vision` at `docs/vision.md`, `overview` at `docs/overview.md`, `design` at `docs/design.md` or `docs/design/`, `format` at `docs/formats/`, `glossary` at `docs/glossary.md`, `threat-model` at `docs/threat-model.md`, `runbook` at `docs/runbooks/`, `data-inventory` at `docs/data-inventory.md`, and `ai-declaration` at `AI-DECLARATION.md`.
  Test: `placement::tests::documents_at_their_locations_pass`
  Why: [document-placement](../decisions/document-placement.md)
- **PLACE-3:** `tend` MUST read a path's near name from its last part by, in order, lowercasing ASCII letters, reading `_` and spaces as `-`, dropping the text from its last `.` unless that is its first character, and dropping one final `s`.
  Example: `specs/Threat_Models.md` has the near name `threat-model`.
  Test: `placement::tests::near_names_ignore_case_separators_extensions_and_plurals`
  Why: [document-placement](../decisions/document-placement.md)
- **PLACE-4:** If a file or directory directly in the root, `docs/`, or `specs/` has a listed document's near name but isn't byte for byte at one of its locations, `tend` MUST warn on it, naming every location.
  Example: `specs/design.md:1: warning: a design document belongs at docs/design.md or docs/design/.`
  Test: `placement::tests::listed_documents_elsewhere_are_named_where_they_belong`
  Why: [document-placement](../decisions/document-placement.md)
- **PLACE-5:** If a file directly in `docs/` is named `<name>-format.md` exactly, with `<name>` not empty, `tend` MUST warn on it, naming `docs/formats/<name>.md`.
  Test: `placement::tests::format_pages_belong_in_docs_formats`
  Why: [document-placement](../decisions/document-placement.md)
- **PLACE-6:** If a file `git ls-files` lists, at any depth, has the last part `tasks.md` exactly, `tend` MUST warn on it, saying work lives in issues and milestones.
  Test: `placement::tests::a_tasks_file_warns`
  Why: [document-placement](../decisions/document-placement.md)
- **PLACE-7:** `tend` MUST exit with the same status whether or not PLACE-4, PLACE-5, or PLACE-6 warn.
  Test: `placement::tests::placement_only_warns`
  Why: [document-placement](../decisions/document-placement.md)

## Non-goals

- Documents Muniment doesn't list, and paths under other names.
- Moving files: the repositories do that in their adoption issues.

## Related decisions

- [Document placement](../decisions/document-placement.md)
- Muniment's [project-documents](https://github.com/vixygrey/muniment/blob/main/docs/decisions/project-documents.md)

## History

- 2026-12-21: first recorded (#94).
- 2026-12-22: requirements link the record that explains them, because Muniment's requirement-metadata asks for it (#131); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/placement.md).
