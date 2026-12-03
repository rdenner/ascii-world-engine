# terminal-display Specification

## Purpose

The live cmatrix-style terminal view — the engine's only display: the newest frame redrawn in
place with palette colours each tick, Ctrl-C-safe, and gracefully inert when stdout is not a
TTY (owner decision 2026-12-03: no PNG rendering, no wallpaper output).

## Requirements

### Requirement: Live terminal view is the only display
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
When stdout is not a TTY (e.g. the process is launched by launchd or piped), the
terminal view SHALL be skipped gracefully; ticking and frame storage continue unaffected.

#### Scenario: Running under launchd
- **WHEN** `run forest` is launched by launchd (no TTY)
- **THEN** frames are produced with no terminal output assumptions
