---
status: accepted
date: 2026-12-18
area: tend
scope: repo
---

# tend

tend checks a repository's decision records, requirement areas, and links from inside its own CI, and writes the index's topic table, rather than leaving it to Quickening or a Markdown linter plugin. Every room's records and areas keep the estate's format. The cost is a Markdown dependency and a rite that needs a checkout.

## Decision

- `hedgewitch tend [DIR]` checks decision records, their index, requirement areas, and every link into `docs/decisions/` or `docs/requirements/` from its Markdown, changing nothing; `--index` writes the index's topic table first.
- Records and areas follow Muniment's formats, which [tend.md](../requirements/tend.md) and [requirement-areas.md](../requirements/requirement-areas.md) turn into checks; anchored areas follow [requirement-area-checks](requirement-area-checks.md).
- Markdown is read with `pulldown-cmark`, for line numbers; frontmatter is parsed by hand.
- Each problem is a line, `path:line: what is wrong`; a warning adds `warning:` and fails nothing. **Exit codes:** 0 clean, 1 a rule failed, 2 wrong usage, 3 `tend` itself failed.
- Every rule fails from the first release; from the second, a new or stricter rule warns for one release first.
- Records follow Muniment's [record-format](https://github.com/vixygrey/muniment/blob/main/docs/decisions/record-format.md), as [history-line-checks](history-line-checks.md) checks.

## Options considered

- **A Hedgewitch rite, in each repository's CI (chosen):** checks where the records are changed.
- **A Quickening subcommand:** Quickening only scaffolds, and never runs in the repositories it creates.
- **A rumdl rule:** rumdl has no plugin interface, and the rules need the whole repository.

## Consequences

- `tend` is the one rite that runs inside a checkout, and needs git there.
- Counting sentences and words is a heuristic near the limits.
- Links in code comments go unchecked.

## History

- 2026-12-18: decided as ADR-0018; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0018-tend-decision-records.md).
- 2026-12-18: decided as ADR-0020; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0020-tend-decision-paragraph.md).
- 2026-12-18: moved to this topic file, with its detailed rules in [tend.md](../requirements/tend.md) (#65).
- 2026-12-18: tend checks requirement areas too, and warns where a rule says "about" (#61); [the old text](https://github.com/vixygrey/hedgewitch/blob/cdbfabdee6e25b04c2eed9230088117b1d0ddcb2/docs/decisions/tend.md).
- 2026-12-22: records follow Muniment's record-format, without `date`, because vixygrey/muniment#53 changed it (#121); [the old text](https://github.com/vixygrey/hedgewitch/blob/fa718ec9d7c0e9e137de595510e9f1e2dc5f02a3/docs/decisions/tend.md).
