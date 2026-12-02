# Proposal

## Why

Every tick re-derives the scene from anonymous pixels: the model stares at 1,920 characters and
must re-infer "that cluster is the doe" from scratch, burning reasoning tokens (the dominant
per-tick cost — ~2–4k of a low-effort tick) and forgetting recurring structures between ticks.
An empirical question we cannot answer yet without measuring — hence `add-cost-reporting`
landing first. The engine also sends only a short fixed window of past chronicles, limiting
event continuity.

## What Changes

- **Growing shape lexicon**: the model MAY name new recurring structures it introduces by
  appending a `~~~blocks` fence to its reply — one entry per block (`name — description` plus
  an optional small ASCII stencil, ≤8×24). The engine validates entries, persists them to a
  per-world `worlds/<name>/lexicon.toml` (upsert by name, newest definition wins, capped at
  24 blocks with least-recently-updated eviction), and injects a KNOWN SHAPES legend into
  every subsequent prompt. The lexicon is advisory memory: the engine never assembles the
  grid from blocks — the model still draws every pixel, and the sanitiser contract is
  unchanged. Malformed block entries are skipped; they never fail a tick.
- **Configurable chronicle window**: `chronicle_window` becomes an optional theme setting
  (default unchanged at 5), so a world's prompt can carry a longer event ledger. The two
  shipped themes opt in at 10.

Out of scope: deterministic composition from the registry, diff/RLE encodings of the grid,
multi-frame pixel history, model-driven block deletion (eviction is by cap only).

## Capabilities

### New Capabilities

- `world-memory`: the shape lexicon (reply protocol, validation, persistence, prompt legend)
  and the configurable chronicle ledger window.

### Modified Capabilities

- None (founding capability specs remain in the unarchived `add-world-engine-core` change).

## Impact

- New `src/lexicon.rs`: block model, section parsing/validation, upsert/cap, TOML
  persistence, prompt legend.
- `src/sanitize.rs`: `extract_blocks` splits the `~~~blocks` fence from the art body before
  ordinary sanitisation (grid handling untouched).
- `src/tick.rs`: parse and persist blocks after a frame is written; inject the legend in
  ordinary prompts; theme-driven chronicle window.
- `src/config.rs`: `Theme.chronicle_window: Option<u32>`.
- `worlds/*/theme.toml`: `chronicle_window = 10` (committed — themes are the committed
  surface; `lexicon.toml` is gitignored runtime data, like frame history).
- `.gitignore`, `README.md`, `config.example.toml`: document the knob and the protocol.
- No new crates.
