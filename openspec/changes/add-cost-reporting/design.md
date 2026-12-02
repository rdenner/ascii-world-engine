# Design

## Context

`parse_completion` (src/provider.rs) currently reads only `choices[0].message.content` and
`usage.total_tokens`; `tick_once_with` prints a bare `[world] provider usage: N tokens` line.
Worlds already own a runtime-data directory (`worlds/<name>/`) whose non-theme files are
gitignored. The agreed crate set has serde/serde_json but deliberately no chrono (openspec/
config.yaml: ask before adding crates).

## Goals / Non-Goals

**Goals:**
- One persisted record per provider call, robust to providers that report partial or no usage.
- Cost math that cannot double-count reasoning tokens (they are inside `completion_tokens`).
- The `cost` verb needs no config — cost is captured per line at tick time, so price changes
  over time are reflected historically, not retroactively.

**Non-Goals:**
- Live price feeds, spend caps, alerts (proposal's out-of-scope list).
- Backfilling old ticks (nothing was recorded before this change; logs start empty).

## Decisions

1. **`Usage` lives in `provider.rs`; cost math + logging in a new `src/usage.rs`.**
   `Usage` is wire-format data (parsed beside `content`); cost computation and the JSONL log
   are engine bookkeeping. Alternative — one `cost.rs` doing both — spreads wire parsing away
   from the provider module.

2. **Epoch-seconds timestamps, no chrono.** `usage.jsonl` lines carry `ts` as integer epoch
   seconds (`SystemTime::now`); jq's `todate` converts to ISO when wanted. Adding chrono (or
   `time`) would require owner approval for a formatting nicety, and human-readable local-time
   filtering ("today") is replaced by a rolling last-24h window, which needs no timezone math
   and suits long-lived launchd runs better. Decision recorded 2026-12-02.

3. **Record schema (`usage.jsonl`, one line per call):**
   `{"ts":<epoch s>,"outcome":"frame"|"stood-still"|"error","frame":<n|null>,
   "tokens":{"prompt":n,"completion":n,"reasoning":n,"total":n}|null,
   "cost_usd":<f64|null>,"error":"<message>"|null}`
   Optional numeric fields are omitted rather than null inside `tokens` when the provider
   didn't report them (jq-friendly: `.tokens.completion // 0`). Cost is stored per line at
   tick time — the log stays truthful when config prices change later.

4. **Logging points inside `tick_once_with`** (the single choke point for `tick` and `run`):
   after `client.chat` errors → `error` line; after the outcome is known → `frame` /
   `stood-still` line. Pre-provider refusals (fork guard, missing genesis) log nothing —
   nothing was billed. Known gap: if `append_frame` itself fails after a successful call, the
   billed call leaves no line; accepted (rare, disk-level failure) and noted in the spec's
   spirit of "completed provider call".

5. **`cost_usd` formatting: 4 decimal places everywhere.** Per-tick costs are ~$0.0006–0.002;
   two decimals would read `$0.00`. `cost` verb totals use the same precision.

6. **`TickReport.total_tokens` → `usage: Option<Usage>`.** Pure refactor of an in-crate struct
   (task 4.1 tests updated alongside); no external API.

## Risks / Trade-offs

- [Rolling 24h window differs from a calendar "today"] → labelled explicitly as "last 24h" in
  the verb output; epoch timestamps keep calendar analysis possible via jq.
- [Runaway `run` loop against an unreachable provider logs an error line per attempt] → one
  small append per failed call is the same order as the existing console line; observed
  ~65k attempts/5s in the task 5.2 stress check writes ~5 MB worst case, acceptable for a
  local diagnostic log.
- [Provider reports reasoning tokens that do NOT include them in completion_tokens] → would
  under-report nothing (cost uses completion only) but could double-count in future consumers;
  mitigated by documenting the OpenAI convention in the `Usage` doc comment.

## Migration Plan

None needed: the log starts empty per world, config knobs are optional, and the old
`provider usage:` line is simply replaced. Rollback = revert commit; leftover `usage.jsonl`
files are inert data.

## Open Questions

None.
