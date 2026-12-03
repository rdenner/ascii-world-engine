# Proposal

## Why

Ticks call a paid provider and the engine surfaces only a bare token total, once, to stdout.
Nothing persists, so a `run` under launchd accumulates cost invisibly, stand-still ticks (which
still bill) vanish entirely, and there is no way to see what a world actually costs per tick,
per day, or per frame. Cost visibility is also the prerequisite instrument for measuring the
planned prompt/memory changes (`add-world-memory`): without an input/output/reasoning split we
cannot tell whether a prompt change actually saves tokens.

## What Changes

- Extend provider response parsing to capture the usage split: `prompt_tokens`,
  `completion_tokens`, `completion_tokens_details.reasoning_tokens` (each optional; providers
  that report only a total keep working).
- New optional config knobs `[provider] cost_per_mtok_input` / `cost_per_mtok_output`
  (USD per 1M tokens, reporting-only — providers reprice, so prices live in config, never in
  code; absent prices mean tokens-only reporting).
- New per-world append-only log `worlds/<name>/usage.jsonl` (gitignored runtime data): one JSON
  line per provider call — timestamp, outcome (frame / stood-still / error), frame number when a
  frame was written, the token split, and the computed cost when prices are configured. Failed
  calls log an error line without usage (a timed-out call may still have billed server-side —
  inherently invisible).
- Enriched per-tick usage line, replacing the bare total:
  `[forest] usage: 1016 in / 917 out (3859 reasoning) — $0.0022` (tokens-only, or nothing at
  all when the provider reports no usage).
- New `ascii-we cost <world>` verb that sums the log: last 24 hours and all time — ticks,
  stand-stills, errors, tokens, cost, average per frame.

Out of scope: live price lookup, budget alerts or enforced spend caps, per-frame cost stored
inside frame files, any change to tick semantics (the log is strictly observational).

## Capabilities

### New Capabilities

- `cost-reporting`: per-tick usage capture (token split + computed cost), the append-only
  per-world usage log, and the `cost` summary verb.

### Modified Capabilities

- None (the founding capability specs live in the unarchived `add-world-engine-core` change;
  the enriched usage line refines an existing console behaviour and is specified here as part
  of the new capability).

## Impact

- `src/provider.rs`: `Completion` gains a `Usage` struct (prompt/completion/reasoning/total);
  `parse_completion` reads the split with fallbacks.
- `src/config.rs`: two optional `f64` fields on `ProviderCfg`.
- New `src/usage.rs`: cost math, JSONL record (serde), append, and summary aggregation.
- `src/tick.rs`: log one record per provider call (success, stand-still, or error); enriched
  usage line; `TickReport.total_tokens` becomes `usage: Option<Usage>`.
- `src/cli.rs` / `src/main.rs`: new `cost` verb (reads the log only — no config required).
- `.gitignore`: `worlds/*/usage.jsonl`; `config.example.toml` + `README.md` document the knobs.
- No new crates (serde_json covers the record; no chrono — timestamps are epoch seconds, see
  design.md).
