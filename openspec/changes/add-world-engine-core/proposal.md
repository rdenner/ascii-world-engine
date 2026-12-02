# Proposal: add-world-engine-core

## Why
Nothing exists yet. This change delivers the minimum lovable product: a world that
ticks from a chosen inference provider, stores its own history, displays live in the
terminal, can optionally set the wallpaper, and can be reverted, replayed, and
inspected. The forest theme ships as the proving theme.

## What Changes
- ADDED capability: provider-interface — provider-agnostic OpenAI-compatible inference
- ADDED capability: frame-store — append-only frame history, HEAD, revert/fork semantics
- ADDED capability: tick-loop — evolve a world one frame per tick with guardrails
- ADDED capability: terminal-display — live cmatrix-style terminal view of the current frame
- ADDED capability: render-pipeline — grid lock-in, PNG rendering, wallpaper output mode
- ADDED capability: world-themes — per-world theme.toml, palettes, genesis, intervals
- ADDED the `ascii-we` CLI with verbs: tick, run, list, show, revert, play

## Impact
- New binaries/crates; no migrations (greenfield)
- Affects: everything (this is the foundation)

## Out of scope
- Aquarium theme, chronicle export, drama director, snapshots, ffmpeg timelapse,
  provider redundancy, resizable view — each is a future OpenSpec change (roadmap in
  openspec/project.md).
- Interactivity, structured world state, TUI framework, non-macOS animated wallpapers
  (non-goals in openspec/config.yaml).
