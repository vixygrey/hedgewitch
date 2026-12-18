#!/usr/bin/env bash
# Runs the candidate's and the latest release's `hedgewitch tend` on each repository in
# .github/estate.txt, and fails on any problem the candidate reports that the release
# doesn't, so a new rule warns before it fails (docs/decisions/github-action.md). Takes the
# directory holding the candidate's x86-64 archive. Needs GH_TOKEN, to read the latest release.
set -euo pipefail
dist=$(realpath "$1")
work=$(mktemp -d)

mkdir "$work/candidate" "$work/release"
tar -xzf "$dist"/*.tar.gz -C "$work/candidate" --strip-components 1
tag=$(gh release view --repo "$GITHUB_REPOSITORY" --json tagName --jq .tagName)
gh release download "$tag" --repo "$GITHUB_REPOSITORY" --dir "$work" \
  --pattern "*-x86_64-unknown-linux-musl.tar.gz" --pattern SHA256SUMS
(cd "$work" && sha256sum --check --ignore-missing SHA256SUMS)
tar -xzf "$work"/*-x86_64-unknown-linux-musl.tar.gz -C "$work/release" --strip-components 1

# The problems in tend's output, as path:line, without warnings or the summary.
problems() { grep -E '^[^ ]+:[0-9]+: ' "$1" | grep -Ev '^[^ ]+:[0-9]+: warning: ' | sed -E 's/^([^ ]+:[0-9]+): .*/\1/' | sort -u || true; }

status=0
while read -r repo; do
  case "$repo" in "" | "#"*) continue ;; esac
  dir="$work/repos/$repo"
  for attempt in 1 2 3; do
    if git clone --quiet --depth 1 "https://github.com/vixygrey/$repo.git" "$dir"; then break; fi
    if [ "$attempt" = 3 ]; then
      echo "::error::couldn't clone vixygrey/$repo; check that it exists and is public, or take it off .github/estate.txt."
      exit 1
    fi
    rm -rf "$dir"
    sleep 5
  done
  set +e
  "$work/release/hedgewitch" tend "$dir" > "$work/release.txt"
  released=$?
  "$work/candidate/hedgewitch" tend "$dir" > "$work/candidate.txt"
  code=$?
  set -e
  echo "$repo: $(tail -n 1 "$work/candidate.txt")"
  if [ "$released" -gt 1 ]; then
    echo "::error::$tag's tend failed itself on vixygrey/$repo, with exit status $released, so there is nothing to compare the candidate with."
    status=1
    continue
  fi
  if [ "$code" -gt 1 ]; then
    echo "::error::the candidate's tend failed itself on vixygrey/$repo, with exit status $code."
    status=1
    continue
  fi
  new=$(comm -13 <(problems "$work/release.txt") <(problems "$work/candidate.txt"))
  if [ -n "$new" ]; then
    echo "::error::the candidate reports problems in vixygrey/$repo that $tag doesn't. A new or stricter rule warns for one release before it fails:"
    mapfile -t keys <<< "$new"
    grep -F -f <(printf '%s: \n' "${keys[@]}") "$work/candidate.txt"
    status=1
  fi
done < .github/estate.txt
exit "$status"
