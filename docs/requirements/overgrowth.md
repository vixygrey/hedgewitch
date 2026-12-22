---
area: overgrowth
type: functional
sources: [the maintainer]
paths: [src/overgrowth.rs, src/npm.rs, src/flake_inputs.rs]
anchored: false
---

# Overgrowth

Requirements for the overgrowth `walk` reports, in the format Muniment's [requirement-areas](https://github.com/vixygrey/muniment/blob/main/docs/decisions/requirement-areas.md) sets out.

## Purpose

Overgrowth is dependencies behind their newest release, possibly unused, or pinned long ago, in Cargo, pnpm, and npm projects and Nix flakes.

## Requirements

- **GROW-1:** `walk` MUST check every directory with a committed `Cargo.lock` and `Cargo.toml` as a Cargo project, with the workspace members `cargo metadata --no-deps` finds. A `Cargo.toml` no lockfile beside or above it covers MUST be noted, not checked.
  Test: `overgrowth::tests::each_lockfile_with_a_manifest_is_a_project`, `overgrowth::tests::manifests_without_a_lockfile_are_noted`
  Why: [cargo-overgrowth](../decisions/cargo-overgrowth.md)
- **GROW-2:** If the default branch has a `Cargo.lock`, `walk` MUST run Cargo in a temporary worktree of that branch, from the cache directory with `--manifest-path`, and otherwise MUST NOT run Cargo.
  Test: `overgrowth::tests::a_cargo_project_is_checked_in_a_temporary_checkout`
  Why: [cargo-overgrowth](../decisions/cargo-overgrowth.md)
- **GROW-3:** `walk` MUST report each direct registry dependency that `cargo update --dry-run --verbose` would update, or reports behind the newest release, as one finding giving its current, newest compatible, and newest versions; indirect updates MUST be counted in a note.
  Test: `overgrowth::tests::cargo_update_lines_are_read`
  Why: [cargo-overgrowth](../decisions/cargo-overgrowth.md)
- **GROW-4:** When `--build` isn't given and a direct dependency's name as Rust writes it, hyphens as underscores, appears as a whole word in none of its package's `.rs` files, nested packages' aside, `walk` MUST report it possibly unused, with method `static_scan`.
  Test: `overgrowth::tests::names_are_matched_as_whole_words`, `overgrowth::tests::unused_dependencies_are_found_in_each_package`
  Why: [cargo-overgrowth](../decisions/cargo-overgrowth.md)
- **GROW-5:** `walk --build` MUST run `cargo check --workspace --all-targets --locked --message-format=json` from the cache directory, with `unused_crate_dependencies` on through `CARGO_ENCODED_RUSTFLAGS`, keeping output in the cache's `targets/<owner>/<repo>`.
  Check: inspection of `src/overgrowth.rs`.
  Why: [cargo-overgrowth](../decisions/cargo-overgrowth.md)
- **GROW-6:** When `--build` is given, `walk` MUST count a crate unused where Cargo's `unused_dependencies` lint names it, or where every unit that receives it reports it through rustc; walk reads both.
  Test: `overgrowth::tests::cargos_own_lint_is_read_from_its_warnings`, `overgrowth::tests::rustcs_reports_count_a_crate_unused_only_where_every_unit_that_receives_it_agrees`
  Why: [cargo-overgrowth](../decisions/cargo-overgrowth.md)
- **GROW-7:** If a project doesn't compile under `--build`, `walk` MUST report an error for its repository, keeping the static scan's findings with method `static_scan`.
  Check: inspection of `src/overgrowth.rs`.
  Why: [cargo-overgrowth](../decisions/cargo-overgrowth.md)
- **GROW-8:** `walk` MUST check every directory with a committed `package.json` and a `pnpm-lock.yaml`, `package-lock.json`, or `npm-shrinkwrap.json` beside it, with pnpm's workspace members; any other `package.json` MUST be noted.
  Test: `npm::tests::each_lockfile_with_a_manifest_is_a_project`, `npm::tests::manifests_no_lockfile_covers_are_noted`
  Why: [javascript-overgrowth](../decisions/javascript-overgrowth.md)
