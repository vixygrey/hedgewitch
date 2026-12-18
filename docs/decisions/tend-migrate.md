---
status: accepted
date: 2026-12-18
area: tend
scope: repo
---

# tend --migrate

tend --migrate drafts topic files from numbered records, leaving placeholders that fail tend until a person finishes them, rather than only writing a Former numbers table or converting everything automatically. The tool does the mechanical work, and a person writes each decision. The cost is the manual work of merging and cutting.

## Decision

- `hedgewitch tend --migrate [DIR]` drafts a topic file for each numbered record still in force, writes a new index with a Former numbers table, points relative links at the topics, deletes the numbered records, and then checks. It commits nothing.
- It refuses before changing anything when the records are uncommitted, `origin` isn't on GitHub, a draft would overwrite a file, or a successor is missing.
- What only a person can write is left as a marked placeholder, which `tend` fails.
- [tend.md](../requirements/tend.md) has what each draft holds.

## Options considered

- **Drafts a person finishes (chosen):** the tool does the mechanical work, and a person writes each decision.
- **A Former numbers table only:** safe, but leaves every topic file to write by hand.
- **Fully automatic topic files:** a tool can't write the decision or choose what belongs together.

## Consequences

- Merging records into one topic, and cutting them to the limits, stays with a person.
- Citations such as "ADR-0003" in prose and code comments aren't rewritten; the Former numbers table maps them.

## History

- 2026-12-18: decided as ADR-0019; [its last text](https://github.com/vixygrey/hedgewitch/blob/032ce3c1e27df505a7783d92e65225719fd613bb/docs/decisions/0019-tend-migrate.md).
- 2026-12-18: ADR-0020 changed its placeholder to the decision paragraph.
- 2026-12-18: moved to this topic file, with its detailed rules in [tend.md](../requirements/tend.md) (#65).
