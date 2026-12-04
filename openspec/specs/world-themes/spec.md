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

### Requirement: Ship four themes
The repository SHALL ship four worlds, each sufficient to run from scratch:
`worlds/forest/` (interval 10 min, nature palette, clearing-by-a-stream genesis),
`worlds/kingdoms/` (interval 10 min, court-scribe chronicle voice, rare-drama tick
instruction), `worlds/aquarium/` (interval 10 min, aquarium-keeper chronicle voice, no tick
instruction), and `worlds/space-station/` (interval 10 min, flight-loop-log chronicle voice,
frequent-incident tick instruction).

#### Scenario: Cloning and ticking the forest
- **WHEN** the repo is cloned and `ascii-we tick forest` runs against a reachable provider
- **THEN** frame 000001 is created from the genesis prompt with forest-appropriate symbols

#### Scenario: Cloning and ticking the kingdoms
- **WHEN** the repo is cloned and `ascii-we tick kingdoms` runs against a reachable provider
- **THEN** frame 000001 is created from the genesis prompt with a court-scribe chronicle line

#### Scenario: Cloning and ticking the aquarium
- **WHEN** the repo is cloned and `ascii-we tick aquarium` runs against a reachable provider
- **THEN** frame 000001 is created from the genesis prompt with reef-appropriate symbols and
  a keeper's-log chronicle line

#### Scenario: Cloning and ticking the space station
- **WHEN** the repo is cloned and `ascii-we tick space-station` runs against a reachable
  provider
- **THEN** frame 000001 is created from the genesis prompt with station glyphs and a
  flight-loop-log chronicle line
