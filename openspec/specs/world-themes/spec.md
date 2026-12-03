# world-themes Specification

## Purpose

Per-world identity and pacing: each world directory carries its own `theme.toml` (system
prompt, optional tick instruction, interval, palette, genesis) so independent worlds evolve
with distinct voices, symbols, and rhythms from a shared engine.

## Requirements

### Requirement: Per-world theme configuration
Each world directory SHALL contain `theme.toml` defining `system_prompt`,
`tick_instruction` (optional), `interval_mins`, a `palette` map of single characters
to hex colours, and optional `genesis`. Worlds are independent; ticking one never
reads another.

#### Scenario: Independent worlds
- **WHEN** `worlds/forest` and `worlds/kingdoms` both exist
- **THEN** `tick kingdoms` uses only `worlds/kingdoms/theme.toml` and its own history

### Requirement: World listing
`list` SHALL print every directory under `worlds/` with its current HEAD frame number.

#### Scenario: Listing
- **WHEN** two worlds exist with HEADs 144 and 17
- **THEN** both names and frame numbers are printed

### Requirement: Ship two proving themes
The repository SHALL include `worlds/forest/` (interval 10 min, nature palette,
clearing-by-a-stream genesis) and `worlds/kingdoms/` (interval 30 min, court-scribe
chronicle voice, rare-drama instruction) sufficient to run from scratch.

#### Scenario: Cloning and ticking the forest
- **WHEN** the repo is cloned and `ascii-we tick forest` runs against a reachable provider
- **THEN** frame 000001 is created from the genesis prompt with forest-appropriate symbols
