---
area: vectors
paths: [src/vectors.rs]
anchored: false
---

# Test vectors

Requirements for how `tend` checks test vector manifests, as Muniment's [formats-and-vectors](https://github.com/vixygrey/muniment/blob/main/docs/decisions/formats-and-vectors.md) sets out.

## Purpose

`tend` fails a manifest it can't read, or one naming a vector file that isn't there.
Each failure here warns until v0.5.0, then fails, as [TEND-15](tend.md) sets out; VECTORS-9 only ever warns.

## Requirements

- **VECTORS-1:** When `docs/formats/vectors/` exists, `tend` MUST check each `manifest.json` directly in a directory directly under it, as VECTORS-2 to VECTORS-10 set out.
  Test: `vectors::tests::a_manifest_in_the_format_passes`, `vectors::tests::a_repository_without_vectors_passes`
- **VECTORS-2:** If a directory directly under `docs/formats/vectors/`, its name not starting with `.`, holds no `manifest.json`, `tend` MUST fail.
  Test: `vectors::tests::a_vector_directory_needs_a_manifest`
- **VECTORS-3:** If a manifest isn't UTF-8 JSON, as RFC 8259 defines it, holding an object whose `vectors` is a non-empty array of objects, `tend` MUST fail, naming the manifest.
  Test: `vectors::tests::a_manifest_is_an_object_listing_vectors`
- **VECTORS-4:** `tend` MUST name an entry in a problem by its `name`, or by its position from 1 when `name` is not a string.
  Test: `vectors::tests::problems_name_the_entry`
- **VECTORS-5:** If an entry's `name`, `file`, or `expected` isn't a string holding a non-space character, or `expected` isn't exactly `valid` or `refused`, `tend` MUST fail.
  Example: `{"name": "truncated-header", "file": "truncated.bin", "expected": "refused", "reason": "HEADER_TRUNCATED"}` passes.
  Test: `vectors::tests::each_entry_names_a_file_and_its_expected_result`
- **VECTORS-6:** If an entry's `name` equals an earlier entry's in the same manifest, compared exactly, `tend` MUST fail on the later one.
  Test: `vectors::tests::names_are_unique_in_a_manifest`
- **VECTORS-7:** If a `valid` entry's `hashes` isn't an object with a key and only non-empty strings as values, or a `refused` entry's `reason` isn't a non-empty string, `tend` MUST fail.
  Test: `vectors::tests::valid_vectors_have_hashes_and_refused_ones_a_reason`
- **VECTORS-8:** If an entry's `file` starts with `/` or `\`, has a drive prefix or a `..` part, is `manifest.json`, or names no file on disk in its manifest's directory or below, `tend` MUST fail.
  Test: `vectors::tests::each_vector_file_is_in_the_manifests_directory`
- **VECTORS-9:** If a file `git ls-files` lists in a manifest's directory or below, other than `manifest.json`, is named by no entry, `tend` MUST warn once for it.
  Test: `vectors::tests::a_file_no_entry_names_warns`
- **VECTORS-10:** `tend` MUST NOT fail or warn on keys it doesn't name, `hashes` on a `refused` entry, or `reason` on a `valid` one.
  Test: `vectors::tests::a_manifest_in_the_format_passes`

## Non-goals

- Whether a vector gives its expected result, or a hash's name or value is right: the repository's tests check that.
- Whether a requirement saying MUST refuse cites a refused vector, until a format for that citation is decided.

## Related decisions

- [Test vector checks](../decisions/vector-checks.md)
- Muniment's [formats-and-vectors](https://github.com/vixygrey/muniment/blob/main/docs/decisions/formats-and-vectors.md)
