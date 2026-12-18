#!/usr/bin/env bash
# Checks that action.yml installs the version Cargo.toml names, and, for a version not yet
# released or a tag being published, that the binaries this run built match the SHA-256
# action.yml carries (docs/decisions/github-action.md). Takes the directory holding each
# target's <target>.sha256. Writes released=true or false to $GITHUB_OUTPUT.
set -euo pipefail
dist=$1

field() { sed -n "s/^ *$1: \"\(.*\)\"$/\1/p" action.yml; }
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
carried=$(field HEDGEWITCH_VERSION)
if [ "$carried" != "$version" ]; then
  echo "::error file=action.yml::action.yml installs $carried, but Cargo.toml's version is $version. Set HEDGEWITCH_VERSION to \"$version\", and its checksums to the ones below."
  status=1
else
  status=0
fi

if [ "$GITHUB_EVENT_NAME" != push ] && git ls-remote --exit-code --tags origin "refs/tags/v$version" > /dev/null; then
  echo "v$version is released, and action.yml installs it; this run's build isn't compared."
  echo "released=true" >> "$GITHUB_OUTPUT"
  exit "$status"
fi
echo "released=false" >> "$GITHUB_OUTPUT"

for target in x86_64 aarch64; do
  key=HEDGEWITCH_SHA256_$(tr '[:lower:]' '[:upper:]' <<< "$target")
  built=$(cut -d ' ' -f 1 "$dist/$target-unknown-linux-musl.sha256")
  if [ "$(field "$key")" != "$built" ]; then
    echo "::error file=action.yml::v$version's $target binary has SHA-256 $built, which action.yml doesn't carry. Set $key: \"$built\". If action.yml already carried another build's value, the build isn't reproducible: find out why before releasing."
    status=1
  else
    echo "$target: $built, as action.yml carries."
  fi
done
exit "$status"
