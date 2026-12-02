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
