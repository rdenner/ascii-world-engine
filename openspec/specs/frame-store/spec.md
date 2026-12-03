# frame-store Specification

## Purpose

Append-only world history: every accepted tick becomes an immutable numbered frame, HEAD
resolves the current moment, and revert/replay/fork semantics make time travel non-destructive
— a stored frame can never be modified or deleted by any command.

## Requirements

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
Ticks executed while HEAD points to an older frame N SHALL continue numbering from N+1.
When frame N+1 already exists (a preserved later frame of the old timeline), the engine
SHALL refuse to write, leave HEAD unchanged, and instruct the user to resolve the fork
first. Fork resolution (e.g. a `snapshot` command) is deferred to a future change.

#### Scenario: Forking by resuming into free numbers
- **WHEN** HEAD is 87 (after revert), frame 88 does not exist, and a tick succeeds
- **THEN** a new frame 000088.txt is written and HEAD reads 88

#### Scenario: Refusing to overwrite a preserved frame
- **WHEN** HEAD is 87 (after revert) and frame 000088.txt already exists
- **THEN** the tick fails with a message explaining the fork collision and how to resolve it
- **AND** no frame file is written and HEAD still reads 87
