---
status: accepted
date: 2026-12-18
area: build
scope: repo
---

# The GitHub Action

Hedgewitch's GitHub Action installs the release binary its pinned commit names, checked against SHA-256 checksums that commit carries, rather than building from source or trusting an attestation service. Release builds must reproduce those checksums byte for byte. The cost is a second commit in each release pull request, and a refused release if a build stops reproducing.

## Decision

- `action.yml`, at the repository's root, names a version and its x86-64 and arm64 Linux binaries' SHA-256. It downloads that release's archive, runs the binary only if it matches, and passes `tests` and `base` to `hedgewitch tend`.
- When `Cargo.toml`'s version isn't tagged yet, and when a tag is published, the release workflow fails unless the binaries it built match `action.yml`.
- `action.yml` always names `Cargo.toml`'s version.
- Each pull request runs its own and the latest release's `tend` on every repository in `.github/estate.txt`, and fails on a problem only its own reports, so a new rule warns for one release first.

## Options considered

- **Carried checksums, reproduced at release (chosen):** a pin names the exact bytes that run.
- **Verifying the release's attestation:** no checksums to carry, but every consumer needs a token, and trusts Sigstore.
- **Building from source:** nothing to verify, but every repository needs Rust and a compile.

## Consequences

- Reproducibility was measured once: two builds of v0.1.0's tree matched on both architectures.
- The Action runs only on Linux, on x86-64 or arm64.
- The estate check clones every listed repository on every pull request.

## History

- 2026-12-18: first recorded (#62).
