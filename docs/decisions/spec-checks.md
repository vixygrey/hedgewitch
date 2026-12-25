---
status: accepted
area: tend
scope: repo
---

# Spec checks

tend checks an anchored spec against the test list the repository's own listing command prints, and against git's diff from a base commit, rather than finding tests in source files. Any language works, and git decides which paths a change touches. The cost is two more inputs that CI must pass.

## Decision

- `--tests <FILE>`, or `-` for stdin, takes the listing command's output. Each line is a name as printed, less the `: test` or `: bench` Rust's harness adds.
- Every `Test:` name in an anchored spec must be in the list. Without a list, an anchored spec that names tests fails, saying to pass one.
- A repository's own vague words are the non-blank lines of `docs/specs/vague-words.txt`.
- `--base <REV>` runs `git diff --name-only --no-renames <base>...HEAD` with the spec's `paths` as glob pathspecs; a change listing any file fails unless it also changes the spec, or a commit carries `Spec-unchanged: <spec>, <reason>`.

## Options considered

- **The listing command's output, and git's diff (chosen):** one rule for every language, matched as git matches paths.
- **Finding test functions in source files:** no input needed, but a parser per language and framework.
- **Matching `paths` with a glob library:** no git, but a dependency that could disagree with git.

## Consequences

- CI runs the listing command after the tests, and fetches the base commit.
- An empty list, from a listing command that failed unnoticed, fails every `Test:`: CI pipes it with `pipefail`.
- A pure refactor names its spec in a `Spec-unchanged:` trailer, which `tend` prints for review.

## History

- 2026-12-18: first recorded (#61).
- 2026-12-21: a repository's own vague words are read from `docs/requirements/vague-words.txt`, and two lines are shortened to make room (#86); [the old text](https://github.com/vixygrey/hedgewitch/blob/4ccd86f3e3b67b4cc89ddb1e031ad5ca38d2ce81/docs/decisions/requirement-area-checks.md).
- 2026-12-25: renamed from requirement-area-checks, and a `Spec-unchanged:` trailer stands in for touching an anchored spec, because Muniment's specs record renames areas and adds the trailer (#144); [the old text](https://github.com/vixygrey/hedgewitch/blob/9c056c4bf60acb7928d8d8bc3f3b5911aebdeb9c/docs/decisions/requirement-area-checks.md).
