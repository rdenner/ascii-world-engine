# Tasks: add-world-engine-core

## 1. Setup
- [x] 1.1 Initialise Rust crate (binary `ascii-we`) with the dependency set from design.md
      (skeleton already bootstrapped at repo setup); confirm `cargo build` and `cargo clippy`
      are clean on macOS. Verified by: both commands exit 0.
- [x] 1.2 Define `Config`/`Theme` structs with serde defaults and clear error messages
      (missing file, unparsable TOML, missing required fields name the failing path/field).
      Verified by: `cargo test` unit tests for defaults + error messages.
- [x] 1.3 Create `worlds/` skeleton and forest + kingdoms `theme.toml` files (nature palette /
      clearing-by-a-stream genesis; court-scribe voice / rare-drama instruction).
      Verified by: `ascii-we list` prints both worlds with HEAD 0.

## 2. Provider interface
- [x] 2.1 Implement blocking chat-completions client (URL join, key resolution, request
      timeout, payload_extra merge that never overwrites core fields).
      Verified by: unit tests for URL join, key resolution, merge precedence.
- [x] 2.2 Manual test against Inceptron (real key via INCEPTRON_API_KEY) AND Ollama
      (local) — same code path. Verified by: both providers return a parsed frame in one
      `ascii-we tick` run each; findings noted in the change.

## 3. Frame store
- [x] 3.1 Implement frame path/numbering, HEAD resolution (HEAD file, else highest frame,
      else 0), list/load/append. Verified by: unit tests covering all three HEAD cases.
- [x] 3.2 Implement sanitiser (chronicle extraction, fence stripping, blank trimming,
      truncate-to-grid, pad-to-grid). Verified by: unit tests for fences, overlong lines,
      prose-only, empty reply.
- [x] 3.3 Implement `revert` and the fork-collision guard (refuse when N+1 exists; HEAD
      unchanged; clear message). Verified by: unit tests incl. the collision case from the
      frame-store spec.

## 4. Tick loop
- [x] 4.1 Implement `tick` (genesis path + ordinary path), stand-still behaviour, exit codes.
      Verified by: unit tests with a stubbed provider; manual genesis tick against a provider.
- [x] 4.2 Implement `run` with per-theme interval and resilient loop (log failures, sleep,
      continue). Verified by: short manual run with an unreachable provider — loop continues.

## 5. Terminal display
- [x] 5.1 Implement crossterm clear-and-redraw live view (chronicle header + coloured grid),
      too-small-terminal warning once. Verified by: owner sessions 2026-12-03 — frame sits in
      place with header above the grid, palette colours match, warning prints once in a small
      window (on its own line after the display.rs fix; header truncation at grid width is
      by design).
- [x] 5.2 Implement palette→ANSI 24-bit mapping. Verified by:
      unit test mapping a palette entry + fallback for unmapped glyphs.
- [x] 5.3 Handle non-TTY stdout gracefully (skip display, keep ticking). Verified by:
      piping `run` output — ticks proceed with no escape-sequence output.
- [x] 5.4 Handle Ctrl-C cleanly (cursor restore, leave last frame visible, exit 0).
      Verified by: owner session 2026-12-03 — Ctrl-C during `run` exits 0 (`echo $?`), last
      frame left on screen, cursor restored.
- [x] 5.5 Implement `play` flipbook on the same display code path. Verified by: manual
      `play --from 1 --to 5` over generated frames.

## 6. Rendering (PNG/wallpaper) — REMOVED 2026-12-03
- [x] 6.1–6.4 Superseded by owner decision 2026-12-03 (design.md decision 7): the engine is
      a pure terminal application. PNG rendering, display modes, the wallpaper hook, and the
      `show` verb were removed before completion; `fontdue`/`image` left the dependency set.
      Verified by: `cargo test` green after the removal; stale `current.png` files deleted.

## 7. CLI polish
- [x] 7.1 Implement `list` and consistent error reporting. Verified by: manual runs.
- [x] 7.2 Write README: config reference, terminal-view behaviour, Inceptron + Ollama
      quickstarts. Verified by: owner fresh-clone walkthrough of the Inceptron quickstart,
      2026-12-03 — no gaps found.

## 8. Validation
- [x] 8.1 `openspec validate add-world-engine-core --strict` passes. Verified by: command
      exits 0.
- [x] 8.2 Terminal acceptance: run forest 10 minutes in a visible terminal; confirm in-place
      redraw, colours, clean Ctrl-C. Verified by: owner session 2026-12-03 — frame sits in
      place, palette colours match theme, Ctrl-C exits 0, HEAD advanced after the tick.
      Side finding: the too-small warning appended to the picture's last line — fixed in
      `display.rs` (stderr diagnostics start on a fresh line; regression test included).
- [x] 8.3 Time-travel acceptance: revert to frame 3, resume, replay both timelines.
      Verified by: `revert`/`tick`/`play` session transcript; fork guard refusal demonstrated.
