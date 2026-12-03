# cost-reporting Specification

## Purpose

Make the cost of inference visible: every provider call a tick makes is recorded with its
token split and computed cost, so a world's spend can be inspected per tick, per day, and per
frame — including ticks that stood still or failed.

## Requirements

### Requirement: Usage capture with token split

The engine SHALL extract per-call usage from the provider response whenever the provider
reports it: prompt tokens, completion tokens, and reasoning tokens (from
`completion_tokens_details.reasoning_tokens` where present). Every field is optional and a
missing usage object MUST NOT fail the tick; a total absent but derivable from the parts SHALL
be derived as their sum. Reasoning tokens are part of completion tokens (provider convention)
and are never added on top.

#### Scenario: Full usage object is captured
- **WHEN** the provider response reports `usage` with `prompt_tokens`, `completion_tokens`,
  and `completion_tokens_details.reasoning_tokens`
- **THEN** the tick result carries all three values plus the total

#### Scenario: Partial or missing usage degrades gracefully
- **WHEN** the provider response reports only `total_tokens`, or only the two part counts, or
  no `usage` object at all
- **THEN** the tick succeeds with whichever fields exist (derived total where derivable) and
  empty fields where they do not

### Requirement: Cost computation from configured prices

The engine SHALL compute the USD cost of a call as
`prompt_tokens/1M × cost_per_mtok_input + completion_tokens/1M × cost_per_mtok_output`, using
the optional `[provider] cost_per_mtok_input` and `cost_per_mtok_output` config values. Prices
are reporting-only metadata: they never affect requests, retries, or tick behaviour. When
either price is absent, no cost SHALL be computed and reporting falls back to tokens only.

#### Scenario: Prices configured
- **WHEN** the config sets `cost_per_mtok_input = 0.16` and `cost_per_mtok_output = 0.45` and a
  tick reports 1016 prompt / 917 completion tokens
- **THEN** the recorded and displayed cost for that tick is 1016/1M × 0.16 + 917/1M × 0.45

#### Scenario: Prices absent
- **WHEN** neither price is configured
- **THEN** usage reporting still works, with no dollar amounts anywhere

### Requirement: Append-only per-world usage log

For every completed provider call the engine SHALL append exactly one JSON line to the world's
`usage.jsonl` recording the outcome, the frame number when one was written, the token split and
computed cost when known, and the error message on failures. The log is append-only runtime
data like frame history: no command rewrites or deletes it.

#### Scenario: Successful frame tick is logged
- **WHEN** a tick writes frame N and the provider reported usage
- **THEN** `usage.jsonl` gains one line with outcome `frame`, frame N, the token split, and the
  cost when prices are configured

#### Scenario: Stand-still tick is logged
- **WHEN** a tick's model output is unusable and the world stands still
- **THEN** `usage.jsonl` gains one line with outcome `stood-still`, null frame, and the token
  split — the billed call is not invisible

#### Scenario: Provider failure is logged without usage
- **WHEN** a provider call fails (timeout, HTTP error, unusable response)
- **THEN** `usage.jsonl` gains one line with outcome `error` and the error message, without
  token counts

#### Scenario: Pre-provider failures are not logged
- **WHEN** a tick is refused before any provider call (fork collision, missing genesis prompt)
- **THEN** `usage.jsonl` is unchanged

#### Scenario: Stand-still and errors carry null usage
- **WHEN** a stand-still tick or a failed call is logged
- **THEN** the line records outcome `stood-still` with null frame and its token split, or
  outcome `error` with null tokens and the error message

### Requirement: Enriched per-tick usage line

Each tick SHALL print one usage line summarising the call:
`[<world>] usage: <in> in / <out> out (<reasoning> reasoning) — $<cost>`. The reasoning part is
omitted when unknown, the cost part only when prices are configured; when the provider reports
no usage at all, no usage line is printed. The line replaces the previous bare
`provider usage: N tokens` line.

#### Scenario: Usage line with split and cost
- **WHEN** a tick reports 1016 in / 917 out with 3859 reasoning and prices are configured
- **THEN** the printed line is `[<world>] usage: 1016 in / 917 out (3859 reasoning) — $<cost>`

#### Scenario: No usage reported
- **WHEN** the provider response contains no usage object
- **THEN** no usage line is printed and the tick still proceeds normally

### Requirement: Cost summary verb

`ascii-we cost <world>` SHALL summarise the world's usage log without requiring a config file:
for the last 24 hours and for all time — tick count (frames written, stood-stills, errors),
tokens, total cost when recorded, and average cost per written frame when frames and costs
exist. A world with no usage log SHALL report that no usage has been recorded yet and exit 0.

#### Scenario: Summary over a used world
- **WHEN** `cost <world>` runs on a world with logged ticks
- **THEN** the output shows last-24h and all-time token/cost totals with tick counts and a
  per-frame average

#### Scenario: Fresh world
- **WHEN** `cost <world>` runs on a world with no `usage.jsonl`
- **THEN** the output states no usage has been recorded yet and the command exits 0
