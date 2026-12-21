---
status: accepted
date: 2026-12-18
area: tend
scope: repo
---

# Requirement area checks

tend checks an anchored requirement area against the test list the repository's own listing command prints, and against git's diff from a base commit, rather than finding tests in source files. Any language works, and git decides which paths a change touches. The cost is two more inputs that CI must pass.

## Decision

- `--tests <FILE>`, or `-` for stdin, takes the listing command's output. Each line is a name as printed, less the `: test` or `: bench` Rust's test harness adds.
- Every `Test:` name in an anchored area must be in the list. Without a list, an anchored area that names tests fails, saying to pass one.
- A repository's own vague words are the non-blank lines of `docs/requirements/vague-words.txt`.
- `--base <REV>` runs `git diff --name-only --no-renames <base>...HEAD` with the area's `paths` as glob pathspecs; a change listing any file fails unless it also changes the area.

## Options considered

- **The listing command's output, and git's diff (chosen):** one rule for every language, matched as git matches paths.
- **Finding test functions in source files:** no input needed, but a parser for each language and test framework.
- **Matching `paths` with a glob library:** no git, but a new dependency that could disagree with it.

## Consequences

- CI runs the listing command after the tests, and fetches the base commit.
- An empty list, from a listing command that failed unnoticed, fails every `Test:`: CI pipes it with `pipefail`.
- A pure refactor of an anchored area's paths still touches the area, as Muniment asks.

## History

- 2026-12-18: first recorded (#61).
- 2026-12-21: a repository's own vague words are read from `docs/requirements/vague-words.txt`, and two lines are shortened to make room (#86); [the old text](https://github.com/vixygrey/hedgewitch/blob/4ccd86f3e3b67b4cc89ddb1e031ad5ca38d2ce81/docs/decisions/requirement-area-checks.md).
