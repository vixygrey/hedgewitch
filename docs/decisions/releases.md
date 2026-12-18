---
status: accepted
date: 2026-12-18
area: build
scope: repo
---

# Releases

Hedgewitch releases are built by GitHub Actions from a signed tag on main, as static musl binaries for x86-64 and arm64 Linux with checksums and build provenance, rather than built and uploaded from the maintainer's machine. Anyone can check which commit and workflow made a binary. The cost is trusting GitHub's runners and Sigstore, and no macOS binaries yet.

## Decision

- Pushing a `vX.Y.Z` tag runs `.github/workflows/release.yml`. It publishes only when GitHub verifies the tag's signature, the tagged commit is on `main`, and the tag names `Cargo.toml`'s version.
- `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl` are each built natively, with `--locked`, the pinned toolchain, and build paths remapped. Each archive holds the binary, `LICENSE`, and `README.md`.
- Pull requests run the builds, publishing nothing.
- The release carries the archives, `SHA256SUMS`, and a build-provenance attestation of each archive, and takes its notes from the tag's message.
- Only the publish job can write contents or attestations; every other job only reads.
- A tag's builds must reproduce `action.yml`'s checksums ([github-action](github-action.md)).

## Options considered

- **Built in CI, with provenance (chosen):** a binary can be traced to its commit and workflow.
- **Built and uploaded by the maintainer:** no trust in GitHub's runners, but nothing to check a binary against.
- **Cross-compiling both on x86-64 with cargo-zigbuild:** one runner, but another tool to pin and trust.

## Consequences

- Two builds of v0.1.0 matched byte for byte.
- macOS binaries and Homebrew (#69), and crates.io (#70), are not published yet.
- A tag GitHub can't verify fails its release, and must be deleted and pushed again.

## History

- 2026-12-18: first recorded (#21).
- 2026-12-18: a tag's builds must reproduce `action.yml`'s checksums (#62); [the old text](https://github.com/vixygrey/hedgewitch/blob/f63198f380be2caabf052d546b795ade20f766c5/docs/decisions/releases.md).
