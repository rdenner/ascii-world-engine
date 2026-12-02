# Design

## Context

`compose_request` (src/tick.rs) already sends the last `CHRONICLE_WINDOW` (5) chronicle lines
— the ledger work is a theme knob on that constant, not a new mechanism. The sanitiser
(src/sanitize.rs) strips ``` fences and locks the grid; the blocks protocol must slot in
ahead of it. Cost measurement landed first (add-cost-reporting) so this change's token
effects are measurable from day one.

## Goals / Non-Goals

**Goals:**
- Bounded, validating, model-authored memory: the model names what it built; the engine
  checks, stores, and feeds it back.
- Zero regression risk to the grid contract: the blocks fence is handled before sanitisation
  and any lexicon failure is non-fatal.

**Non-Goals:**
- Engine-side composition, grid diffs, RLE (proposal's out-of-scope list).
- Semantic search or embeddings — the legend is a flat, capped list.

## Decisions

1. **Fence marker `~~~blocks`, not ``` fences.** Triple-tilde never collides with grid art:
   a water row is 80 tildes, never the literal text `~~~blocks`; ``` fences stay reserved
   for the model's code-fence habit, which strip_fences already handles. The closer is a
   trimmed line of only tildes (≥3) — an unclosed fence is tolerated (section runs to the
   end). Both `~~~blocks` and ```` ```blocks ```` openers are accepted.

2. **Entry grammar, deliberately forgiving.** Non-indented line = entry header
   (`name — description`; the dash may be `—`, `--`, or `:`, and a bare name is legal);
   indented lines = stencil rows (trimmed end, capped). Everything invalid is skipped
   silently — the model's art is the contract, the lexicon is a bonus.

3. **Upsert by name with LRU-cap eviction (24 blocks).** The lexicon is current-state, not
   history: frames are immutable, the lexicon is not. Eviction by `last_updated` keeps the
   prompt bounded (~300–1000 input tokens at worst); the cost log will show whether the
   legend pays for itself. Cap is a const, not config — revisit if worlds outgrow it.

4. **Legend text tells the model what the shapes mean, not where they are.** Positions
   change every tick; only identity is stable. The legend says "keep, move, or grow these;
   don't re-list them".

5. **Blocks are parsed after the frame is written, before display.** A stand-still or a
   failed `append_frame` leaves the lexicon untouched — memory only ever reflects worlds
   that actually advanced.

6. **`chronicle_window` as an optional `Theme` field** (default 5 = today's
   `CHRONICLE_WINDOW`), engine clamp ≥0. Shipped themes set 10. Committed, because themes
   are the committed surface.

7. **Corrupt `lexicon.toml` → warn, rename aside, start empty.** A hand-edited file must not
   freeze a world (stand-still philosophy applies to the engine, not to advisory memory).

8. **Bootstrap invitation while the lexicon is empty** (added 2026-12-02 after manual
   verification, tasks 4.2). Two real Inceptron ticks ignored the bare fence mention in the
   standard instruction — an optional protocol at the end of a long prompt with no example
   and no precedent does not get used. Fixes: (a) the instruction carries a minimal inline
   example; (b) ordinary prompts on an empty-lexicon world add a one-line invitation
   ("register one or two recurring structures this tick") right after the chronicle ledger.
   The invitation disappears once the legend exists. Genesis stays bare.

## Risks / Trade-offs

- [Model starts padding replies with fences or commentary] → sanitisation ignores everything
  after the grid today; the blocks extraction only recognises a literal `~~~blocks` opener.
- [Legend inflates input tokens] → capped at 24 blocks; `add-cost-reporting` measures the
  net effect per tick (input split is now visible).
- [Model redefines a block every tick, churning stencils] → upsert keeps one entry per name;
  churn is bounded by the cap and visible in the file's `last_updated`.
- [Two worlds could drift in protocol interpretation] → the protocol lives in the engine's
  standard instruction, shared by all themes.

## Migration Plan

None: `lexicon.toml` files start absent (empty lexicon), the theme knob defaults to today's
behaviour, and the fence is optional in replies. Rollback = revert commit; leftover
`lexicon.toml` files are inert.

## Open Questions

None — the empirical one (does the legend actually cut reasoning tokens?) is a measurement,
not a decision, and the cost log answers it after a few ticks.
