## ADDED Requirements

### Requirement: CLI surface
The `ascii-we` binary SHALL expose `tick`, `run`, `list`, `revert`, `show`, and `play`
verbs with `--config <path>` (default `./config.toml`) and `--mode <terminal|wallpaper|both>`
(overriding config) on the viewing verbs, and SHALL exit non-zero on configuration
errors (missing file, unparsable TOML, missing required fields).

#### Scenario: Missing config
- **WHEN** the CLI runs without a readable config.toml
- **THEN** it prints the failing path and exits non-zero before touching any world

#### Scenario: Overriding display mode per invocation
- **WHEN** `ascii-we run forest --mode terminal` runs while config sets `both`
- **THEN** the invocation behaves as terminal-only regardless of config

### Requirement: Terminal replay
`play <world> --from N [--to M] [--delay-ms D]` SHALL clear the terminal and show each
existing frame N..M in sequence with its chronicle header, pausing D ms between frames.

#### Scenario: Replay after a revert
- **WHEN** a world was reverted from 142 to 87 and `play --from 88 --to 142` runs
- **THEN** the old timeline frames 88–142 play back in order
