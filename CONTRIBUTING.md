# Contributing to ASCII World Engine

Thanks for your interest in the project. This is a small, opinionated codebase with a
deliberate set of constraints — reading the short notes below first will save you a round trip.

## Ground rules

- [`AGENTS.md`](AGENTS.md) is the repository-wide rulebook (it applies to humans too). World and
  theme conventions live in [`worlds/AGENTS.md`](worlds/AGENTS.md), and
  [`openspec/config.yaml`](openspec/config.yaml) holds the hard constraints.
- Never commit secrets. `config.toml` is gitignored; API keys are resolved from the environment
  via `api_key_env` — never inlined in configs, tests, or logs.
- World runtime state (`worlds/*/history/`, `HEAD`) is data, not source. Only `theme.toml` files
  are committed.

## Architecture constraints

- One blocking binary (`ascii-we`): no async runtime, no new dependencies without prior
  agreement.
- The grid is locked at 80×24 in the engine. Never trust external dimensions — sanitise, then
  pad/truncate.
- Frames are **immutable**: no code path may modify or delete an existing
  `worlds/*/history/NNNNNN.txt`, and the fork guard (refuse to write when the next frame number
  exists) is a spec requirement, not an optimisation opportunity.

## Before you open a PR

```bash
cargo test            # the gate: 0 failed, 0 filtered
cargo fmt
cargo clippy
```

- Every bugfix ships a regression test that fails without the fix.
- Never weaken, skip, filter, or delete existing tests to make a run green.
- Pure logic (sanitiser, frame numbering, HEAD resolution, fork guard) gets exhaustive unit
  tests; provider/network behaviour is verified manually, never by hardcoding keys in tests.

## Workflow

Larger changes are planned and tracked under [`openspec/`](openspec/) — proposals, specs, and
tasks live there. If your change touches behaviour, check whether an existing spec covers it or
propose the change first in an issue.

Keep PRs focused: one change, its tests, and the matching `tasks.md` checkbox updates.

## Releasing

Releases are automated (`.github/workflows/release.yml`): pushing a `v*` tag runs the quality
gates, builds an Apple Silicon macOS binary, and publishes a GitHub Release with
auto-generated notes, a tarball, and a SHA256 checksum.

1. Bump `version` in `Cargo.toml`, then run `cargo check` so `Cargo.lock` follows.
2. Commit: `git commit -am "chore: release v0.1.0"`.
3. Tag and push: `git tag v0.1.0 && git push origin main v0.1.0`.

The tag version must match `Cargo.toml` — the release workflow fails otherwise. A tag whose
commit fails the gates never produces a release.
