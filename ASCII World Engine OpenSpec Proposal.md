# ASCII World Engine — Project Proposal (OpenSpec)

> An evolving ASCII world driven by inference, living in your terminal — with an optional life as your desktop wallpaper — backed by immutable history and time travel.

---

## 1. Overview

**ASCII World Engine** is a Rust CLI that grows small ASCII worlds — a forest, kingdoms, an aquarium — by asking a cheap LLM to redraw the scene every N minutes. Each tick produces one immutable *frame*: a one-line chronicle entry plus an exact 80×24 grid of characters. Frames are displayed **live in the terminal** (cmatrix-style, with ANSI colours) and may optionally be rendered to PNG and set as the macOS desktop wallpaper. Because the entire world state is text, time travel is trivial and fully non-destructive: revert to any past frame, replay any span, or fork alternate timelines by resuming from an old point.

### Pitch

> Run `ascii-we run forest` and your terminal becomes a window onto a world that lives whether you watch it or not. Look away for a week; come back to read its chronicle. Revert a kingdom to the day before the war and see what happens instead.

### Goals

- **Terminal-first** — the default experience is a live, continuously refreshed terminal view (clear-and-redraw, ANSI colours, chronicle header), in the spirit of cmatrix.
- **Provider-agnostic inference** — any OpenAI-compatible endpoint (Inceptron, Ollama, llama.cpp server, LM Studio, OpenRouter) via three config values and an escape hatch for provider quirks.
- **Model-as-artist with guardrails** — the model draws the ASCII art; the engine locks the grid, strips noise, and stands still on bad output rather than corrupting the world.
- **Mostly calm, rare drama** — pacing controlled by prompt wording and engine-side event cadence, not by model judgment.
- **Immutable, traversable history** — every frame is forever; replay, revert, and fork are first-class verbs.
- **Multiple worlds** — per-world directories with independent themes, intervals, and chronicles; snapshots are plain `cp -r`.
- **Wallpaper as an output option, not the centre** — a config/flag choice: `terminal` (default), `wallpaper` (PNG + `osascript` on macOS), or `both`. Identical frame pipeline either way.

### Non-goals

- Smooth per-frame animation (the flipbook aesthetic is accepted, not fought — within the terminal view too).
- Structured world-state (JSON entities with a deterministic renderer) — deliberately rejected for v1; revisit only if art drift proves fatal.
- Windows/Linux animated wallpapers (works via the static PNG path, but no special support).
- Interactivity / influencing the world manually (possible future change, out of scope now).
- Full-screen TUI framework (panes, mouse, scrolling UI) — a plain clear-and-redraw loop is the intended aesthetic; a TUI rewrite is out of scope.

### Constraints & decisions already made

| Decision | Choice |
|---|---|
| Name | **ASCII World Engine**; binary `ascii-we` |
| Language | Rust (single static binary, blocking HTTP, no async) |
| Crates | `reqwest` (blocking), `serde`/`toml`, `clap` (derive), `fontdue` + `image`, `anyhow`, `crossterm` (ANSI/clear-screen handling) |
| Wire format | OpenAI Chat Completions schema — no provider SDKs |
| Display modes | `terminal` (default) / `wallpaper` / `both`, chosen in config or `--mode` |
| Grid | Locked in engine (default 80×24), never trusted to the model |
| Storage | Append-only `history/NNNNNN.txt`; frame = chronicle line `# …` + grid; `HEAD` file is the "now" pointer |
| Target platform | macOS primary; Linux/macOS cross-build otherwise |
| First world | Forest (most forgiving of art drift — debug the engine with it) |

---

## 2. OpenSpec project setup

Run once at repo root:

```sh
openspec init .          # creates openspec/ scaffolding
```

**`openspec/project.md`** should capture (condensed version):

