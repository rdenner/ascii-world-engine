# Spec Delta: world-themes

## REMOVED Requirements

### Requirement: Ship two proving themes
**Reason**: The shipped set grows from two worlds to four; the requirement name "two proving
themes" would contradict its own body. Replaced wholesale by the ADDED requirement below.
**Migration**: No action — the ADDED "Ship four themes" requirement preserves the forest
trait list and its scenario verbatim and adds the two new worlds alongside kingdoms.

## ADDED Requirements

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
