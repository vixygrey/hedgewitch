---
spec: vectors
type: functional
sources: [Muniment]
paths: [src/vectors.rs, src/requirements.rs]
anchored: false
---

# Test vectors

Requirements for how `tend` checks test vector manifests, as Muniment's [formats-and-vectors](https://github.com/vixygrey/muniment/blob/main/docs/decisions/formats-and-vectors.md) sets out.

## Purpose

`tend` fails a manifest it can't read, one naming a vector file that isn't there, a `formats` that isn't a non-empty list or names no manifest, a citation outside a format spec's refusals, and a format spec's refusal requirement and its refused vectors that don't cite each other, as Muniment's formats-and-vectors sets out.
A format spec is a spec whose frontmatter holds `formats` that VECTORS-16 doesn't fail.
Each failure here warns in versions before v0.5.0 and fails from it, as [TEND-15](tend.md) sets out; VECTORS-9 only ever warns.

## Requirements

- **VECTORS-1:** When `docs/formats/vectors/` exists, `tend` MUST check each `manifest.json` directly in a directory directly under it, as VECTORS-2 to VECTORS-10 set out.
  Test: `vectors::tests::a_manifest_in_the_format_passes`, `vectors::tests::a_repository_without_vectors_passes`
  Why: [vector-checks](../decisions/vector-checks.md)
- **VECTORS-2:** If a directory directly under `docs/formats/vectors/`, its name not starting with `.`, holds no `manifest.json`, `tend` MUST fail.
  Test: `vectors::tests::a_vector_directory_needs_a_manifest`
  Why: [vector-checks](../decisions/vector-checks.md)
- **VECTORS-3:** If a manifest isn't UTF-8 JSON, as RFC 8259 defines it, holding an object whose `vectors` is a non-empty array of objects, `tend` MUST fail, naming the manifest.
  Test: `vectors::tests::a_manifest_is_an_object_listing_vectors`
  Why: [vector-checks](../decisions/vector-checks.md)
- **VECTORS-4:** `tend` MUST name an entry in a problem by its `name`, or by its position from 1 when `name` is not a string.
  Test: `vectors::tests::problems_name_the_entry`
  Why: [vector-checks](../decisions/vector-checks.md)
- **VECTORS-5:** If an entry's `name`, `file`, or `expected` isn't a string holding a non-space character, or `expected` isn't exactly `valid` or `refused`, `tend` MUST fail.
  Example: `{"name": "truncated-header", "file": "truncated.bin", "expected": "refused", "reason": "HEADER_TRUNCATED"}` passes.
  Test: `vectors::tests::each_entry_names_a_file_and_its_expected_result`
  Why: [vector-checks](../decisions/vector-checks.md)
- **VECTORS-6:** If an entry's `name` equals an earlier entry's in the same manifest, compared exactly, `tend` MUST fail on the later one.
  Test: `vectors::tests::names_are_unique_in_a_manifest`
  Why: [vector-checks](../decisions/vector-checks.md)
- **VECTORS-7:** If a `valid` entry's `hashes` isn't an object with a key and only non-empty strings as values, or a `refused` entry's `reason` isn't a non-empty string, `tend` MUST fail.
  Test: `vectors::tests::valid_vectors_have_hashes_and_refused_ones_a_reason`
  Why: [vector-checks](../decisions/vector-checks.md)
- **VECTORS-8:** If an entry's `file` starts with `/` or `\`, has a drive prefix or a `..` part, is `manifest.json`, or names no file on disk in its manifest's directory or below, `tend` MUST fail.
  Test: `vectors::tests::each_vector_file_is_in_the_manifests_directory`
  Why: [vector-checks](../decisions/vector-checks.md)
- **VECTORS-9:** If a file `git ls-files` lists in a manifest's directory or below, other than `manifest.json`, is named by no entry, `tend` MUST warn once for it.
  Test: `vectors::tests::a_file_no_entry_names_warns`
  Why: [vector-checks](../decisions/vector-checks.md)
- **VECTORS-10:** `tend` MUST NOT fail or warn on keys it doesn't name, `hashes` on a `refused` entry, or `reason` on a `valid` one.
  Test: `vectors::tests::a_manifest_in_the_format_passes`
  Why: [vector-checks](../decisions/vector-checks.md)
- **VECTORS-11:** `tend` MUST read as a citation each line of a requirement, from its ID's list item up to the next list item or heading and outside fenced code, in any spec, that starts with `Vector:`, case-sensitive, after its indentation, taking the rest, trimmed of whitespace, as `<format>/<name>`: `<format>` up to the first `/`, and `<name>` the rest.
  Test: `vectors::tests::citations_are_read_as_written`
  Why: [vector-checks](../decisions/vector-checks.md)
