# tick-loop Specification

## Purpose

Evolve a world one frame per tick: send the previous frame and its recent chronicles to the
provider under guardrails — the engine-locked grid (sanitised, truncated, padded), stand-still
on unusable output, genesis from the theme prompt, and a resilient continuous run loop.

## Requirements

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
