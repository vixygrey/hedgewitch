---
status: accepted
date: 2026-12-18
area: tend
scope: repo
---

# tend

tend checks a repository's decision records and their links from inside its own CI, and writes the index's topic table, rather than leaving the check to Quickening or a Markdown linter plugin. Every room's records stay in the estate's format. The cost is a Markdown dependency and a rite that needs a checkout.

## Decision

- `hedgewitch tend [DIR]` checks a repository's decision records, their index, and every link into `docs/decisions/` from its Markdown, changing nothing; `--index` writes the index's topic table first.
- Records are read in Muniment's [decision-records](https://github.com/vixygrey/muniment/blob/main/docs/decisions/decision-records.md) format, which [tend.md](../requirements/tend.md) turns into checks.
- Markdown is read with `pulldown-cmark`, for line numbers; frontmatter, `key: value` lines and nothing else, is parsed by hand.
- Each problem is a line, `path:line: what is wrong`. **Exit codes:** 0 clean, 1 a rule failed, 2 wrong usage, 3 `tend` itself failed.
- Every rule fails from the first release; from the second, a new or stricter rule warns for one release first.

## Options considered

- **A Hedgewitch rite, in each repository's CI (chosen):** checks where the records are changed.
- **A Quickening subcommand:** Quickening only scaffolds, and never runs in the repositories it creates.
- **A Markdown linter plugin, such as a rumdl rule:** rumdl has no plugin interface, and the rules need the whole repository.

## Consequences

- `tend` is the one rite that runs inside a checkout, and needs git there.
- Counting sentences and words is a heuristic near the limits.
- Links in code comments aren't checked.

## History

- 2026-12-18: decided as ADR-0018; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0018-tend-decision-records.md).
- 2026-12-18: decided as ADR-0020; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0020-tend-decision-paragraph.md).
- 2026-12-18: moved to this topic file, with its detailed rules in [tend.md](../requirements/tend.md) (#65).
