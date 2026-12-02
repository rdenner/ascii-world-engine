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
- [ ] 5.1 Implement crossterm clear-and-redraw live view (chronicle header + coloured grid),
      too-small-terminal warning once. Verified by: manual `run` in a small terminal window.
- [x] 5.2 Implement palette→ANSI 24-bit mapping shared with PNG rendering. Verified by:
      unit test mapping a palette entry + fallback for unmapped glyphs.
- [x] 5.3 Handle non-TTY stdout gracefully (skip display, keep ticking). Verified by:
      piping `run` output — ticks proceed with no escape-sequence output.
- [ ] 5.4 Handle Ctrl-C cleanly (cursor restore, leave last frame visible, exit 0).
      Verified by: manual Ctrl-C during `run`.
- [x] 5.5 Implement `play` flipbook on the same display code path. Verified by: manual
      `play --from 1 --to 5` over generated frames.

## 6. Rendering (PNG/wallpaper)
- [x] 6.1 Implement PNG renderer (fontdue + image), palette blending with alpha, cell metrics
      from advance of 'M'. Verified by: rendering a known frame and inspecting the PNG.
- [ ] 6.2 Implement display-mode plumbing (terminal | wallpaper | both) and the wallpaper
      hook ({file} substitution, failure never fails the tick). Verified by: unit test for
      mode resolution + manual wallpaper run.
- [x] 6.3 Implement `show` verb incl. --frame/--wallpaper overrides; HEAD untouched.
      Verified by: `show kingdoms --frame 20 --wallpaper false` leaves HEAD unchanged.
- [ ] 6.4 Verify rendered PNG legibility on retina displays (try 13–16pt Menlo).
      Verified by: owner eyeballs the wallpaper.

## 7. CLI polish
- [x] 7.1 Implement `list`; consistent error reporting; --mode overrides on viewing verbs.
      Verified by: manual runs incl. `run forest --mode terminal` while config sets `both`.
- [ ] 7.2 Write README: config reference, display modes, Inceptron + Ollama quickstarts,
      launchd plist template for wallpaper mode. Verified by: fresh-clone walkthrough of the
      Inceptron quickstart.

## 8. Validation
- [x] 8.1 `openspec validate add-world-engine-core --strict` passes. Verified by: command
      exits 0.
- [ ] 8.2 Terminal acceptance: run forest 10 minutes in a visible terminal; confirm in-place
      redraw, colours, clean Ctrl-C. Verified by: owner observes the session.
- [ ] 8.3 Wallpaper acceptance: run kingdoms in wallpaper mode under launchd; confirm PNG
      updates and desktop follows. Verified by: owner observes the desktop.
- [x] 8.4 Time-travel acceptance: revert to frame 3, resume, replay both timelines.
      Verified by: `revert`/`tick`/`play` session transcript; fork guard refusal demonstrated.
