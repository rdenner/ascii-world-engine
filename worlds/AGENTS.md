# Worlds agent instructions

These instructions apply to files below `worlds/`.

## What is code and what is data

- `worlds/<name>/theme.toml` is code: committed, reviewed, shipped with the repo. The shipped
  themes (`forest`, `kingdoms`) are spec requirements — change them only through an OpenSpec
  change (e.g. `add-aquarium-theme` for a new world).
- `HEAD`, `history/`, `current.png` are runtime data: gitignored, never committed, never
  hand-edited. A world is backed up with plain `cp -r`.

## Theme authoring

- `theme.toml` is the model-as-artist contract: `system_prompt` sets the place, palette, and
  calm pacing; `tick_instruction` (optional) biases tone and event cadence; `genesis` starts
  the world. Chronicle voice lives in the prompt, never in engine code.
- `palette` maps single characters to hex colours and is shared by the terminal view and the
  PNG renderer — keep glyphs ASCII and stable; the grid is exactly 80×24 and the engine pads
  or truncates whatever the model draws.
- `interval_mins` is the only pacing knob the engine reads. Drama is prompt wording, not engine
  logic (until `add-drama-director`).

## World data hygiene

- Frames in `history/NNNNNN.txt` are immutable. Never modify or delete one, even to "fix" it;
  use the engine (`revert`, `play`) to traverse. If a world is beyond repair, ask the owner
  before touching anything.
- Worlds are independent: ticking one must never read or write another world's files.
