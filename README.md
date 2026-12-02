# ASCII World Engine

An evolving ASCII world driven by inference, living in your terminal — with an optional life as
your macOS desktop wallpaper — backed by immutable history and time travel.

`ascii-we` grows small ASCII worlds (a forest, kingdoms) by asking a cheap LLM to redraw the
scene every N minutes. Each tick produces one immutable *frame*: a one-line chronicle entry plus
an exact 80×24 grid. Frames display live in the terminal (cmatrix-style, ANSI colours) and may
optionally be rendered to PNG and set as the desktop wallpaper. Time travel is trivial and
non-destructive: revert to any past frame, replay any span, or fork alternate timelines.

- Specs, requirements and decisions: [`openspec/`](openspec/) (see
  [`openspec/project.md`](openspec/project.md)); hard constraints for agents in
  [`openspec/config.yaml`](openspec/config.yaml).

## Getting started

```bash
cargo build
cp config.example.toml config.toml    # provider + render settings; key via INCEPTRON_API_KEY
export INCEPTRON_API_KEY=...          # or use the keyless Ollama quickstart below
cargo run -- list                     # forest and kingdoms, both at frame 000000
cargo run -- run forest               # watch the forest live in your terminal
```

Ctrl-C stops a run cleanly: cursor restored, last frame left on screen, exit 0.

## Quickstart: Inceptron (default)

`config.example.toml` already points at Inceptron's OpenAI-compatible endpoint:

```toml
[provider]
base_url = "https://api.inceptron.io/v1"
model = "zai-org/GLM-5.3-Flash"
api_key_env = "INCEPTRON_API_KEY"
```

```bash
export INCEPTRON_API_KEY=...          # from your Inceptron account; never committed
cargo run -- tick forest              # genesis: frame 000001 from the theme's genesis prompt
cargo run -- tick forest              # ordinary tick: advances from the previous frame
cargo run -- show forest              # render HEAD to worlds/forest/current.png
```

Keep `payload_extra = { reasoning_effort = "low" }` set: reasoning models otherwise burn
~43k invisible tokens (~6 min) checking the exact-grid alignment before answering.

## Quickstart: Ollama (local, keyless)

```toml
[provider]
base_url = "http://localhost:11434/v1"
model = "qwen2.5:7b"                  # any model that follows the reply format
temperature = 0.9
# no api_key / api_key_env: the request is sent without an Authorization header
# Some models (e.g. qwen3-coder) ramble without a ceiling on grid-like prompts — cap them:
# payload_extra = { max_tokens = 2048 }
```

```bash
ollama serve &                        # if it isn't running already
cargo run -- run forest
```

Small local models are more likely to produce unusable output; the engine stands still on
those ticks (no frame written, exit 0) instead of corrupting the world.

## CLI

All verbs accept `--config <path>` (default `./config.toml`) and, on viewing verbs,
`--mode <terminal|wallpaper|both>` which overrides the configured display mode for that
invocation. Worlds live under `worlds/<name>/`; verbs that need the provider or renderer
fail fast with a clear message if `config.toml` is missing or unparsable.

| Verb | What it does |
|---|---|
| `tick <world>` | One inference call → next frame (genesis if the world is empty). Stands still (exit 0) on unusable output; fails non-zero on provider/config errors. |
| `run <world>` | Ticks forever at the theme's `interval_mins`; failed ticks are logged and the loop continues; Ctrl-C exits cleanly. |
| `list` | Every directory under `worlds/` with its current HEAD frame number. |
| `revert <world> --to N` | Moves HEAD to frame N (must exist). Later frames stay on disk and replayable. |
| `show <world> [--frame N] [--wallpaper <bool>]` | Renders a frame (default: HEAD) to `current.png` without ticking; HEAD untouched. |
| `play <world> [--from N] [--to M] [--delay-ms D]` | Terminal flipbook over existing frames N..M with chronicle headers. |
| `cost <world>` | Summarise recorded provider usage: last 24h and all time — calls, tokens, cost, average per frame. Reads `usage.jsonl` only; no config needed. |

### Cost visibility

Every completed provider call appends one line to `worlds/<name>/usage.jsonl` (gitignored):
timestamp, outcome (`frame` / `stood-still` / `error`), frame number, the token split
(input / output / reasoning), and the computed cost when prices are configured. Stand-still
ticks bill too, so they are logged. Each tick prints the same split on its usage line:

```
[forest] usage: 1215 in / 774 out (48 reasoning) — $0.0006
```

```bash
cargo run -- cost forest               # last 24h + all-time totals, $/frame average
jq -r '.ts | todate' worlds/forest/usage.jsonl   # timestamps are epoch seconds
```

### World memory (lexicon + chronicle window)

The model can name new recurring structures it draws by appending a `~~~blocks` fence after
the grid — one entry per block: `name — short description`, then its ASCII stencil indented
two spaces (≤8 rows × 24 columns). The engine validates and stores them in the world's
`lexicon.toml` (capped at 24; re-registering a name updates it), and every later prompt
carries a KNOWN SHAPES legend so the model recognises what it has already built instead of
re-deriving it from anonymous pixels. The engine never assembles the grid from blocks — the
model still draws every pixel, and malformed block entries are simply skipped.

How much event history each prompt carries is a theme setting (`theme.toml`):

