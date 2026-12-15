<!-- markdownlint-disable MD033 MD041 -->
<!-- MD033 and MD041 are off: the masthead and title are centered with HTML, which Markdown can't do, so the file starts with a <div>, not a heading. -->
<div align="center">

<!-- masthead: painted by Gildframe once it can hold a brush -->
<!-- <img src=".assets/masthead.svg" alt="Hedgewitch — the grounds" width="100%" /> -->

# 🌿 Hedgewitch

**Tend what grows. Prune what's dead. Press what mattered.**

*The grounds of the estate.*

</div>

---

Every estate has a hedgewitch. She walks the grounds at dusk, notices what has gone to seed, cuts back what is choking the rest, and presses the blooms worth keeping between the pages of a heavy book.

Hedgewitch does the same for a garden of repositories. It walks every repo you own, tells you what has withered — stale dependencies, leftovers from old experiments, descriptions that have drifted from the house style — and offers to cut it back. When a project's season is over, it **presses** it: a final release, a pinned version, an honest note about why it was kept, and an archive that reads as a choice, not an abandonment.

> **Status: seedling.** Nothing here runs yet. This README is the planting plan; the issues are the beds.

## The three rites

### `hedgewitch walk` — survey the grounds

Walks every repository listed in your `grounds.kdl` and reports, without touching anything:

- **Overgrowth** — outdated dependencies, and dependencies nothing uses anymore
- **Leavings** — debris from past work: agent scratch folders (`.agent/`, stray plans and logs), orphaned scripts, dead CI jobs
- **Drift** — repo descriptions whose glyph or voice has wandered, missing mastheads, a `BRAND.md` the art no longer matches
- **Slow roots** — CI jobs that take far longer than their siblings
- **Bare soil** — missing licence, README, or security policy

The report is plain text in the terminal, or JSON with `--json` for agents and scripts.

### `hedgewitch prune` — cut it back

Turns a walk's findings into changes. Pruning is **dry-run by default** and never pushes to your default branch: every cut lands as a branch (or a jj change) and a pull request for you to review.

```sh
hedgewitch prune malefica-mcp --only leavings      # show what would go
hedgewitch prune malefica-mcp --only leavings --cut # open the PR
```

### `hedgewitch press` — keep it, deliberately

Retiring a project is not the same as abandoning it. `press` does the whole ceremony:

1. Tags and publishes a final release at the version you choose
2. Adds a **Pressed** note to the top of the README: when, at which version, and why
3. Points readers to whatever grew in its place
4. Archives the repository

```sh
hedgewitch press truenorth-mcp --at 2.0.1 --successor malefica-mcp
```

Archiving is the one step that changes how a repo appears to the world, so `press` always shows the full plan and asks before it acts.

## The grounds file

Hedgewitch is configured in [KDL](https://kdl.dev):

```kdl
grounds owner="vixygrey" {
    repo "malefica-mcp"   glyph="⚖️"
    repo "hexward-mcp"    glyph="🔮"
    repo "briarcrypt"
    repo "wychhollow"     glyph="🍄"
    repo "hallow"         glyph="🕯️"
}

leavings {
    path ".agent/"
    path "PLAN*.md"
}

drift {
    brand "vixygrey/vixygrey/.assets/BRAND.md"
    masthead ".assets/{repo}-masthead.png"
}
```

## What it will and won't do

- **Reads widely, writes narrowly.** Walking needs read access. Pruning and pressing need write access only to the repos you name.
- **Never pushes to your default branch.** Every change is a pull request.
- **Never archives without asking.**
- **Git and Jujutsu** both work as first-class citizens.
- **Uses your existing GitHub credentials**, from the `gh` CLI or `GITHUB_TOKEN`, with the smallest scopes that work. It stores no tokens itself.

## Permissions

Hedgewitch reaches GitHub only through the [`gh` CLI](https://cli.github.com), so it uses whatever `gh` is logged in as (`gh auth login`), or the token in `GH_TOKEN` or `GITHUB_TOKEN`, and never reads, stores, or logs a token itself.
Its clones authenticate through `gh` too, and live in `$XDG_CACHE_HOME/hedgewitch` or `~/.cache/hedgewitch` (or `HEDGEWITCH_CACHE`); the cache is safe to delete.

What each rite needs, on the repositories in your grounds file:

| Rite | Fine-grained token permissions | Classic token scopes |
| --- | --- | --- |
| `walk` | Metadata: read; Contents: read; Actions: read (CI timings); Administration: read (whether private vulnerability reporting is on) | `repo`, or `public_repo` if every repository is public |
| `prune` | `walk`'s, plus Contents: write; Pull requests: write; Issues: write; Workflows: write (to remove dead CI jobs) | `repo` and `workflow` |
| `press` | `prune`'s, plus Administration: write (to archive) | `repo` |

The token `gh auth login` creates has the `repo` and `workflow` scopes, which covers all three.
A missing or under-scoped token stops Hedgewitch with an error saying which, and pointing here.

## Planting

Not yet published. When it is:

- macOS (Apple silicon) and static Linux (x86-64, arm64) binaries on each release
- Homebrew
- `cargo install hedgewitch`

No curl-pipe-to-shell installer.

## Contributing

Start with [CONTRIBUTING.md](CONTRIBUTING.md).
[AGENTS.md](AGENTS.md) has the full rules and the checks, and the decision records in [docs/decisions/](docs/decisions/) say why Hedgewitch works the way it does.

## Part of the estate

Hedgewitch keeps the grounds. Elsewhere on the estate: [Gildframe](https://github.com/vixygrey/gildframe) 🖼️ paints the portraits, and [Wyrdleaf](https://github.com/vixygrey/wyrdleaf) 📖 keeps the library.

## Licence

[MIT](LICENSE).
