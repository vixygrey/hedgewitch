# ADR-0019: tend --migrate drafts topic files from numbered records, for a person to finish

**Status:** Accepted, amended by [ADR-0020](0020-tend-decision-paragraph.md)
**Date:** 2026-12-18, in UTC
**Refs:** [#60](https://github.com/vixygrey/hedgewitch/issues/60), [ADR-0018](0018-tend-decision-records.md), Muniment's [decision-records.md](https://github.com/vixygrey/muniment/blob/main/docs/decisions/decision-records.md)

## Context

Muniment's `decision-records.md` has every repository that adopts topic files link each old ADR number to its topic.
Numbered records can't become topic files mechanically: they have no one-sentence decision, several often belong in one topic, and most run over 250 words.
Moving Quickening's 22 by hand took a day of careful editing.
The maintainer chose, in #60 on 2026-12-18, a migration that drafts and a person that finishes.

## Decision

- **`hedgewitch tend --migrate [DIR]`** reads every `docs/decisions/NNNN-*.md` still in the working tree, writes drafts and a new index, deletes the numbered records, and then checks, as `tend` does. It commits nothing.
- **It refuses** before changing anything when the numbered records differ from the last commit, when `origin` isn't on GitHub, when a draft would overwrite a file, or when a record is superseded by one that isn't there.
- **A record still in force**, accepted or proposed, becomes `<topic>.md`, named for its file without the number. Its title, status, and date move to the draft, and so do its Decision, Consequences, and Alternatives considered, below a chosen option named for the title. Context is left in the old text.
- **History** links each record's last text at the last commit: the record's own, each record it superseded, and each record that amended it, by date, then the move.
- **A superseded record** points to the topic its chain of successors ends in. A record with another status, such as Rejected, points to no topic.
- **What only a person can write**, the one-sentence decision, the area, and why the chosen option won, is left as `(to be written: …)`. `tend` fails any record holding `(to be written`, so no draft lands unfinished.
- **The index** is rewritten: the topic table's markers, and a Former numbers table linking each old number's last text to its topic. `_template.md` is written when it is missing, as Muniment keeps it.
- **Links**: every relative link in the repository's Markdown to a numbered record leads to its topic instead, or to its last text when it has none; the old template's links lead to `_template.md`.

## Consequences

One command moves a repository to topic files, and `tend` lists what is left: each placeholder, each record over 250 words or 3 options, and each link that still leads nowhere.

- Merging records into one topic, and cutting them to the limits, stays with a person.
- The old index's own text is replaced, not moved; it stays in git.
- Links in code comments, and citations such as "ADR-0003" in prose, aren't rewritten; the Former numbers table maps them.
- A repository on another forge can't migrate until links to its old texts can be written for it.

## Alternatives considered

- **Former numbers table only:** safe, but leaves every topic file to write by hand, which is where the day went.
- **Fully automatic topic files:** no work left, but a tool can't write the decision sentence or choose which records belong together.
- **Keep the numbered records beside the drafts:** easier to compare, but leaves two copies of each decision; git already keeps the old text, and every draft links it.
