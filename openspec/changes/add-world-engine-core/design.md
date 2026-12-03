# Design

## Context

Greenfield: the repo started with only the OpenSpec scaffolding, this change, and a
scratch exploration file (`World Engine Rust Scaffold.rs`, deleted 2026-12-03 — its
shapes informed the dependency set and module layout but none of it was committed code).
The original pre-OpenSpec proposal document was deleted alongside it.
Everything in the founding proposal is new. Decisions already fixed at proposal time live in
openspec/project.md (decision table); this file records what was still open plus the verified
dependency set.

## Goals / Non-Goals

**Goals:**
- One blocking Rust binary `ascii-we` covering tick/run/list/revert/play.
- A world survives bad model output: sanitise, then stand still — never corrupt history.
- Provider-agnostic inference via three config values + `payload_extra` escape hatch.
- Terminal-only display: a pure terminal application (owner decision 2026-12-03).

**Non-Goals:**
- Everything in the "Out of scope" list of proposal.md (future changes per roadmap).
- Prompt caching, streaming responses, retries beyond "log and continue" in `run`.

## Decisions

1. **Fork collision on resume: refuse and instruct (owner decision 2026-12-02).**
   When HEAD points at older frame N and frame N+1 already exists, the tick fails with a
   clear message (fork collision; how to resolve it), writes nothing, and leaves HEAD
   unchanged. This keeps every frame file strictly immutable and the frame-store simple;
   automatic fork handling (snapshot-then-continue) is deferred to the future
   `add-snapshot-command` change. The frame-store spec scenarios were written to match this
   behaviour.

2. **Dependency set (verified against crates.io API, 2026-12-02):**

   | Crate | Version | Notes | Verified |
   |---|---|---|---|
   | anyhow | 1.0.105 | error handling with context | crates.io API |
   | clap | 4.6.10 | derive feature for the CLI surface | crates.io API |
   | serde | 1.0.229 | derive; serde_json 1.0.154 for request/response bodies | crates.io API |
   | toml | 1.2.3 | config.toml + theme.toml parsing (`toml::from_str`) | crates.io API |
   | reqwest | 0.13.5 | `blocking` + `json` features; TLS via `rustls` (0.13 default-tls is rustls; no native-tls dependency) | crates.io API incl. feature list |
   | crossterm | 0.29.0 | clear-and-redraw, raw-mode-free ANSI output, cursor visibility | crates.io API |

   All crates are within the agreed set in openspec/config.yaml; no approval needed.
   `image` 0.25.10 and `fontdue` 0.9.5 were part of the original set and were removed with
   the PNG pipeline (decision 7, 2026-12-03).

3. **Module layout: single crate, plain modules, no async.**
   `src/main.rs` (CLI parse + dispatch), `src/cli.rs` (clap types), `src/config.rs`
   (`Config`/`Theme` serde structs with defaults and clear error messages), `src/provider.rs`
   (chat-completions client, key resolution, `payload_extra` merge), `src/store.rs` (frame
   paths, HEAD resolution, load/append, revert, fork guard), `src/sanitize.rs` (chronicle
   extraction, fence stripping, grid lock-in), `src/tick.rs` (genesis + ordinary tick, run
   loop), `src/display.rs` (crossterm live view, palette→ANSI, play). The scratch scaffold's
   single-file shapes (config structs, sanitiser, frame paths) carry over as the starting
   point for the corresponding modules.

4. **Model id: `zai-org/GLM-5.3-Flash` at `https://api.inceptron.io/v1` with
   `api_key_env = "INCEPTRON_API_KEY"`** — verified against the owner's working
   `opencode.json` in this repo (2026-12-02), which uses the same base URL and model id
   against Inceptron. This resolves the proposal's "model string drift" open question for
   the shipped `config.example.toml`.

5. **Secrets layout:** `config.toml` is gitignored; `config.example.toml` is committed and
   resolves the key via `api_key_env = "INCEPTRON_API_KEY"`. World runtime state
   (`worlds/*/history/`, `HEAD`) is gitignored; only `theme.toml` files are
   committed. `INCEPTRON_API_KEY` never appears in the repo, logs, or tests.

