# Proposal: add-world-engine-core

## Why
Nothing exists yet. This change delivers the minimum lovable product: a world that
ticks from a chosen inference provider, stores its own history, displays live in the
terminal, and can be reverted, replayed, and inspected. The forest theme ships as the
proving theme.

## What Changes
- ADDED capability: provider-interface — provider-agnostic OpenAI-compatible inference
- ADDED capability: frame-store — append-only frame history, HEAD, revert/fork semantics
- ADDED capability: tick-loop — evolve a world one frame per tick with guardrails
- ADDED capability: terminal-display — live cmatrix-style terminal view of the current frame
- ADDED capability: world-themes — per-world theme.toml, palettes, genesis, intervals
- ADDED the `ascii-we` CLI with verbs: tick, run, list, revert, play
- REMOVED 2026-12-03 (owner decision): the render-pipeline capability (PNG rendering,
  display modes, wallpaper hook) before completion — the engine is a pure terminal
  application; grid lock-in lives on in the sanitiser and tick-loop specs.

## Impact
- New binaries/crates; no migrations (greenfield)
- Affects: everything (this is the foundation)

## Out of scope
- Aquarium theme, chronicle export, drama director, snapshots, ffmpeg timelapse,
  provider redundancy, resizable view — each is a future OpenSpec change (roadmap in
  openspec/project.md).
- Interactivity, structured world state, TUI framework, non-macOS animated wallpapers
  (non-goals in openspec/config.yaml).
