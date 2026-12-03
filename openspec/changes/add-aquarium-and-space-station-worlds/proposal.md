# Proposal

## Why

The repo ships only two worlds (forest, kingdoms), both calm-by-design. Owner wants more
worlds and explicitly asked for one that is *more exciting*: the shipped set should span the
full drama spectrum, not just gentle drift. Themes are data-only — `theme.toml` is the
model-as-artist contract — so this grows the world catalogue without touching engine code.

## What Changes

- Add `worlds/aquarium/theme.toml`: a side-on coral reef, `interval_mins = 10`,
  `chronicle_window = 10`, aquarium-keeper chronicle voice, calm pacing (no `tick_instruction`).
- Add `worlds/space-station/theme.toml`: an orbital station interior, `interval_mins = 10`,
  `chronicle_window = 10`, flight-loop-log chronicle voice, and a `tick_instruction` that makes
  roughly one tick in three a genuine incident (owner decision 2026-12-03: the space station
  is the high-excitement world).
- Change `worlds/kingdoms/theme.toml` `interval_mins` from 30 to 10 (owner decision
  2026-12-03, made during implementation: all four worlds run at 10 minutes; 30 is too long).
- Modify the world-themes requirement "Ship two proving themes" to require four shipped themes.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `world-themes`: the shipped-themes requirement changes from two proving themes to four —
  forest, kingdoms, aquarium, space-station — with aquarium and space-station characterized
  (interval, chronicle voice, drama cadence) so they are pinned like the existing two.

## Impact

- New files: `worlds/aquarium/theme.toml`, `worlds/space-station/theme.toml` (code, committed).
- No engine changes: worlds are discovered by directory; `list`/`tick`/`show`/`play` pick them
  up unchanged. Sanitiser, fork guard, and grid rules already cover any new world.
- No new crates, no provider/wire changes. Manual provider verification only (Inceptron real
  key; Ollama optional keyless check).
- Out of scope: new engine features (drama director), palette/glyph validation logic, README
  restructuring (README does not enumerate worlds today), changes to `worlds/forest`.

## Out of scope

- `add-drama-director` engine logic — drama stays prompt wording per `worlds/AGENTS.md`.
- Any change to `worlds/forest/theme.toml` (already at `interval_mins = 10`).