- **VECTORS-12:** If a citation has no `/`, its `<format>` has no manifest VECTORS-1 checks, its `<name>` is no entry's `name` there, compared exactly, or the first such entry's `expected` isn't `refused`, `tend` MUST fail on the citation's line.
  Example: `Vector: vault-v2/truncated-header` passes when `docs/formats/vectors/vault-v2/manifest.json` has a `refused` entry named `truncated-header`.
  Test: `vectors::tests::citations_name_refused_entries`
  Why: [vector-checks](../decisions/vector-checks.md)
- **VECTORS-13:** If a requirement in a format spec, outside code spans, fenced code, and its `Test:`, `Check:`, `Example:`, `Vector:`, `Type:`, `Source:`, and `Why:` lines, holds `MUST` then whitespace then `refuse` as a whole word, case-sensitive, with none of its citations passing VECTORS-12 and VECTORS-17, `tend` MUST fail on the requirement.
  Test: `vectors::tests::a_refusal_requirement_cites_a_vector`, `vectors::tests::a_refusal_outside_a_format_spec_needs_no_vector`
  Why: [vector-checks](../decisions/vector-checks.md)
- **VECTORS-14:** If an entry's `expected` is `refused` and no citation in a format spec that passes VECTORS-12 and VECTORS-17 names it, `tend` MUST fail on its manifest, naming the entry as VECTORS-4 does.
  Test: `vectors::tests::each_refused_entry_is_cited`, `vectors::tests::a_citation_outside_a_format_spec_does_not_count`
  Why: [vector-checks](../decisions/vector-checks.md)
- **VECTORS-15:** `tend` MUST NOT count a citation as its requirement's text in AREAS-5, AREAS-6, AREAS-12, or AREAS-15; a requirement may have any number of citations.
  Test: `requirements::tests::vector_lines_are_not_requirement_text`
  Why: [vector-checks](../decisions/vector-checks.md)
- **VECTORS-16:** If a spec's frontmatter holds `formats` that isn't a non-empty `[a, b]` list, `tend` MUST fail on the spec, naming the key; and if it lists a format with no manifest VECTORS-1 checks, `tend` MUST fail on the spec, naming each such format.
  Example: `formats: [slice-v1]` passes when `docs/formats/vectors/slice-v1/manifest.json` exists; a block list or an empty value fails.
  Test: `vectors::tests::a_format_spec_lists_formats_with_manifests`
  Why: [vector-checks](../decisions/vector-checks.md)
- **VECTORS-17:** If a citation sits outside a format spec, under a requirement without `MUST refuse` as VECTORS-13 reads it, or names a `<format>` that isn't exactly an item of its spec's `formats`, `tend` MUST fail on the citation's line.
  Test: `vectors::tests::a_citation_sits_only_under_a_format_spec_refusal`
  Why: [vector-checks](../decisions/vector-checks.md)

## Non-goals

- Whether a vector gives its expected result, or a hash's name or value is right: the repository's tests check that.
- Whether a cited vector truly shows its requirement holds: review checks that.
- Refusals worded other than `MUST refuse`, such as `MUST reject`: the wording is Muniment's.
- Whether a spec that reads a format lists it in `formats`, or a format spec's `MUST refuse` is truly its reader refusing a file: review checks that.

## Related decisions

- [Test vector checks](../decisions/vector-checks.md)
- Muniment's [formats-and-vectors](https://github.com/vixygrey/muniment/blob/main/docs/decisions/formats-and-vectors.md)

## History

- 2026-12-21: first recorded (#92).
- 2026-12-22: VECTORS-11 to VECTORS-15 check that refusal requirements and refused vectors cite each other, because no format for the citation existed until vixygrey/muniment#54 (#112); [the old text](https://github.com/vixygrey/hedgewitch/blob/fa718ec9d7c0e9e137de595510e9f1e2dc5f02a3/docs/requirements/vectors.md).
- 2026-12-22: requirements link the record that explains them, and VECTORS-14 and VECTORS-15 say exactly what the code does, because Muniment's requirement-metadata asks for it and a cold read found them unclear (#131); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/vectors.md).
- 2027-01-01: VECTORS-13 and VECTORS-14 count only requirements and citations in a format spec, VECTORS-16 checks that list, and VECTORS-17 keeps citations to a format spec's refusals, because Muniment's formats-and-vectors asks only a format spec's refusals for vectors (vixygrey/muniment#85, #166); [the old text](https://github.com/vixygrey/hedgewitch/blob/23b2dc0792c9893d9704e2fd61336875f5d78023/docs/specs/vectors.md).