```markdown
## Project: ASCII World Engine
A Rust CLI that evolves ASCII worlds via LLM ticks; displays frames live in the
terminal (default) and optionally as a PNG desktop wallpaper; immutable frame
history with revert/replay/fork.

## Purpose
Delight: an ambient living world with a self-written chronicle and time travel.

## Tech Stack
- Rust 2021; crates: reqwest (blocking), serde/toml, clap, crossterm, fontdue, image, anyhow
- Any OpenAI-compatible /chat/completions endpoint (Inceptron + GLM 5.3 Flash now, Ollama etc.)

## Conventions
- Binary name: ascii-we
- Per-world dirs: worlds/<name>/{theme.toml, HEAD, history/, current.png, chronicle.md}
- Global config.toml: [provider] base_url/model/api_key(_env)/temperature/payload_extra,
  [render] cols/rows/font/fg/bg/display, [display] wallpaper_cmd
- Frame file: line 1 = `# chronicle sentence`; remaining lines = locked grid
- Display modes: terminal (default) | wallpaper | both — config-level, overridable per command
- CLI verbs: tick, run, list, show, revert, play

## Glossary
- **Frame**: one numbered world state (chronicle + grid), immutable
- **Tick**: one inference call producing the next frame
- **HEAD**: pointer file naming the current frame
- **Theme**: per-world config (prompt, interval, palette, genesis)
- **Display mode**: where accepted frames appear (terminal / wallpaper / both)
- **Stand still**: skip a frame when model output is unusable (world freezes, never corrupts)
```

---

## 3. Founding change: `add-world-engine-core`

Create `openspec/changes/add-world-engine-core/` with the following contents.

### 3.1 `proposal.md`

```markdown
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
```

### 3.2 `specs/provider-interface/spec.md`

```markdown
## ADDED Requirements

### Requirement: OpenAI-compatible inference client
The system SHALL send chat-completion requests to any provider exposing an
OpenAI-compatible `/chat/completions` endpoint, configured via `base_url`, `model`,
optional `api_key` or `api_key_env`, `temperature`, and optional `payload_extra`.

#### Scenario: Calling Inceptron
- **WHEN** config sets base_url to `https://api.inceptron.io/v1`, a model id, and an env var key
- **THEN** a POST to `<base_url>/chat/completions` is made with the model, messages, and temperature
- **AND** an `Authorization: Bearer` header carries the resolved key

#### Scenario: Calling a local provider without credentials
- **WHEN** config sets base_url to `http://localhost:11434/v1` and defines neither api_key nor api_key_env
- **THEN** the request is sent without an Authorization header

#### Scenario: Provider-specific payload knobs
- **WHEN** `payload_extra` is present in config (e.g. `reasoning_effort = "low"`)
- **THEN** its keys are merged into the JSON request body verbatim
- **AND** they do not overwrite the core fields (model, messages, temperature) already set

#### Scenario: Provider returns an unusable response
- **WHEN** the response lacks `choices[0].message.content` or returns a non-2xx status
- **THEN** the tick reports the failure and exits non-zero without writing any frame
```

### 3.3 `specs/frame-store/spec.md`

```markdown
## ADDED Requirements

### Requirement: Immutable numbered frames
Every accepted tick SHALL append exactly one frame file
`worlds/<name>/history/NNNNNN.txt` (zero-padded, 1-based), containing line 1 as a
`#`-prefixed chronicle sentence and the remaining lines as the frame grid.
Existing frames SHALL never be modified or deleted by any command.

#### Scenario: A tick advances the world
- **WHEN** a tick succeeds on a world whose HEAD is frame 41
- **THEN** frame 000042.txt is created and HEAD is rewritten to 42
- **AND** frame 000041.txt and all earlier frames are byte-identical to before

### Requirement: HEAD pointer and latest-frame fallback
The current frame SHALL be the number in `HEAD` when present, otherwise the highest
existing frame number (0 when no frames exist).

#### Scenario: Fresh world
- **WHEN** `worlds/forest/` exists with no HEAD and an empty history
- **THEN** HEAD resolves to 0 and the next tick performs genesis

