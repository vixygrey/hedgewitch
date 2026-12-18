# ADR-0018: tend checks a repository's decision records in its own CI, and writes their index

**Status:** Accepted, amended by [ADR-0020](0020-tend-decision-paragraph.md)
**Date:** 2026-12-18, in UTC
**Refs:** [#58](https://github.com/vixygrey/hedgewitch/issues/58), [#59](https://github.com/vixygrey/hedgewitch/issues/59), [vixygrey/quickening#84](https://github.com/vixygrey/quickening/issues/84), Muniment's [decision-records.md](https://github.com/vixygrey/muniment/blob/main/docs/decisions/decision-records.md), [ADR-0002](0002-dependencies-and-libraries.md)

## Context

The estate's decision records are topic files in the format Muniment's `decision-records.md` sets: frontmatter, a one-sentence decision, the decision's rules, at most three options, consequences, and a dated History, in at most 250 words without History.
Nothing checks that format, and each repository keeps its index by hand.
vixygrey/quickening#84 decided that Hedgewitch checks it, in each repository's own CI, rather than Quickening, which only scaffolds.
Every rite so far reads repositories from outside, through `gh` and cached clones ([ADR-0003](0003-reading-the-estate.md)); this one runs inside a checkout.

The maintainer agreed the following in #58 on 2026-12-18: the command's name, how Markdown is read, how words are counted, the exit codes, and that warning before failing starts with the second release.
On 2026-12-18 the 13 records in Muniment and the 4 in Quickening were 139 to 250 words by that count.

## Decision

- **`hedgewitch tend [DIR]`** checks the repository at `DIR`, the current directory by default, and changes nothing. `tend --index` writes the index's topic table and then checks.
- **Every `docs/decisions/<topic>.md`** but `README.md` and `_template.md` is a record. Its name is lowercase words joined by hyphens.
- **Frontmatter** is parsed by hand: `key: value` lines between `---` lines, and nothing else. It has exactly `status` (`proposed` or `accepted`), `date` (a real `YYYY-MM-DD`), `area`, and `scope` (`repo` or `estate`).
- **The body** is read with `pulldown-cmark`, which keeps source offsets for line numbers. It is one level 1 heading; then the decision, a one-line paragraph that starts "In the context of" and names what was faced, chosen over what, and accepted; then the sections `Decision`, `Options considered`, `Consequences` and `History`, in that order and no others.
- **Options considered** has one to three items, exactly one marked `(chosen)`. **History** has at least one item, each starting `YYYY-MM-DD: `.
- **Words** are whitespace-separated tokens of the source that contain a letter or digit, without frontmatter and History, headings included. A record has at most 250.
- **Links:** every relative link in the repository's Markdown files, as git lists them, that points into `docs/decisions/` must resolve.
- **The index**, `docs/decisions/README.md`, holds the topic table between `<!-- tend:topics -->` and `<!-- /tend:topics -->`: each record's title, linked, with its area, scope and status, by file name; or, with no records, a line saying so. `tend` fails when the table isn't what `--index` would write. The rest of the index, such as a "Former numbers" table, is written by people.
- **Muniment**, the repository whose `origin` is `vixygrey/muniment` as git reports it, is the only one with `scope: estate` records. Every other index links to Muniment's decision records.
- **Output** is one line per problem, `path:line: what is wrong`, then a count. **Exit codes:** 0 clean, 1 a rule failed, 2 wrong usage, 3 `tend` itself failed, such as git missing or a file it can't read; each message says which.
- Every rule fails from the first release. From the second release on, a new or stricter rule warns for one release before it fails.

## Consequences

A record that breaks the format, an index out of date, or a link to a renamed topic fails the pull request that causes it, once the repository runs `tend` in CI (#62).

- `tend` is the first rite that runs inside a checkout, and needs git there.
- `pulldown-cmark` is a new dependency, with its own releases to follow; frontmatter stays small enough to parse by hand, so YAML features such as quoting or nesting are errors, not features.
- Counting the source counts a link's URL as one word, and its text as more; a reader counts differently from `tend`, near the limit.
- Links that code comments cite, such as `docs/decisions/templates.md` in a comment, aren't checked.
- Muniment is recognised by its remote, so a fork or a clone without `origin` is treated as any other repository.
- The table holds only what records state, so indexes lose their hand-written one-line summaries; each record's title and decision sentence carry that.
- A repository still on numbered ADRs fails every record until it moves to topic files (#60), so it runs `tend` only after moving.
- Existing indexes need the two marker lines before `--index` can write their table.

## Alternatives considered

- **A Quickening subcommand:** #84's first design, but Quickening scaffolds and never runs in the repositories it creates.
- **A full YAML parser for frontmatter:** reads more, but the format is ours and four keys need no YAML.
- **A Markdown linter plugin, such as a rumdl rule:** runs where linting already does, but rumdl has no plugin interface, and the rules need the repository, not one file.
- **The whole index generated:** nothing to hand-edit, but "Former numbers" tables are written once, by migration or by people, and don't come from the records.
