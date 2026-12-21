---
status: accepted
date: 2026-12-21
area: tend
scope: repo
---

# Touched tests

With `--base`, tend notes each requirement citing a test the change touches, finding its name in changed lines or the lines enclosing them, rather than parsing each language or putting IDs in test names.
Each note shows which requirements a test change bears on.
The cost is that a name also used outside its test can be noted wrongly.

## Decision

- A test's short name is its `Test:` name after the last `::`.
- A changed line's enclosing lines are those above it, each indented less than every non-blank line between, as functions enclose their bodies in most languages.
- Notes are a report: they never change the exit status, and aren't counted as warnings.
- [touched-tests](../requirements/touched-tests.md) has the rules.

## Options considered

- **Names found by indentation (chosen):** one rule for every language.
- **A parser per language:** exact, but one for each language and test framework.
- **Requirement IDs in test names:** a naming rule #88 rules out.

## Consequences

- Tests no requirement cites are not reported.
- A deleted test is noted too, from the base's version of its file.
- `git diff --function-context` can't stand in for indentation: git's default function lines miss indented functions, such as Rust's tests module.

## History

- 2026-12-21: first recorded (#88).