### Requirement: Non-destructive revert
`revert <world> --to N` SHALL move HEAD to N only when frame N exists, leaving all
later frames intact and still addressable.

#### Scenario: Reverting to frame 87
- **WHEN** a world at HEAD 142 is reverted to 87
- **THEN** HEAD reads 87 and frames 88–142 remain on disk and replayable

#### Scenario: Reverting to a missing frame
- **WHEN** `--to` names a frame that does not exist
- **THEN** the command fails with a clear message and HEAD is unchanged

### Requirement: Resume from revert forks a timeline
Ticks executed while HEAD points to an older frame N SHALL continue numbering from N+1,
producing an alternate timeline alongside the preserved frames 88–142.

#### Scenario: Forking by resuming
- **WHEN** HEAD is 87 (after revert) and a tick succeeds
- **THEN** a new frame 000088.txt is written (overwriting the old frame 88 file is
  FORBIDDEN — the engine SHALL refuse and instruct the user to resolve the fork first)

> Design note: strict immutability creates a collision when resuming a fork. Resolve by
> either (a) refusing with a suggested `snapshot`-then-continue flow, or (b) writing fork
> frames as `NNNNNN_f<parent>.txt`. Decision recorded in design.md; scenario updated to
> match the chosen behaviour before archiving.
```

### 3.4 `specs/tick-loop/spec.md`

```markdown
## ADDED Requirements

### Requirement: Tick produces one frame from the previous frame
A tick SHALL send the previous frame verbatim, the last up-to-five chronicle lines,
the theme system prompt, and a standard advance instruction to the provider, and
SHALL store the resulting chronicle + grid as the next frame.

#### Scenario: Ordinary tick
- **WHEN** HEAD is 41 and a tick runs
- **THEN** the request includes frame 41's grid verbatim and chronicle lines 37–41
- **AND** the reply is parsed and stored as frame 42

### Requirement: Genesis tick
When HEAD resolves to 0, the tick SHALL use the theme's `genesis` prompt instead of a
previous frame and store the result as frame 1.

#### Scenario: First frame of a new world
- **WHEN** a tick runs on a world with no frames
- **THEN** the request contains the genesis instruction and no previous frame
- **AND** the result is stored as frame 000001

### Requirement: Grid lock-in (sanitisation)
The engine SHALL extract a chronicle line starting with `#` (first occurrence, max 200
chars) and at most `rows` lines of at most `cols` characters, trimming code fences,
blank padding at both ends, and overlong lines; the grid SHALL then be padded to
exactly `rows` × `cols` with spaces.

#### Scenario: Model draws too much
- **WHEN** the model replies with 30 lines of 90 characters
- **THEN** the stored grid is exactly 24 rows × 80 columns, truncated from the start
  of the art body

#### Scenario: Model wraps output in a code fence
- **WHEN** the reply contains ``` fences
- **THEN** fence markers are removed and the interior lines are used

### Requirement: Stand still on unusable output
If sanitisation yields no art lines, the tick SHALL write no frame, leave HEAD and all
frames untouched, and report that the world stood still with exit code 0.

#### Scenario: Empty or garbage reply
- **WHEN** the model replies with only prose or an empty string
- **THEN** no frame is written and the previous frame remains current

### Requirement: Continuous run mode
`run <world>` SHALL loop ticks at the theme's `interval_mins` indefinitely, continuing
past failed ticks after logging them, until interrupted.

#### Scenario: Tick failure during run
- **WHEN** a tick inside `run` fails (network error, bad response)
- **THEN** the error is logged to stderr and the loop sleeps and continues
```

### 3.5 `specs/terminal-display/spec.md`