```toml
chronicle_window = 10    # recent chronicle entries sent with every ordinary tick (default 5)
```

### Time travel and forks

`revert` never deletes anything: HEAD is just a pointer. Ticking from an older frame continues
numbering at N+1 — if that number is free you have forked an alternate timeline and the old
future is still playable (`play --from 88 --to 142`). If frame N+1 already exists (a preserved
later frame), the engine **refuses to write** (fork collision): nothing is written, HEAD is
unchanged, and the message explains your options. Automatic fork snapshots arrive with the
future `add-snapshot-command` change.

## Configuration reference (`config.toml`, gitignored)

```toml
[provider]
base_url    = "https://api.inceptron.io/v1"  # any OpenAI-compatible /chat/completions endpoint
model       = "zai-org/GLM-5.3-Flash"
api_key     = "inline"            # allowed but forbidden by repo rules — prefer api_key_env
api_key_env = "INCEPTRON_API_KEY" # resolved at runtime; omit both for keyless local providers
temperature = 0.9                 # default
# payload_extra = { reasoning_effort = "low" }  # merged verbatim into the request body;
                                                # never overwrites model/messages/temperature
# cost_per_mtok_input  = 0.16    # reporting-only prices, USD per 1M tokens (reprices often)
# cost_per_mtok_output = 0.50    # omit both to report tokens only, no dollars

[render]
cols      = 80                    # grid is locked in the engine (default 80x24)
rows      = 24
font_path = "/System/Library/Fonts/Menlo.ttc"
font_size = 14.0                  # PNG cell width comes from the font's advance of 'M'
fg        = "#c7c7c7"             # default glyph colour (terminal + PNG)
bg        = "#101410"             # PNG background

[display]
display = "terminal"              # terminal (default) | wallpaper | both
# wallpaper_cmd = "osascript -e 'tell application \"System Events\" to tell every desktop to set picture to POSIX file \"{file}\"'"
```

- `payload_extra` keys are provider-specific knobs merged into the JSON body verbatim; core
  fields always win.
- `wallpaper_cmd` is a shell template; `{file}` is replaced with the rendered PNG path. Its
  failure is a warning — the tick still succeeds and the PNG remains saved.
- Request timeout is a fixed 600 s so a hung provider cannot stall `run` forever.

### Display modes

| Mode | Behaviour after an accepted tick |
|---|---|
| `terminal` (default) | Clear-and-redraw live view: chronicle header + coloured grid, 24-bit ANSI. No PNG, no wallpaper. |
| `wallpaper` | No terminal view; renders `current.png` and runs `wallpaper_cmd`. |
| `both` | Terminal view **and** PNG + wallpaper. |

When stdout is not a TTY (launchd, pipes) the terminal view is skipped silently; ticking,
frame storage, and PNG rendering are unaffected. A terminal smaller than the grid warns once
on stderr and renders anyway.

## World themes (`worlds/<name>/theme.toml`, committed)

```toml
interval_mins   = 10              # pacing knob the engine reads
system_prompt   = """..."""       # the place, palette glyphs, chronicle voice
tick_instruction = """..."""      # optional tone/event-cadence bias
genesis         = """..."""       # first-frame prompt (required to start a world)
palette         = { "T" = "#2d6a4f", "~" = "#4a90d9" }  # glyph -> colour, terminal + PNG
```

Frame files are `worlds/<name>/history/NNNNNN.txt` (line 1: `#` chronicle; rest: the grid) and
are **immutable** — no command modifies or deletes them. `HEAD`, `history/` and `current.png`
are gitignored runtime state; back a world up with plain `cp -r`.

## Wallpaper mode under launchd

Save as `~/Library/LaunchAgents/io.ascii-we.wallpaper.plist` (adjust paths; `INCEPTRON_API_KEY`
goes in the environment or an `EnvironmentVariables` dict — never in the repo):

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
  <dict>
    <key>Label</key><string>io.ascii-we.wallpaper</string>
    <key>ProgramArguments</key>
    <array>
      <string>/usr/local/bin/ascii-we</string>
      <string>--config</string>
      <string>/Users/you/ascii-world-engine/config.toml</string>
      <string>run</string>
      <string>kingdoms</string>
      <string>--mode</string>
      <string>wallpaper</string>
    </array>
    <key>WorkingDirectory</key><string>/Users/you/ascii-world-engine</string>
    <key>EnvironmentVariables</key>
    <dict><key>INCEPTRON_API_KEY</key><string>YOUR_KEY</string></dict>
    <key>RunAtLoad</key><true/>
    <key>KeepAlive</key><true/>
    <key>StandardOutPath</key><string>/tmp/ascii-we.out.log</string>
    <key>StandardErrorPath</key><string>/tmp/ascii-we.err.log</string>
  </dict>
</plist>
```

```bash
launchctl load ~/Library/LaunchAgents/io.ascii-we.wallpaper.plist
```

`WorkingDirectory` matters: worlds resolve relative to it. Without a TTY the terminal view is
skipped and only the wallpaper updates.

## Development

```bash
cargo test     # the gate: 0 failed, 0 filtered
cargo fmt && cargo clippy
```

Provider/network behaviour is verified manually against Inceptron (real key from the
environment) and Ollama (local) — never hardcode keys in tests. Implementation status and
decisions live in [`openspec/changes/add-world-engine-core/`](openspec/changes/add-world-engine-core/).