6. **Accepted risks (from proposal §5, carried into this design):**
   - *Art drift*: accepted as partly the charm; escalate to model-as-director only if a world
     becomes unrecognisable.
   - *Terminal resize during `run`*: fixed 80×24 grid; v1 warns once and accepts
     truncation/scrollback; `add-resizable-view` is the future path.
   - *Cost*: full-grid redraw per tick defeats prompt caching on the frame body; acceptable at
     flash-tier prices; log a token-count line per tick when the provider reports usage.

7. **PNG/wallpaper output removed; terminal-only engine (owner decision 2026-12-03).**
   The engine is a pure terminal application: the `render-pipeline` capability (PNG
   rendering, `terminal|wallpaper|both` display modes, the `wallpaper_cmd` hook, the `show`
   verb, and `--mode`) is deleted along with `src/render.rs` and the `fontdue`/`image`
   crates. `[render]` keeps `cols`/`rows`/`fg` only (`fg` colours unmapped glyphs in the
   terminal view). Supersedes the display-modes hard constraint that previously stood in
   openspec/config.yaml; stale `current.png` files and gitignore entries were removed with
   the pipeline.

## Open Questions

- ~~Which `payload_extra` knobs Inceptron actually needs (e.g. `reasoning_effort`)~~ —
  **resolved empirically (2026-12-02, task 2.2 follow-up):** with no knob the server default
  reasons ~43k tokens on exact-grid prompts (~6 min per tick, 44,209 total tokens); with
  `reasoning_effort = "low"` the same prompt returns a correct chronicle + 24x80 grid in
  27 s (5,617 tokens); `medium` exceeded 420 s. Decision: engine configs pin
  `payload_extra = { reasoning_effort = "low", max_tokens = 4096 }` — the token cap is
  insurance against relapses, mirroring the Ollama `max_tokens` finding.

## Findings (task 2.2 manual provider tests, 2026-12-02)

- Inceptron accepts the engine's plain request (no required `payload_extra` knobs) but a
  genesis tick with `zai-org/GLM-5.3-Flash` exceeded the initial 180 s client timeout;
  `REQUEST_TIMEOUT` raised to 600 s. On timeout the invariant held: exit 1, no frame written,
  HEAD untouched. The owner's working reference (`opencode.json`) runs this model with
  temperature 1 / top_p 0.95 / reasoning_effort medium-high — `payload_extra` remains the
  escape hatch if a world wants those.
- Inceptron genesis tick (forest): success in 5 m 50 s, 44,209 tokens (reasoning-heavy);
  frame 000001 exactly chronicle + 24x80 grid, chronicle capped at 200 chars.
- Ollama genesis tick (kingdoms, `qwen3-coder:30b`, keyless — no Authorization header):
  success in ~18 s, 961 tokens, same code path, frame 000001 exact, court-scribe voice from
  the theme prompt.
- Ollama ordinary ticks with `qwen3-coder:30b` run away without a token ceiling (identical
  prompt completes in 4.4 s with `max_tokens = 2048`; uncapped it burns past the 600 s client
  timeout toward the 32k context on grid-like content). Fix at the config layer, not the
  engine: `payload_extra = { max_tokens = 2048 }` — the merge carried it verbatim and core
  fields stayed intact. Ordinary engine tick then succeeded in 4.7 s (frame 000002).
- Provider runs also verified, through the same code paths: piped non-TTY `run kingdoms`
  ticks with zero escape-sequence output (task 5.3); `run forest --mode terminal` with
  config `display = "both"` rendered no PNG and no escapes (task 7.1); `play kingdoms
  --from 1 --to 5` played all five frames in order, 24 coloured rows per frame (task 5.5).

## Risks / Trade-offs

- Blocking HTTP means a hung provider stalls `run` between ticks; mitigate with a request
  timeout on the reqwest client (task 2.1).
- `[profile.release]` opts (LTO, strip) are deferred; binary size is not a v1 concern.
