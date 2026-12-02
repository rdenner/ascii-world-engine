# Project: ASCII World Engine

An evolving ASCII world driven by inference, living in your terminal — with an optional life as
your macOS desktop wallpaper — backed by immutable history and time travel. This file,
[`config.yaml`](./config.yaml) (hard constraints for agents) and [`openspec/specs/`](./specs/) are
the source of truth for requirements and decisions. The original pre-OpenSpec proposal is
[`../ASCII World Engine OpenSpec Proposal.md`](../ASCII%20World%20Engine%20OpenSpec%20Proposal.md)
at the repo root (historical).

## Purpose
- Delight: an ambient living world with a self-written chronicle and time travel.
- Run `ascii-we run forest` and the terminal becomes a window onto a world that lives whether you
  watch it or not. Revert a kingdom to the day before the war and see what happens instead.

## How it works
```
LLM (any OpenAI-compatible /chat/completions endpoint) --redraws every N minutes-->
    tick: previous frame + last <=5 chronicle lines + theme prompts --> sanitise --> next frame
    frames: worlds/<name>/history/NNNNNN.txt (append-only), HEAD = "now" pointer
    display: terminal clear-and-redraw (default) | PNG + osascript wallpaper | both
```

| Decision | Choice |
|---|---|
| Name | **ASCII World Engine**; binary `ascii-we` |
| Language | Rust (single static binary, blocking HTTP, no async) |
| Crates | `reqwest` (blocking), `serde`/`toml`, `clap` (derive), `fontdue` + `image`, `anyhow`, `crossterm` |
| Wire format | OpenAI Chat Completions schema — no provider SDKs |
| Display modes | `terminal` (default) / `wallpaper` / `both`, chosen in config or `--mode` |
| Grid | Locked in engine (default 80×24), never trusted to the model |
| Storage | Append-only `history/NNNNNN.txt`; frame = chronicle line `# …` + grid; `HEAD` file is the "now" pointer |
| Target platform | macOS primary; Linux/macOS cross-build otherwise |
| First world | Forest (most forgiving of art drift — debug the engine with it) |

## Conventions
- Binary name: `ascii-we`.
- Per-world dirs: `worlds/<name>/{theme.toml, HEAD, history/, current.png}`; `chronicle.md` is a
  future export. Only `theme.toml` is committed; `HEAD`, `history/`, `current.png` are runtime
  state (gitignored) — a world is backed up with plain `cp -r`.
- Global `config.toml`: `[provider] base_url/model/api_key(_env)/temperature/payload_extra`,
  `[render] cols/rows/font/fg/bg/display`, `[display] wallpaper_cmd`. `config.toml` is gitignored;
  `config.example.toml` is the committed reference (keys via `api_key_env`, never inline).
- Frame file: line 1 = `# chronicle sentence`; remaining lines = locked grid.
- CLI verbs: `tick`, `run`, `list`, `show`, `revert`, `play`; `--config <path>` (default
  `./config.toml`), `--mode <terminal|wallpaper|both>` on viewing verbs.
- Provider defaults: Inceptron (`https://api.inceptron.io/v1`, model `zai-org/GLM-5.3-Flash`,
  key from `INCEPTRON_API_KEY`) — verified against the owner's working `opencode.json`.

## Glossary
- **Frame**: one numbered world state (chronicle + grid), immutable.
- **Tick**: one inference call producing the next frame.
- **HEAD**: pointer file naming the current frame.
- **Theme**: per-world config (prompt, interval, palette, genesis).
- **Display mode**: where accepted frames appear (terminal / wallpaper / both).
- **Stand still**: skip a frame when model output is unusable (world freezes, never corrupts).

## Change roadmap
1. `add-world-engine-core` (founding change) 2. `add-aquarium-theme` 3. `add-chronicle-export`
4. `add-drama-director` 5. `add-snapshot-command` 6. `add-ffmpeg-render`
7. `add-provider-redundancy` 8. `add-resizable-view`
