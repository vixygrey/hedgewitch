# Security policy

## Status and supported versions

Hedgewitch is a seedling: nothing is released yet, and no version is supported.
Once releases exist, only the latest one receives security fixes.

## Reporting a vulnerability

Report vulnerabilities privately, through GitHub's [private vulnerability reporting](https://github.com/vixygrey/hedgewitch/security/advisories/new).
Do not open a public issue, pull request, or discussion for a suspected vulnerability.

A useful report says what the problem is, which version or commit it affects, how to reproduce it, and what an attacker gains.
If an AI tool helped you find or write it up, confirm the problem yourself first and include a working reproduction.

## What to expect

Hedgewitch is maintained by one person, so these are targets, not guarantees:

- an acknowledgement within 7 days;
- a fix prepared privately, released, then published as a GitHub security advisory that credits you unless you prefer otherwise.

If you hear nothing after 7 days, follow up on the advisory.

## Scope

Hedgewitch reads every repository in a grounds file, and can open issues and pull requests, publish releases, and archive repositories with your credentials.
In scope is anything that breaks the promises it makes about that power:

- exposing a GitHub token: Hedgewitch reaches GitHub only through the `gh` CLI and never reads, stores, or logs a token;
- pushing to a default branch, or making a change anywhere without the pull request it promises;
- archiving a repository without showing the plan and asking first;
- making commits that aren't signed with your key;
- running a repository's code during a walk without `--build`, or escaping Hedgewitch's clone cache;
- a crafted repository, grounds file, or `gh` response that makes Hedgewitch act on a repository you didn't name.

Out of scope: vulnerabilities in `gh`, `git`, `jj`, or Cargo themselves, which go to their own projects; and anything that needs control of your machine or GitHub account already.

## Dependencies

Dependencies are allowed only when justified, and Dependabot keeps them current after a 7-day cooldown.
`cargo deny` is to check their licences and advisories in CI, once #1 adds it.
