---
spec: history
type: functional
sources: [Muniment]
paths: [src/history.rs]
anchored: false
---

# History

Requirements for `tend --history`, which gathers the Spec changes section of release notes, as Muniment's [releases](https://github.com/vixygrey/muniment/blob/main/docs/decisions/releases.md) record sets out.

## Purpose

`tend --history` prints the History items added since the last release, for a release's notes.

## Requirements

- **HISTORY-1:** When `--history` is given without `--since`, `tend` MUST take as the base the nearest tag matching `v[0-9]*`, by commits, that is reachable from `HEAD`'s first parent.
  Example: with `HEAD` tagged `v0.4.0`, the base is the tag before it, such as `v0.3.0`
  Test: `history::tests::the_base_is_the_previous_release_tag`
  Why: [spec-history](../decisions/spec-history.md)
- **HISTORY-2:** If no such tag exists, or `HEAD` has no parent, `tend` MUST compare with an empty base, in which no file exists.
  Test: `history::tests::a_first_release_prints_every_item`
  Why: [spec-history](../decisions/spec-history.md)
- **HISTORY-3:** When `--since <REF>` is given, `tend` MUST take the commit `<REF>` names as the base.
  Test: `history::tests::since_names_the_base`
  Why: [spec-history](../decisions/spec-history.md)
- **HISTORY-4:** If git can't resolve the base to a commit, or fails reading either side, `tend` MUST print nothing to stdout and exit 3.
  Test: `history::tests::a_base_git_cant_read_exits_3`
  Why: [spec-history](../decisions/spec-history.md)
- **HISTORY-5:** If `--history` comes with `--index`, `--migrate`, `--matrix`, `--tests`, or `--base`, or `--since` comes without `--history`, `tend` MUST print a usage error and exit 2.
  Test: `tend_history_refuses_other_modes`
  Why: [spec-history](../decisions/spec-history.md)
- **HISTORY-6:** `tend` MUST compare, as committed at `HEAD` and at the base and never from the working tree, each `docs/decisions/*.md` and `docs/specs/*.md` other than `README.md` and `_template.md`, and `docs/threat-model.md`.
  Test: `history::tests::records_areas_and_the_threat_model_are_read`
  Why: [spec-history](../decisions/spec-history.md)
- **HISTORY-7:** When git's rename detection, at its default similarity, pairs a file at `HEAD` with another path at the base, `tend` MUST compare the file with the base's file at that path.
  Test: `history::tests::a_renamed_file_keeps_its_history`
  Why: [spec-history](../decisions/spec-history.md)
- **HISTORY-8:** `tend` MUST read a file's History items as the top-level items of the list under its `## History` heading, without their markers, trimmed, and with every run of whitespace read as one space; a missing file or section has none.
  Test: `history::tests::history_items_are_read_as_written`
  Why: [spec-history](../decisions/spec-history.md)
- **HISTORY-9:** When an item appears more times in a file's History at `HEAD` than at the base, `tend` MUST print it once for each extra time, at the places of its last appearances.
  Test: `history::tests::only_gained_items_are_printed`
  Why: [spec-history](../decisions/spec-history.md)
- **HISTORY-10:** `tend` MUST print the line `Spec changes:` and a blank line, then the line `- <path>: <item>` for each printed item, `<path>` being the file's path at `HEAD`, every line ending in a newline.
  Example: `- docs/decisions/tend.md: 2026-12-21: first recorded (#61)`
  Test: `history::tests::the_output_is_markdown_for_release_notes`
  Why: [spec-history](../decisions/spec-history.md)
- **HISTORY-11:** `tend` MUST print records' items first, then specs', then the threat model's, each group sorted by path in byte order and each file's items in its order.
  Test: `history::tests::the_output_is_markdown_for_release_notes`
  Why: [spec-history](../decisions/spec-history.md)
- **HISTORY-12:** If no item is printed, `tend` MUST print only the line `Spec changes: none.` and a newline.
  Test: `history::tests::no_gained_items_says_none`
  Why: [spec-history](../decisions/spec-history.md)
- **HISTORY-13:** When `--history` is given, `tend` MUST run no other check and print nothing besides its output.
  Test: `tend_history_prints_only_the_spec_changes`
  Why: [spec-history](../decisions/spec-history.md)
- **HISTORY-14:** When `--history` is given, `tend` MUST change no file.
  Test: `tend_history_prints_only_the_spec_changes`
  Why: [spec-history](../decisions/spec-history.md)
- **HISTORY-15:** When `--history` has printed its output, `tend` MUST exit 0.
  Test: `tend_history_prints_only_the_spec_changes`
  Why: [spec-history](../decisions/spec-history.md)
- **HISTORY-16:** When a file at `HEAD` has no file at its path at the base and HISTORY-7 pairs it with none, `tend` MUST compare it with the file of the same kind, record or spec, that the base has and `HEAD` doesn't, that HISTORY-7 pairs with no file, and whose first History item matches its own, when each is the other's only such match.
  Example: `docs/requirements/requirement-areas.md` at the base and `docs/specs/specs.md` at `HEAD`, both opening with `2026-12-18: first recorded (#61).`
  Test: `history::tests::a_rename_git_misses_pairs_by_its_first_item`
  Why: [spec-history](../decisions/spec-history.md)
- **HISTORY-17:** `tend` MUST compare items, in HISTORY-9 and HISTORY-16, with each inline link `[text](target)` read as `[text]`, and MUST print each item as `HEAD` writes it.
  Example: `rules in [walk.md](../requirements/walk.md)` at the base matches `rules in [walk.md](../specs/walk.md)` at `HEAD`
  Test: `history::tests::an_item_whose_link_target_alone_changed_is_not_gained`
  Why: [spec-history](../decisions/spec-history.md)

## Non-goals

- The release's summary, and Known issues in audited repositories: people write those.
- Making the tag or the release.

## Related decisions

- [Spec history](../decisions/spec-history.md)
- [tend](../decisions/tend.md)

## History

- 2026-12-21: first recorded (#95).
- 2026-12-22: requirements link the record that explains them, because Muniment's requirement-metadata asks for it (#130); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/history.md).
- 2026-12-25: HISTORY-16 pairs a rename git misses by its first History item, and HISTORY-17 compares items without their link targets, because v0.6.0's notes listed 14 old items that moving `docs/requirements/` had renamed or relinked (#148); [the old text](https://github.com/vixygrey/hedgewitch/blob/cfd9d19c498daa83b7d25fabc1c1629a7dfdb755/docs/specs/history.md).
