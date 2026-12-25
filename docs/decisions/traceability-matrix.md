---
status: accepted
area: tend
scope: repo
---

# Traceability matrix

`tend --matrix` prints every requirement as one row of a traceability matrix, in Markdown or CSV, from the specs `tend` already reads, rather than a matrix kept by hand.
The table auditors ask for stays in step with the specs.
The cost is an output format to keep stable.

## Decision

- `--matrix` runs every check, prints the matrix on standard output whatever they find, and exits as `tend` would.
- `--format md`, the default, prints a Markdown table, with `|` in a cell escaped as `\|`; `--format csv` prints RFC 4180 CSV, with CRLF line endings, quoting only fields that need it.
- The header labels are `ID`, `Spec`, `Type`, `Source`, `Rationale`, `Method`, and `Tests or check`.
- Type and source fall back to the spec's; rationale is each linked record's repository-relative path, or URL elsewhere; method is `test` given a `Test:` line, else the `Check:` line's first run of letters, lowercased; then the test names, without backticks, or the check's text.
- Lists join with `, `, and a missing value is empty.
- Rows sort by spec name, byte by byte, then by ID number.

## Options considered

- **Printed by `tend` (chosen):** generated from the specs, so never out of step.
- **A matrix kept by hand:** a second document that drifts.
- **JSON only:** auditors open tables, not JSON.

## Consequences

- The columns are a format others read: changing them changes this record.
- Muniment's release-evidence attaches the matrix to each audited release.

## History

- 2026-12-21: first recorded (#98).
- 2026-12-25: the second header label is `Spec`, not `Area`, because Muniment's specs record renames requirement areas to specs (#144); [the old text](https://github.com/vixygrey/hedgewitch/blob/9c056c4bf60acb7928d8d8bc3f3b5911aebdeb9c/docs/decisions/traceability-matrix.md).
