# world-memory Specification

## Purpose

Give the model semantic memory across ticks: a growing, model-authored registry of named
shapes so recurring structures are recognised instead of re-derived, plus a configurable
ledger of past events in the prompt. Memory is advisory — the engine never assembles the
grid, and every frame still satisfies the exact-grid contract.

## Requirements

### Requirement: Model may register named blocks

A reply MAY append a `~~~blocks` fence after the grid lines; inside it, an entry is a
non-indented `name — description` line optionally followed by indented stencil rows. The
engine SHALL enforce the size bounds (names ≤24 chars, descriptions ≤120, stencils ≤8 rows ×
24 columns) and skip malformed entries silently. Registration is optional: a reply without
the fence behaves exactly as before.

#### Scenario: New block is registered
- **WHEN** a reply whose grid sanitises cleanly carries a `~~~blocks` fence with a
  well-formed entry
- **THEN** the block is persisted to the world's lexicon with the frame number recorded

#### Scenario: Malformed entries never fail a tick
- **WHEN** a reply carries a blocks fence with malformed, oversized, or empty entries
- **WHEN** the grid itself sanitises cleanly
- **THEN** invalid entries are skipped, valid ones kept, and the tick succeeds

#### Scenario: No fence means no change
- **WHEN** a reply contains no blocks fence
- **THEN** the lexicon is untouched and sanitisation behaves exactly as before

### Requirement: Blocks fence never weakens the grid contract

The blocks fence SHALL be split from the art body before ordinary sanitisation: the chronicle
and grid extraction, truncation, padding, and the stand-still rule are unchanged, and fence
markers never leak into the grid. A stand-still tick SHALL NOT update the lexicon, and an
entry is recorded only after its frame is successfully written.

#### Scenario: Grid is exact with a blocks fence present
- **WHEN** a reply contains chronicle, grid, and a blocks fence
- **THEN** the stored frame is exactly rows × columns with no fence text, and the lexicon
  gains the fence's valid blocks

#### Scenario: Stand-still keeps the lexicon frozen
- **WHEN** a reply's grid is unusable but its blocks fence is well-formed
- **THEN** the world stands still, nothing is written, and the lexicon is untouched

### Requirement: Legend injection into prompts

Ordinary ticks SHALL include a KNOWN SHAPES section built from the world's lexicon, marking
the listed shapes as already part of the scene (to be kept, moved, or grown, not re-listed).
Genesis ticks have no legend, but a genesis reply MAY register blocks like any other. Until
the first blocks exist, ordinary prompts SHALL invite registration instead (see the
bootstrap scenario below); a reply that ignores the invitation behaves exactly as before.

#### Scenario: Legend appears once blocks exist
- **WHEN** an ordinary tick runs on a world whose lexicon has blocks
- **THEN** the request carries the KNOWN SHAPES section with each block's name, description,
  and stencil

#### Scenario: Empty lexicon invites first registration
- **WHEN** an ordinary tick runs on a world with no lexicon file
- **THEN** the request carries no KNOWN SHAPES section but does invite the model to register
  one or two recurring structures in a `~~~blocks` fence

#### Scenario: Genesis stays bare
- **WHEN** a genesis tick runs
- **THEN** the request carries neither a legend nor the registration invitation

### Requirement: Lexicon is capped, upserting runtime data

The lexicon lives at `worlds/<name>/lexicon.toml` as mutable runtime data (gitignored) —
unlike frames, it is not append-only history. Re-registering an existing name SHALL update
its description, stencil, and last-updated frame; new names are appended. When the cap of 24
blocks is exceeded, the least-recently-updated block SHALL be evicted. A corrupt lexicon file
MUST NOT freeze the world: the engine warns and continues with an empty lexicon.

#### Scenario: Re-registering a name updates it
- **WHEN** a reply registers a block whose name already exists
- **THEN** the entry's description, stencil, and last-updated frame are replaced, and the
  block count is unchanged

#### Scenario: Cap eviction
- **WHEN** a new block is registered while the lexicon already holds 24 blocks
- **THEN** the least-recently-updated block is evicted and the cap holds

### Requirement: Configurable chronicle window

The number of recent chronicle entries sent with an ordinary tick SHALL be settable per theme
via `chronicle_window` in `theme.toml`, defaulting to the engine's current window (5). The
window applies only to prompt construction; chronicles remain stored on frames as before.

#### Scenario: Theme window widens the ledger
- **WHEN** a theme sets `chronicle_window = 10` and the world has 12 frames
- **THEN** the ordinary tick's request carries the last 10 chronicle entries

#### Scenario: Default window unchanged
- **WHEN** a theme omits `chronicle_window`
- **THEN** the request carries the last 5 chronicle entries, as before
