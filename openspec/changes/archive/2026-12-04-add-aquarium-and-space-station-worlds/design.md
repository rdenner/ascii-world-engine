# Design

## Context

Two shipped themes exist (`worlds/forest`, `worlds/kingdoms`) and serve as the format
reference: `interval_mins`, `chronicle_window`, `system_prompt`, optional
`tick_instruction`, `genesis`, `palette` map of single ASCII chars to hex colours.
Themes are data — the engine discovers any `worlds/<name>/theme.toml`, and per
`worlds/AGENTS.md` drama is prompt wording, never engine logic. Motivation: see
proposal.md. Requirements: see the world-themes delta.

## Goals / Non-Goals

**Goals:**
- Two new `theme.toml` files that run from scratch with zero engine changes.
- A shipped set spanning the drama spectrum: serene → rare drama → frequent incidents.

**Non-Goals:**
- Engine changes of any kind (sanitiser, fork guard, display already cover new worlds).
- New crates (none; nothing to verify against crates.io — the design rule on crate versions
  is vacuously satisfied).
- Changes to existing themes or to `worlds/AGENTS.md` mechanics (only its shipped-themes
  list line gets updated).

## Decisions

1. **One combined change, one delta (owner decision 2026-12-03).** Both worlds modify the
   same "ship N themes" requirement; a single delta avoids two sequential rewrites of one
   requirement. Alternative rejected: two changes (`add-aquarium-world`,
   `add-space-station-world`) — more ceremony for no isolation benefit.

2. **Aquarium is a side-on open reef, not a tank behind glass (owner approved in plan,
   2026-12-03).** Glass framing needs reflection/seam glyphs and reads as clutter at 80×24;
   a reef cross-section (surface line top, sand floor bottom) keeps layout persistent
   tick-to-tick like forest's stream-and-tree.

3. **Space station is the high-excitement world (owner decision 2026-12-03: "more
   exciting").** `interval_mins = 10` and a `tick_instruction` biasing a
   genuine incident roughly one tick in three, with near-misses and recovery work between.
   (Written when this was the fastest world; during implementation the owner set all four
   worlds to 10 minutes, so the pace is shared and the cadence is not.)
   Chronicle voice is a flight-loop log: terse, mission-control urgency. This is the
   deliberate opposite of kingdoms' one-in-ten rare drama.

4. **`!` alert glyph on the space station, palette red.** Incidents should be visible in the
   frame, not only in the chronicle; a dedicated glyph the prompt ties to alarms gives the
   model a stable way to show state. ASCII-only rule respected.

5. **Aquarium stays calm: no `tick_instruction`.** Its identity is the quiet keeper's log;
   the drama spectrum needs a serene anchor and forest/aquarium differ enough in setting.

6. **`chronicle_window = 10` for both new themes.** Matches both shipped themes; the spec
   delta intentionally leaves it unpinned because world-memory gives a default (5) and the
   window is prompt-construction detail, not theme identity.

7. **Glyph sets stay in the established register (~10–11 ASCII glyphs, each glossed in the
   system prompt).** Aquarium: `~ . | Y o O , ^ " *` (water, sand, kelp, coral, small/large
   fish, anemone, rock, sea fan, shimmer). Space station: `# + = o * @ . ^ - " !` (wall,
   hatch, solar panel, porthole, star, crew, floor, boom, corridor, rack, alert).

## Risks / Trade-offs

- [Model ignores the glyph contract or drifts non-ASCII] → Sanitiser already strips and
  pads; genesis-tick verification in tasks catches theme wording that invites bad output.
- [One-in-three cadence makes frames chaotic, eroding layout persistence] → The system
  prompt still demands persistent layout (modules hold position); cadence is wording and can
  be tuned by a later theme change if the world degrades.
- [One-in-three is a bias, not a guarantee] → Accepted: the spec pins the instruction's
  presence and voice, not response statistics.
- [10-min interval raises API cost if run unattended] → Owner controls run duration; cost
  reporting (cost verb, usage.jsonl) already exposes spend per world.

## Migration Plan

Additive only. New worlds start empty (no `history/`, no `HEAD`) — those are gitignored
runtime data created by the first genesis tick. Rollback: delete the two world directories.
No data migration, no compatibility surface.

## Open Questions

None. Interval and cadence for the space station were confirmed by the owner on 2026-12-03
(proposed 1-in-3 at 10 min; owner accepted while raising the excitement level).
