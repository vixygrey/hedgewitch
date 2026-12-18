# ADR-0020: tend checks a short decision paragraph, not the one-sentence decision

**Status:** Accepted
**Date:** 2026-12-18, in UTC
**Refs:** [#66](https://github.com/vixygrey/hedgewitch/issues/66), [vixygrey/muniment#11](https://github.com/vixygrey/muniment/issues/11), amends [ADR-0018](0018-tend-decision-records.md) and [ADR-0019](0019-tend-migrate.md)

## Context

ADR-0018 has `tend` check that a record opens with one sentence in the pattern "In the context of …, facing …, we chose … over …, to …, accepting …", which Muniment's `decision-records.md` set.
Muniment replaced it on 2026-12-18 (vixygrey/muniment#11): a record now opens with a decision paragraph of at most three present-tense sentences and 60 words, giving the choice, the alternative, why, and the cost, with no person as its subject.
`tend` failed all 13 of Muniment's records in the new form.

## Decision

- **The decision paragraph** is the paragraph right after the title. `tend` fails one with more than 3 sentences or 60 words, or that doesn't end with `.`, `!`, or `?`. It may be written one sentence per line.
- **A sentence** ends at `.`, `!`, or `?`, perhaps before a closing mark such as `)` or a backtick, at the end of the paragraph or before whitespace and a capital letter, a digit, or a mark that can start a sentence. So "e.g. the" doesn't end one.
- **Words** are counted as ADR-0018 counts them.
- `tend` doesn't judge the paragraph's wording: what it names, its tense, or its subject are for review.
- `tend --migrate` leaves the paragraph as `(to be written: the decision paragraph: …)`, and writes `_template.md` as Muniment keeps it now.
- The rest of ADR-0018 and ADR-0019 stands.

## Consequences

Records in Muniment's current format pass, and the old pattern is no longer asked for.

- Counting sentences is a heuristic: a sentence ending in an abbreviation before a capital, such as "Dr. Smith", counts as two.
- The wording rules can't be checked mechanically, so a paragraph that names no alternative passes `tend`.

## Alternatives considered

- **Keeping the sentence check:** fails every record in the estate's format.
- **Checking the wording too, such as "rather than":** the alternative can be named in any clause, so a fixed phrase would fail good paragraphs.