```markdown
## ADDED Requirements

### Requirement: Live terminal view is the default display
When `run <world>` executes, the process SHALL display the current frame live in the
terminal: clear the visible area and redraw the frame (chronicle header + grid) with
ANSI colours after every accepted tick, refreshed each interval — without scrolling
the terminal, in the manner of cmatrix.

#### Scenario: Watching a world run
- **WHEN** `ascii-we run forest` is left open in a terminal
- **THEN** the viewport shows the newest frame, redrawn in place each tick
- **AND** the chronicle header of the displayed frame is visible above the grid

#### Scenario: Terminal too small for the grid
- **WHEN** the terminal's detected size is smaller than cols×rows (+ header)
- **THEN** the engine warns once on stderr and still renders (accepting scrollback or
  truncation) rather than crashing

### Requirement: Colour mapping in the terminal
Glyphs SHALL be coloured with the theme palette using ANSI 24-bit colour sequences;
unmapped glyphs use the configured default foreground; the background defaults to the
terminal's own background (no full-background repaint unless configured).

#### Scenario: Palette in terminal view
- **WHEN** a frame line contains 'T' and '~' and the theme palette maps them to colours
- **THEN** those glyphs print in their palette colours and unmapped glyphs in the default fg

### Requirement: Interruption-safe output
Ctrl-C SHALL exit cleanly, restoring the terminal cursor visibility and leaving the
last painted frame readable on screen (not erasing it).

#### Scenario: Quitting a run
- **WHEN** the user presses Ctrl-C during `run`
- **THEN** the process exits 0 with the last frame still visible and cursor restored

### Requirement: Headless and non-TTY operation
When stdout is not a TTY (e.g. the process is launched by launchd in wallpaper-only
mode), the terminal view SHALL be skipped gracefully; ticking, frame storage, and PNG
rendering continue unaffected.

#### Scenario: Running under launchd
- **WHEN** `run forest` is launched by launchd with display mode `wallpaper`
- **THEN** frames are produced and the wallpaper updates with no terminal output assumptions
```

### 3.6 `specs/render-pipeline/spec.md`

```markdown
## ADDED Requirements

### Requirement: PNG rendering of frames
The engine SHALL render any frame to `worlds/<name>/current.png` using the configured
monospace font, glyph cell width derived from the font's advance of 'M', and the
configured fg/bg colours with per-glyph palette overrides keyed by single characters.

#### Scenario: Palette-aware colouring
- **WHEN** a frame line contains 'T' and '~' and the theme palette maps them to colours
- **THEN** those glyphs render in their palette colours and unmapped glyphs in the default fg

#### Scenario: Rasterised glyph honouring alpha
- **WHEN** a glyph bitmap is drawn onto the background
- **THEN** pixels blend fg over bg proportionally to the glyph's alpha value

### Requirement: Display modes are a configuration choice
The engine SHALL support display modes `terminal` (default), `wallpaper`, and `both`,
selected in config or overridden per invocation. Mode `wallpaper` skips the terminal
view; mode `terminal` skips PNG/wallpaper unless explicitly requested.

#### Scenario: Terminal-only mode
- **WHEN** display mode is `terminal` and a tick succeeds
- **THEN** the frame appears in the terminal and no PNG render or wallpaper command runs

#### Scenario: Both mode
- **WHEN** display mode is `both` and a tick succeeds
- **THEN** the frame appears in the terminal AND current.png is rendered and the
  wallpaper command executes

### Requirement: Wallpaper hook (macOS)
After a successful tick in `wallpaper` or `both` mode, the engine SHALL execute the
optional `wallpaper_cmd` shell template once, substituting `{file}` with the rendered
PNG path; failures of the command SHALL NOT fail the tick.

#### Scenario: Wallpaper command fails
- **WHEN** wallpaper_cmd exits non-zero (e.g. osascript denied)
- **THEN** the tick still reports success and the PNG remains saved

### Requirement: On-demand rendering
`show <world> [--frame N] [--wallpaper <bool>]` SHALL render the requested frame
(default: HEAD) to current.png without performing a tick, optionally setting the
wallpaper.

#### Scenario: Peeking at an old frame without disturbing HEAD
- **WHEN** `ascii-we show kingdoms --frame 20 --wallpaper false` runs
- **THEN** current.png shows frame 20 and HEAD is unchanged
```

