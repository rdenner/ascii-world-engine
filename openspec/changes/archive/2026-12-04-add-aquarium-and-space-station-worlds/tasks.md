# Tasks

## 1. Aquarium theme

- [x] 1.1 Write `worlds/aquarium/theme.toml` per design decisions 2, 5, 6, 7: side-on reef
      (surface top, sand floor), `interval_mins = 10` (owner decision 2026-12-03, was 15),
      `chronicle_window = 10`, no
      `tick_instruction`, aquarium-keeper chronicle voice, glyphs `~ . | Y o O , ^ " *` each
      glossed in the system prompt, ASCII-only palette hex colours. Verify: `ascii-we list`
      prints `aquarium` without a theme-parse error.

## 2. Space station theme

- [x] 2.1 Write `worlds/space-station/theme.toml` per design decisions 3, 4, 6, 7:
      orbital-station interior with persistent module layout, `interval_mins = 10`,
      `chronicle_window = 10`, flight-loop-log chronicle voice, `tick_instruction` biasing a
      genuine incident roughly one tick in three (near-misses and recovery between), glyphs
      `# + = o * @ . ^ - " !` with `!` as the red alert lamp. Verify: `ascii-we list` prints
      `space-station` without a theme-parse error.
- [x] 2.2 Update the shipped-themes list line in `worlds/AGENTS.md` from
      `forest`, `kingdoms` to include `aquarium`, `space-station`. Verify: the line names all
      four shipped themes.
- [x] 2.3 Owner decision 2026-12-03, during implementation: all four worlds run at
      `interval_mins = 10` — set `worlds/kingdoms/theme.toml` from 30 to 10 and update the
      delta spec, proposal, design, and task 1.1 to match. Verify: `ascii-we list` parses
      every theme.

## 3. End-to-end verification

- [x] 3.1 Run the quality gate: `cargo fmt`, `cargo clippy`, `cargo test` — all clean, test
      summary reports 0 failed and 0 filtered. Verify: command output.
- [x] 3.2 Genesis tick `ascii-we tick aquarium` against Inceptron (real key from the
      environment): frame `000001` written, grid sanitises to exactly 80×24, chronicle reads
      as the keeper's calm log, palette colours render. Verify: `ascii-we show aquarium`.
- [x] 3.3 Genesis tick `ascii-we tick space-station` against Inceptron: frame `000001`
      written, station glyphs appear, chronicle reads as a flight-loop log, layout persists
      across two ticks and an incident shows `!` in the frame. Verify: `ascii-we show
      space-station` after ticks 1 and 2.
      Note: the first five Inceptron ticks came back "station nominal" — the cadence wording
      was strengthened (incident becomes overdue after two nominal loops; never "nominal"
      three loops running) and frame `000006` then shows the `!` pressure-caution incident.
- [x] 3.4 Keyless check: one Ollama tick per new world (local Ollama, no API key). Verify:
      both worlds gain a frame without provider errors.
- [x] 3.5 `ascii-we list` shows all four worlds (forest, kingdoms, aquarium, space-station)
      with their HEAD frame numbers. Verify: command output.
- [x] 3.6 `openspec validate add-aquarium-and-space-station-worlds --strict` passes. Verify:
      command exits 0.

## Workflow follow-up

- Draft the GitHub issue (one per change, body links `openspec/changes/add-aquarium-and-space-station-worlds/` and carries this checklist); show the owner and wait for approval; create only in `rdenner/ascii-world-engine`.
- Before commit/push: inspect `git status` and the diff for unintended files and secret-shaped content; commit only `worlds/aquarium/theme.toml`, `worlds/space-station/theme.toml`, `worlds/AGENTS.md`, and the change artifacts (no `history/`, `HEAD`, or lexicon data).
- Archive the change after review requirements are satisfied (`openspec validate --strict` must pass), close the issue referencing the archive commit.
