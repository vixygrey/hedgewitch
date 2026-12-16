# Contributing to Hedgewitch

Thank you for helping.
This page is the short version for people; [AGENTS.md](AGENTS.md) has the full rules, which apply to people and agents alike.

## Before you start

- Read the [README](README.md), then the decision records in [docs/decisions/](docs/decisions/): they say why Hedgewitch works the way it does.
- Every change starts with an issue. Use the form that fits: **Grievance** (bug report), **Petition** (feature request), or **Writ** (planned work).
- Report security problems privately, through [private vulnerability reporting](https://github.com/vixygrey/hedgewitch/security/advisories/new), never in a public issue.

## Making a change

1. Agree on the approach in the issue when the change involves a design choice.
2. Branch from the latest `main` as `<type>/<issue-number>-<short-slug>`, for example `docs/15-install-guide`.
3. Make atomic [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/), each signed and with a `Refs: #N` footer. AGENTS.md gives the command for each step, and the hooks to install first.
4. Run the checks AGENTS.md lists, and open a pull request that closes the issue. The pull request template has a heading for each part of the description.
5. Once every required check passes, the maintainer lands it with the `Land` workflow, which pushes your branch's commits to `main` unchanged, with your signatures.
   GitHub's merge button isn't used, because it can't keep them signed.

A change to a design decision starts with a new decision record, never an edit to an accepted one.