### 3.7 `specs/world-themes/spec.md`

```markdown
## ADDED Requirements

### Requirement: Per-world theme configuration
Each world directory SHALL contain `theme.toml` defining `system_prompt`,
`tick_instruction` (optional), `interval_mins`, a `palette` map of single characters
to hex colours, and optional `genesis`. Worlds are independent; ticking one never
reads another.

#### Scenario: Independent worlds
- **WHEN** `worlds/forest` and `worlds/kingdoms` both exist
- **THEN** `tick kingdoms` uses only `worlds/kingdoms/theme.toml` and its own history

### Requirement: World listing
`list` SHALL print every directory under `worlds/` with its current HEAD frame number.

#### Scenario: Listing
- **WHEN** two worlds exist with HEADs 144 and 17
- **THEN** both names and frame numbers are printed

### Requirement: Ship two proving themes
The repository SHALL include `worlds/forest/` (interval 10 min, nature palette,
clearing-by-a-stream genesis) and `worlds/kingdoms/` (interval 30 min, court-scribe
chronicle voice, rare-drama instruction) sufficient to run from scratch.

#### Scenario: Cloning and ticking the forest
- **WHEN** the repo is cloned and `ascii-we tick forest` runs against a reachable provider
- **THEN** frame 000001 is created from the genesis prompt with forest-appropriate symbols
```

### 3.8 `specs/cli/spec.md`

```markdown
## ADDED Requirements

### Requirement: CLI surface
The `ascii-we` binary SHALL expose `tick`, `run`, `list`, `revert`, `show`, and `play`
verbs with `--config <path>` (default `./config.toml`) and `--mode <terminal|wallpaper|both>`
(overriding config) on the viewing verbs, and SHALL exit non-zero on configuration
errors (missing file, unparsable TOML, missing required fields).

#### Scenario: Missing config
- **WHEN** the CLI runs without a readable config.toml
- **THEN** it prints the failing path and exits non-zero before touching any world

#### Scenario: Overriding display mode per invocation
- **WHEN** `ascii-we run forest --mode terminal` runs while config sets `both`
- **THEN** the invocation behaves as terminal-only regardless of config

### Requirement: Terminal replay
`play <world> --from N [--to M] [--delay-ms D]` SHALL clear the terminal and show each
existing frame N..M in sequence with its chronicle header, pausing D ms between frames.

#### Scenario: Replay after a revert
- **WHEN** a world was reverted from 142 to 87 and `play --from 88 --to 142` runs
- **THEN** the old timeline frames 88–142 play back in order
```

### 3.9 `tasks.md`

