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

- **GROW-1:** Every directory with a committed `Cargo.lock` and `Cargo.toml` MUST be checked as a Cargo project, with the workspace members `cargo metadata --no-deps` finds. A `Cargo.toml` no lockfile beside or above it covers MUST be noted, not checked.
  Test: `overgrowth::tests::each_lockfile_with_a_manifest_is_a_project`, `overgrowth::tests::manifests_without_a_lockfile_are_noted`
- **GROW-2:** Cargo MUST run in a temporary worktree, only when the default branch has a `Cargo.lock`, from the cache directory with `--manifest-path`.
  Test: `overgrowth::tests::a_cargo_project_is_checked_in_a_temporary_checkout`
- **GROW-3:** Each direct registry dependency that `cargo update --dry-run --verbose` would update, or reports behind the newest release, MUST be one finding giving its current, newest compatible, and newest versions; indirect updates MUST be counted in a note.
  Test: `overgrowth::tests::cargo_update_lines_are_read`
- **GROW-4:** Without `--build`, a direct dependency of any kind whose name as Rust writes it appears as a whole word in none of its package's `.rs` files, nested packages' aside, MUST be reported possibly unused, naming the method.
  Test: `overgrowth::tests::names_are_matched_as_whole_words`, `overgrowth::tests::unused_dependencies_are_found_in_each_package`
- **GROW-5:** `walk --build` MUST run `cargo check --workspace --all-targets --locked --message-format=json` from the cache directory, with `unused_crate_dependencies` on through `CARGO_ENCODED_RUSTFLAGS`, keeping output in the cache's `targets/<owner>/<repo>`.
  Check: inspection of `src/overgrowth.rs`.
- **GROW-6:** With `--build`, a crate MUST be unused where Cargo's `unused_dependencies` lint names it, or where every unit that receives it reports it through rustc; walk reads both.
  Test: `overgrowth::tests::cargos_own_lint_is_read_from_its_warnings`, `overgrowth::tests::rustcs_reports_count_a_crate_unused_only_where_every_unit_that_receives_it_agrees`
- **GROW-7:** A project that doesn't compile under `--build` MUST be an error for its repository, keeping the static scan's findings, labelled as such.
  Check: inspection of `src/overgrowth.rs`.
- **GROW-8:** Every directory with a committed `package.json` and a pnpm or npm lockfile beside it MUST be checked, with pnpm's workspace members; any other `package.json` MUST be noted.
  Test: `npm::tests::each_lockfile_with_a_manifest_is_a_project`, `npm::tests::manifests_no_lockfile_covers_are_noted`
- **GROW-9:** Locked versions MUST come from `pnpm list --lockfile-only` or `npm ls --package-lock-only` in a temporary checkout, run from the cache directory, ignoring `.pnpmfile.cjs` and with pnpm's version switching off.
  Test: `npm::tests::a_pnpm_project_is_checked_in_a_temporary_checkout`, `npm::tests::listings_are_read`
- **GROW-10:** `npm view` MUST give each direct registry dependency's newest release and commands, up to 8 at a time; one behind is reported with both versions, and one the registry lacks is noted.
  Test: `npm::tests::registry_answers_are_read_with_their_commands`, `npm::tests::versions_order_as_semver_does`
- **GROW-11:** A JavaScript dependency named in none of its project's files, other than its manifest's dependency lists and lockfiles, MUST be reported possibly unused; `@types/x` is used when `x` appears, and any package when one of its commands does.
  Test: `npm::tests::names_count_wherever_they_appear`
- **GROW-12:** Findings MUST share the `outdated` and `possibly_unused` kinds, with `ecosystem` `cargo` or `npm`.
  Test: `report::tests::the_report_matches_its_schema`
- **GROW-13:** A missing `cargo`, `pnpm`, or `npm` MUST be an error for the repositories that need it, and the walk goes on.
  Check: inspection of `src/overgrowth.rs` and `src/npm.rs`.
- **GROW-14:** Every committed `flake.lock` MUST be read without Nix, and a `flake.nix` without one noted. Only direct inputs are judged; a following input through the one it follows, and one without `lastModified` not at all.
  Test: `flake_inputs::tests::direct_inputs_with_times_are_read`
- **GROW-15:** An input MUST be stale when its `lastModified` is more than `stale-input-days`, 90 by default, before the walk, giving its name, source, revision, date, and age; the report's `settings` states the limit.
  Test: `flake_inputs::tests::inputs_older_than_the_limit_are_stale`, `grounds::tests::overgrowth_settings_are_read_and_checked`

## Non-goals

- Updating anything: Dependabot and the maintainer do that.
- Running a repository's code without `--build`.

## Related decisions

- [Cargo overgrowth](../decisions/cargo-overgrowth.md)
- [JavaScript overgrowth](../decisions/javascript-overgrowth.md)
- [Stale flake inputs](../decisions/stale-flake-inputs.md)

## History

- 2026-12-18: first recorded, from the numbered ADRs (#65).
