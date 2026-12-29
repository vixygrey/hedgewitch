# Hedgewitch brand guide

Hedgewitch is a room in **the estate**, the shared visual theme across [vixygrey](https://github.com/vixygrey)'s repositories.
Each project has its own glyph, room, and motif.
All of them share one palette, one type system, and one voice, set in the estate's [master guide](https://github.com/vixygrey/vixygrey/blob/main/.assets/BRAND.md).

## Identity

| | |
| --- | --- |
| **Name** | Hedgewitch |
| **Room** | *the grounds* |
| **Glyph** | 🌿 |
| **Hook** | Tend what grows. Prune what's dead. Press what mattered. |

**Motif.** A briar hedge under a crescent moon, with shears resting on it and one pressed blossom.

**Why.** *To be decided: why this room and motif fit what Hedgewitch does.*

## Assets

The artwork lives in `.assets/`.
[Gildframe](https://github.com/vixygrey/gildframe) draws it with `gildframe frame --motif hedgewitch`: the sky, distant hills, ground, mist, petals and grain, with the briar hedge, crescent moon, shears and pressed blossom standing on the ground.

| File | Size | Use |
| --- | --- | --- |
| `hedgewitch-masthead.png` | 2400×600 (4:1, 2× density) | Top of the README |
| `hedgewitch-social-preview.png` | 1280×640 (2:1) | Repository settings, social preview |
| `hedgewitch-masthead.svg`, `hedgewitch-social-preview.svg` | Sources | What `frame` draws |

Redraw them, from the repository's root, with:

```sh
gildframe frame --motif hedgewitch --name Hedgewitch --room "the grounds" --tagline "Tend what grows. Prune what's dead. Press what mattered." > .assets/hedgewitch-masthead.svg
gildframe frame --motif hedgewitch --name Hedgewitch --room "the grounds" --tagline "Tend what grows. Prune what's dead. Press what mattered." --png > .assets/hedgewitch-masthead.png
gildframe frame --size social --motif hedgewitch --name Hedgewitch --room "the grounds" --tagline "Tend what grows. Prune what's dead. Press what mattered." > .assets/hedgewitch-social-preview.svg
gildframe frame --size social --motif hedgewitch --name Hedgewitch --room "the grounds" --tagline "Tend what grows. Prune what's dead. Press what mattered." --png > .assets/hedgewitch-social-preview.png
```

The palette, typography, and layout rules live only in the master guide.
Don't copy them here, so they can't drift.

## Voice

- The GitHub description starts with the glyph above, then the hook, a short gothic line, then a plain sentence saying what Hedgewitch actually is.
- Keep it dry and witty rather than edgy.
- Never let the theme hide technical facts, and follow the master guide's [Theme rules](https://github.com/vixygrey/vixygrey/blob/main/.assets/BRAND.md#theme-rules).
