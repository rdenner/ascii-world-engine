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
- Status: pre-implementation. The founding change
  [`openspec/changes/add-world-engine-core/`](openspec/changes/add-world-engine-core/) defines
  everything the first working version does.

## Getting started

Not implemented yet — this section lands with the founding change (task 7.2). The shape:

```bash
cp config.example.toml config.toml   # provider + render settings; key via INCEPTRON_API_KEY
export INCEPTRON_API_KEY=...         # or point api_key_env at Ollama's keyless local endpoint
ascii-we run forest                  # watch the forest live in your terminal
ascii-we revert forest --to 3        # time travel; ticks then fork an alternate timeline
```

## Layout

| Path | What |
|---|---|
| `src/` | The `ascii-we` binary (Rust, blocking, no async) |
| `worlds/` | Per-world directories: `theme.toml` (committed) + runtime state (gitignored) |
| `openspec/` | Specs, decisions and change history — the source of truth |
