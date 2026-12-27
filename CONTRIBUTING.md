# Contributing to Hedgewitch

Thank you for helping.
This page has the rules for people and agents alike; [AGENTS.md](AGENTS.md) is the short version for agents.

## Before you start

- Read the [README](README.md), then the decision records in [docs/decisions/](docs/decisions/): they say why Hedgewitch works the way it does.
- Report security problems privately, through [private vulnerability reporting](https://github.com/vixygrey/hedgewitch/security/advisories/new), never in a public issue.

## Workflow

1. Check what the change needs, as Muniment's [approval](https://github.com/vixygrey/muniment/blob/main/docs/decisions/approval.md) record sets out:

   | Change | What it needs |
   | :--- | :--- |
   | Wording that changes no meaning, or a dependency or tool update | A pull request |
   | A fix or refactor that keeps the intended behavior | A pull request, after an issue only if it needs discussion |
   | A new or changed requirement or decision record | An issue, its text approved there, then the pull request |

   File an issue with the form that fits: **Grievance** (bug report), **Petition** (feature request), or **Writ** (planned work). It states the problem, why it matters, the acceptance criteria, and the decisions it touches; proposed record or requirement text goes in its "Proposed decision and requirement changes" field, and the maintainer approves it there.

2. Branch from the latest `main` as `<type>/<issue-number>-<short-slug>`, for example `docs/15-install-guide`, and follow [Version control](#version-control).

3. Run the checks [AGENTS.md](AGENTS.md) lists, and open a pull request from the template, keeping it rebased on `main`.

4. Once every required check passes on a branch that is up to date with `main`, the maintainer lands it with a merge commit.

A changed decision record is rewritten in place, with a dated History line that links the last commit holding the old text.

## Writing style

- **One sentence per line** in prose, so diffs stay readable.
- State targets as targets and measurements as measurements. Never present an unmeasured figure as a result.
- Put costs and limitations next to the feature they belong to. Be candid about weak spots.
- Plain, direct language. Avoid "magic", "seamless", "simply", "just", and "AI-powered".
- Every themed word has a plain meaning nearby, and the [Theme rules](AGENTS.md#theme-rules) decide where the theme may appear.

## Version control

Use `git`, and no other version control tool.

### Commands

| Step | Command |
| :--- | :--- |
| Start work from the latest `main` | `git fetch`, then `git switch -c <branch> --no-track origin/main` |
| Commit | Stage the change, then `git commit` |
| Stay current with `main` | `git fetch`, then `git rebase origin/main` |
| Fold a fix into an earlier commit | `git commit --fixup <commit>`, then `git rebase --autosquash origin/main` |
| Push the branch | `git push -u origin <branch>` |
| Push it again after a rebase | `git push --force-with-lease` |
| Find the commit that broke something | `git bisect start <bad> <good>`, then `git bisect run <test command>` |

Every commit must be signed, so set up signing once on each machine (`git config --global --edit`):

```gitconfig
[user]
    name = Your Name
    email = you@example.com  # the email GitHub verifies your signatures against
    signingkey = /path/to/your-signing-key.pub

[gpg]
    format = ssh  # or "openpgp"

[commit]
    gpgsign = true

[tag]
    gpgsign = true
```

Install the hooks once in each clone, before the first commit: `pre-commit install --hook-type pre-commit --hook-type pre-push`.
They scan staged changes before each commit, and the commits being pushed before each push, for secrets with gitleaks.
Cloning doesn't install them, and without them nothing scans on your machine.
Never skip them with `--no-verify`.

### Trunk-based development

- `main` is the trunk. It is always releasable: it builds, every test passes, and the docs are consistent.
- All work happens on short-lived branches cut from the latest `main`, merged back within a day or two.
- Name branches `<type>/<issue-number>-<short-slug>`, for example `feat/12-config-loader` or `docs/15-install-guide`.
- Rebase on `main` to stay current; never merge `main` into a branch.
- Every change lands through a pull request, without squashing, so each atomic commit reaches `main` intact.
  It lands as a merge commit of a branch that is up to date with `main`, as [Pull requests](#pull-requests) describes.
- Every commit is signed with a key on its author's GitHub account.
- Unfinished capabilities stay unwired from user-facing surfaces (not registered as commands, tools, or config keys) until they are done.

### Atomic commits

- One logical change per commit. Every commit builds, passes lint, and passes all tests on its own, so bisecting always works.
- Documents and the code that implements them go in the same commit when they change together.
- Separate refactors from behavior changes: the refactor commit first, then the change.
- Fold fixes into the commit they belong to before opening a pull request, so no `wip` or `address review` commits reach `main`.
- Never commit secrets, credentials, or generated build output.

### Conventional Commits

Follow [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/):

```text
<type>(<optional scope>): <imperative summary, lowercase, no period>

<body: what changed and why, wrapped at 72 columns>

Refs: #<issue>
```

- **Types:** `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `build`, `ci`, `chore`, `revert`, and `sec` for a change made for security, such as a fix for a vulnerability or a hardening.
- **Scopes:** a package or component, or a document area such as `adr` or `docs`.
- **Refs:** leave the footer out when the change has no issue.
- **Breaking changes:** add `!` after the type or scope, and a `BREAKING CHANGE:` footer describing the migration.
- **Merge commits** keep GitHub's default message, "Merge pull request #N from <branch>", and are the one exception: changelog tools skip them, so each change is counted once, from its own commits.

### Pull requests

- **Title:** a Conventional Commit summary.
- **Body:** `Closes #N` when there is an issue; what changed and why; the decision records and requirements affected, with "None." rather than a deleted heading; how it was verified (tests, lint, manual checks); any follow-up issues opened. The pull request template has a heading for each.
- **Size:** small enough to review in one sitting.
- **Land** with GitHub's **Create a merge commit** button, the only merge method the repository allows:
  1. Rebase the branch on the current `main`, so the merge commit holds the same files CI tested.
     Never use the **Update branch** button to merge `main` into the branch.
  2. Wait for every required check to pass on the head commit.
  3. The maintainer merges it, with GitHub's default message.
     The branch's commits land unchanged, with their hashes and their authors' signatures, and GitHub signs the merge commit.
- **Why merge commits.** GitHub's "Rebase and merge" rewrites each commit and can't sign the result, and "Squash and merge" signs with GitHub's key and lands one commit in place of the atomic ones.
  A merge commit keeps both, with no bypass of the rules on `main`, so GitHub enforces every one of them.
- **The cost.** History on `main` isn't linear.
  Use `git log --first-parent` to see one line for each pull request, and `git bisect --first-parent` to find the pull request that broke something before the commit.
  The rules on `main` can't refuse merge commits, so a project with a CI workflow refuses a pull request that contains one in its `Checks` job.
