# Tasks

## 1. Blocks protocol

- [x] 1.1 `sanitize.rs`: `extract_blocks` splits a `~~~blocks` (or ```` ```blocks ````) fence
      from the art body; closer is a trimmed tilde-only line (≥3); unclosed tolerated.
      Verified by: unit tests — fence split with/without closer, tilde-art grid rows never
      swallowed, fence text never reaches the grid.
- [x] 1.2 New `src/lexicon.rs`: block model, entry parser (name/description/stencil bounds,
      tolerant dash variants, malformed entries skipped), upsert by name, cap-24 eviction by
      `last_updated`, TOML load/save, corrupt-file warning path. Verified by: unit tests for
      parse bounds, upsert, eviction, and round-trip.
- [x] 1.3 `tick.rs`: after a frame is written, parse the reply's blocks section and persist;
      stand-still writes nothing. Verified by: stubbed-provider tests — frame tick registers
      a block; malformed blocks skipped; stand-still leaves lexicon absent.

## 2. Prompt integration

- [x] 2.1 Legend: `format_legend` (KNOWN SHAPES section) and its injection into ordinary
      prompts only; omitted when the lexicon is empty. Verified by: stubbed-provider tests —
      ordinary request carries legend lines, genesis request does not, empty lexicon adds
      nothing.
- [x] 2.2 Standard instruction documents the optional `~~~blocks` protocol (new structures
      only, ≤8×24 stencil). Verified by: unit test asserting the instruction mentions the
      fence; reading the rendered text.

## 3. Chronicle ledger window

- [x] 3.1 `Theme.chronicle_window: Option<u32>` (default 5); `compose_request` uses it;
      shipped themes set 10. Verified by: config unit test for the default and a set value;
      stubbed test asserting the widened window in the request.

## 4. Data, docs, verification

- [x] 4.1 `.gitignore` gains `worlds/*/lexicon.toml`; README documents the protocol, the
      legend, and the knob; `config.example.toml` notes the theme knob. Verified by:
      `git status --short` clean after a lexicon-writing tick; reading the docs.
- [x] 4.2 Manual Inceptron tick on `forest`: lexicon gains seed blocks from a real reply,
      next prompt carries the legend, cost line shows the input-token effect. Verified by:
      command transcript.
- [x] 4.3 Gates: `cargo fmt`, `cargo clippy`, `cargo test` (0 failed, 0 filtered);
      `openspec validate add-world-memory --strict`. Verified by: command output.
