---
spec: design-documents
type: functional
sources: [Muniment]
paths: [src/design.rs]
anchored: false
---

# Design documents

Requirements for how `tend` checks design documents, as Muniment's [design-documents](https://github.com/vixygrey/muniment/blob/main/docs/decisions/design-documents.md) sets out.

## Purpose

`tend` fails a design file that is too long, says nothing of its status, decisions, and specs, or marks design not built without its issue.
A design file's `areas`, for `specs`, warns until v0.7.0, then fails, as [TEND-15](tend.md) sets out.

## Requirements

- **DESIGN-1:** `tend` MUST read as design files `docs/design.md` and each `*.md` file directly in `docs/design/` but `README.md`, matched case-sensitively, and nothing in subdirectories.
  Test: `design::tests::a_design_file_in_the_format_passes`, `design::tests::a_repository_without_design_passes`
  Why: [design-document-checks](../decisions/design-document-checks.md)
- **DESIGN-2:** If `docs/design.md` exists and `docs/design/` exists, whatever it holds, `tend` MUST fail.
  Test: `design::tests::design_is_one_file_or_one_directory`
  Why: [design-document-checks](../decisions/design-document-checks.md)
- **DESIGN-3:** If a design file's first non-blank line after its frontmatter is not a `#` heading, `tend` MUST fail; that heading's text is the file's title.
  Test: `design::tests::a_design_file_opens_with_its_title`
  Why: [design-document-checks](../decisions/design-document-checks.md)
- **DESIGN-4:** If a design file has more than 2,500 words, counted as [TEND-7](tend.md) counts them but without fenced or indented code, `tend` MUST fail, saying to split it by subject.
  Example: `docs/design.md:1: the design has 2612 words; split it by subject into docs/design/<subject>.md.`
  Test: `design::tests::prose_past_2500_words_fails`, `design::tests::code_blocks_are_not_counted`
  Why: [design-document-checks](../decisions/design-document-checks.md)
- **DESIGN-5:** If a design file has no frontmatter, or its keys are not exactly `status`, `decisions`, and `specs`, or `areas` in its place as DESIGN-13 reads it, each once in any order, `tend` MUST fail.
  Test: `design::tests::the_frontmatter_holds_status_decisions_and_areas`
  Why: [design-document-checks](../decisions/design-document-checks.md)
- **DESIGN-6:** If `status` is not exactly `built`, `partly-built`, or `planned`, or `decisions` or `specs` is not a `[a, b]` list of bare names, `tend` MUST fail.
  Example: `decisions: []` passes.
  Test: `design::tests::the_frontmatter_holds_status_decisions_and_areas`
  Why: [design-document-checks](../decisions/design-document-checks.md)
- **DESIGN-7:** If a name in `decisions` holds `/` or is no file `docs/decisions/<name>.md`, or one in `specs` holds `/` or is no file `docs/specs/<name>.md`, `tend` MUST fail.
  Test: `design::tests::named_decisions_and_areas_must_exist`
  Why: [design-document-checks](../decisions/design-document-checks.md)
- **DESIGN-8:** If a line outside code starts `> **Target design, not built:**` and the rest is not a space, then `#N.` or `owner/repo#N.` with N a whole number from 1, and nothing more, `tend` MUST fail.
  Test: `design::tests::a_marker_names_an_issue`
  Why: [design-document-checks](../decisions/design-document-checks.md)
- **DESIGN-9:** If a `planned` file's first non-blank line after its title is not a marker, `tend` MUST fail.
  Test: `design::tests::planned_design_opens_with_a_marker`
  Why: [design-document-checks](../decisions/design-document-checks.md)
- **DESIGN-10:** If a `built` file has a line outside code starting `> **Target design, not built:**`, `tend` MUST fail.
  Test: `design::tests::built_design_has_no_marker`
  Why: [design-document-checks](../decisions/design-document-checks.md)
- **DESIGN-11:** If `docs/design/` holds a design file and `docs/design/README.md` doesn't hold, between `<!-- tend:design -->` and `<!-- /tend:design -->`, the table `--index` would write, `tend` MUST fail.
  Test: `design::tests::the_design_index_is_checked`
  Why: [design-document-checks](../decisions/design-document-checks.md)
- **DESIGN-12:** When `--index` runs and `docs/design/` holds a design file, `tend` MUST write the table between the markers, first creating a missing README with a `# Design` title, and missing markers at its end.
  Example: `| Design | Status |`, then rows such as `| [Sync](sync.md) | partly-built |`, sorted by title byte by byte, then by file name.
  Test: `design::tests::index_writes_the_design_table`
  Why: [design-document-checks](../decisions/design-document-checks.md)
- **DESIGN-13:** If a design file's frontmatter holds `areas` and no `specs`, `tend` MUST read `areas` as DESIGN-5 to DESIGN-7 read `specs`, and warn that it becomes `specs`, failing instead from v0.7.0.
  Test: `design::tests::an_areas_key_warns_until_v0_7_0`
  Why: [tend](../decisions/tend.md)

## Non-goals

- Requiring design documents.
- Reporting a marker whose issue is closed: `walk` does that, needing GitHub.
- Whether a design restates a record or a spec: that is review's.

## Related decisions

- [Design document checks](../decisions/design-document-checks.md)
- [tend](../decisions/tend.md)
- Muniment's [design-documents](https://github.com/vixygrey/muniment/blob/main/docs/decisions/design-documents.md)

## History

- 2026-12-21: first recorded (#91).
- 2026-12-22: requirements link the record that explains them, because Muniment's requirement-metadata asks for it (#131); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/design-documents.md).
- 2026-12-25: design frontmatter names `specs`, DESIGN-13 lets `areas` warn until v0.7.0, and DESIGN-5 accepts it in place of `specs`, because Muniment's design-documents renames it (#144); [the old text](https://github.com/vixygrey/hedgewitch/blob/9c056c4bf60acb7928d8d8bc3f3b5911aebdeb9c/docs/requirements/design-documents.md).