```markdown
# Tasks: add-world-engine-core

## 1. Setup
- [ ] 1.1 Initialise Rust crate (binary `ascii-we`) with chosen dependency set; confirm `cargo build` on macOS
- [ ] 1.2 Define `Config`/`Theme` structs with serde defaults and error messages
- [ ] 1.3 Create `worlds/` skeleton and forest + kingdoms `theme.toml` files

## 2. Provider interface
- [ ] 2.1 Implement blocking chat-completions client (URL join, key resolution, payload_extra merge)
- [ ] 2.2 Manual test against Inceptron (real key) AND Ollama (local) — same code path

## 3. Frame store
- [ ] 3.1 Implement frame path/numbering, HEAD resolution, list/load/write
- [ ] 3.2 Implement sanitiser (chronicle extraction, fence stripping, grid lock-in)
- [ ] 3.3 Implement `revert` and fork-collision guard; unit-test the collision case

## 4. Tick loop
- [ ] 4.1 Implement `tick` (genesis path + normal path), stand-still behaviour, exit codes
- [ ] 4.2 Implement `run` with per-theme interval and resilient loop

## 5. Terminal display
- [ ] 5.1 Implement crossterm clear-and-redraw live view (chronicle header + coloured grid)
- [ ] 5.2 Implement palette→ANSI 24-bit mapping shared with PNG rendering
- [ ] 5.3 Handle non-TTY stdout gracefully (skip display, keep ticking)
- [ ] 5.4 Handle Ctrl-C cleanly (cursor restore, leave last frame visible)
- [ ] 5.5 Implement `play` flipbook on the same display code path

## 6. Rendering (PNG/wallpaper)
- [ ] 6.1 Implement PNG renderer (fontdue + image), palette blending, cell metrics
- [ ] 6.2 Implement display-mode plumbing (terminal | wallpaper | both) and wallpaper hook
- [ ] 6.3 Implement `show` verb incl. --frame/--wallpaper overrides
- [ ] 6.4 Verify rendered PNG legibility on retina displays (try 13–16pt Menlo)

## 7. CLI polish
- [ ] 7.1 Implement `list`; consistent error reporting; --mode overrides
- [ ] 7.2 Write README: config reference, display modes, Inceptron + Ollama quickstarts,
      launchd plist template for wallpaper mode

## 8. Validation
- [ ] 8.1 `openspec validate add-world-engine-core --strict` passes
- [ ] 8.2 Terminal acceptance: run forest 10 minutes in a visible terminal; confirm in-place
      redraw, colours, clean Ctrl-C
- [ ] 8.3 Wallpaper acceptance: run kingdoms in wallpaper mode under launchd; confirm PNG
      updates and desktop follows
- [ ] 8.4 Time-travel acceptance: revert to frame 3, resume, replay both timelines
```

---

## 4. Roadmap — future changes, one OpenSpec change each

Each of these becomes its own `openspec/changes/<id>/` when its time comes, with spec deltas **MODIFIED**-ing the capabilities above:

| Change id | Idea | Touches |
|---|---|---|
| `add-aquarium-theme` | Third theme with faster interval (2–5 min), smoother ambient prompt | MODIFIED world-themes |
| `add-chronicle-export` | Rebuild/readable `chronicle.md` per world, derived on demand from frames | ADDED chronicle capability |
| `add-drama-director` | Engine-side event cadence (quiet-tick counter, scripted omens) injected into tick instructions | MODIFIED tick-loop |
| `add-snapshot-command` | `snapshot <world> [--note]` copying the world dir with a fork-point index entry | ADDED snapshots capability |
| `add-ffmpeg-render` | Assemble frame ranges into timelapse MP4 | ADDED video capability |
| `add-provider-redundancy` | Fallback provider list for resilience when the primary errors | MODIFIED provider-interface |
| `add-resizable-view` | Larger/smaller viewports (fit-to-terminal modes beyond the fixed 80×24 grid) | MODIFIED terminal-display, render-pipeline |

**Suggested order:** get the core archived and a forest truly living — first in a terminal window, then switched to wallpaper mode — before reaching for follow-ups; the aquarium theme and chronicle export are the highest-delight next changes.

---

## 5. Risks & open questions

- **Art drift** — geography may slowly mutate despite prompt guards. Mitigation: this is partly the charm; escalate to model-as-director only if a world becomes unrecognizable. Note as accepted-risk in `design.md`.
- **Fork collision semantics** — §3.3 flags the one unresolved design decision (refuse vs. suffix filenames); must be resolved before archiving the change.
- **Terminal resize during `run`** — the grid is fixed at 80×24 but terminals are not; v1 accepts warnings/truncation, and `add-resizable-view` is the future path. Watch real-world annoyance level before committing.
- **Model string drift** — Inceptron's exact model id should be confirmed against their docs/config before shipping `config.toml`.
- **Cost** — full-grid redraw per tick defeats prompt caching on the frame body; fine at flash-tier prices, but worth a token-count log line per tick.
- **Retina legibility** — 80×24 at 13pt may look small as wallpaper; the font size is a config knob, but a "×2 supersample" render option may earn its place later.