- **GROW-9:** `walk` MUST take locked versions from `pnpm list --lockfile-only` or `npm ls --package-lock-only` in a temporary worktree like GROW-2's, run from the cache directory, ignoring `.pnpmfile.cjs` and with `manage-package-manager-versions` off.
  Test: `npm::tests::a_pnpm_project_is_checked_in_a_temporary_checkout`, `npm::tests::listings_are_read`
  Why: [javascript-overgrowth](../decisions/javascript-overgrowth.md)
- **GROW-10:** `walk` MUST ask `npm view` for each direct registry dependency's newest `version` and its `bin` commands, up to 8 at a time, and MUST report one behind with both versions, and note one the registry answers E404 for.
  Test: `npm::tests::registry_answers_are_read_with_their_commands`, `npm::tests::versions_order_as_semver_does`
  Why: [javascript-overgrowth](../decisions/javascript-overgrowth.md)
- **GROW-11:** When a JavaScript dependency is named in none of its project's files or file names, other than its manifest's dependency lists and lockfiles, `walk` MUST report it possibly unused, with method `name_scan`; `@types/x` is used when `x` appears, and any package when one of its commands does.
  Test: `npm::tests::names_count_wherever_they_appear`
  Why: [javascript-overgrowth](../decisions/javascript-overgrowth.md)
- **GROW-12:** The findings of all three package managers MUST share the `outdated` and `possibly_unused` kinds, with `ecosystem` `cargo` for Cargo, or `npm` for pnpm and npm.
  Test: `report::tests::the_report_matches_its_schema`
  Why: [walk-report](../decisions/walk-report.md)
- **GROW-13:** If `cargo`, `pnpm`, or `npm` can't be run, `walk` MUST report an error for each repository that needs it, and MUST go on with the walk.
  Check: inspection of `src/overgrowth.rs` and `src/npm.rs`.
  Why: [cargo-overgrowth](../decisions/cargo-overgrowth.md), [javascript-overgrowth](../decisions/javascript-overgrowth.md)
- **GROW-14:** `walk` MUST read every committed `flake.lock` without Nix, note each `flake.nix` with no `flake.lock` beside it, and judge only direct inputs: an input that follows another isn't judged, nor one without `lastModified`.
  Test: `flake_inputs::tests::direct_inputs_with_times_are_read`
  Why: [stale-flake-inputs](../decisions/stale-flake-inputs.md)
- **GROW-15:** When an input's `lastModified` is more than `stale-input-days` times 86,400 seconds before the walk starts, `walk` MUST report it as stale, giving its name, source, revision, date, and age in whole days. The `stale-input-days` setting MUST be a whole number from 1 to 3,650, 90 by default, and the report's `settings` states it.
  Test: `flake_inputs::tests::inputs_older_than_the_limit_are_stale`, `grounds::tests::overgrowth_settings_are_read_and_checked`
  Why: [stale-flake-inputs](../decisions/stale-flake-inputs.md)

## Non-goals

- Updating anything: Dependabot and the maintainer do that.
- Running a repository's code without `--build`.

## Related decisions

- [Cargo overgrowth](../decisions/cargo-overgrowth.md)
- [JavaScript overgrowth](../decisions/javascript-overgrowth.md)
- [Stale flake inputs](../decisions/stale-flake-inputs.md)
- [The walk report](../decisions/walk-report.md)

## History

- 2026-12-18: first recorded, from the numbered ADRs (#65).
- 2026-12-22: requirements open in an EARS form, link the record that explains them, and say exactly what the code does, because Muniment's requirement-areas and requirement-metadata ask for both and a cold read found them unclear (#127); [the old text](https://github.com/vixygrey/hedgewitch/blob/bd214d360c9efea9b46a8c978c3caff158b8320a/docs/requirements/overgrowth.md).
