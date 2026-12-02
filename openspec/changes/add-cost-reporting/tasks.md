# Tasks

## 1. Usage capture and cost math

- [x] 1.1 Add `Usage` (prompt/completion/reasoning/total, all optional) to `src/provider.rs`
      and extend `parse_completion` to read the split with fallbacks (derived total,
      reasoning from `completion_tokens_details`). Verified by: unit tests covering the full
      usage object, total-only, parts-only, and no-usage responses.
- [x] 1.2 Add optional `cost_per_mtok_input` / `cost_per_mtok_output` to `ProviderCfg` and
      `config.example.toml`. Verified by: config unit test parsing both, either, and neither.
- [x] 1.3 New `src/usage.rs`: `cost_usd` math (reasoning never double-counted), the JSONL
      record (serde, epoch-seconds `ts`), append, and summary aggregation. Verified by: unit
      tests for cost math, record round-trip, and summary sums over a seeded log.

## 2. Tick integration

- [x] 2.1 Log one `usage.jsonl` line per provider call inside `tick_once_with` (frame /
      stood-still / error; nothing for pre-provider refusals) and swap `TickReport.total_tokens`
      for `usage: Option<Usage>`. Verified by: stubbed-provider tests asserting log lines for
      frame, stand-still, and error ticks, and no line for a fork-collision refusal.
- [x] 2.2 Replace the bare usage line with the enriched split line (reasoning and cost parts
      conditional; silent when no usage). Verified by: unit test on the formatting function;
      manual `tick` against Inceptron showing the real split line.
- [x] 2.3 Add `worlds/*/usage.jsonl` to `.gitignore`. Verified by: `git status --short` shows
      nothing new after a real tick writes the log.

## 3. Cost verb

- [x] 3.1 Add `ascii-we cost <world>` (config-less, like `list`/`revert`): last-24h and all-time
      tick counts, tokens, cost, per-frame average; friendly message when no log exists.
      Verified by: unit tests for the summary formatting; manual `cost kingdoms` over the
      seeded Ollama log.

## 4. Verification and docs

- [x] 4.1 End-to-end manual tick against Inceptron (real key): usage line shows the in/out/
      reasoning split and cost; `usage.jsonl` gains the matching line; `cost <world>` sums it.
      Verified by: command transcript in session.
- [x] 4.2 Gates: `cargo fmt`, `cargo clippy`, `cargo test` all clean (0 failed, 0 filtered);
      `openspec validate add-cost-reporting --strict` passes. Verified by: command output.
- [x] 4.3 README: document the price knobs and the `cost` verb in the config reference and
      quickstarts. Verified by: reading the rendered section.
