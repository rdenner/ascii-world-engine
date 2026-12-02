# AGENTS

Notes for AI coding agents working in this repository (OpenCode, Claude, Copilot, …).

## Operating model

- Development runs directly on the owner's Mac. There is no sandbox.
- Never install anything on the host without the owner's explicit approval: no Homebrew
  packages, no global installs (`cargo install`, `npm -g`, `pip install`), no applications or
  binaries dropped into `PATH` directories. Normal development dependencies are allowed: crates
  fetched by `cargo build`/`cargo test` (registry cache under `~/.cargo`), and tool scaffolding
  the owner explicitly requests (e.g. `npx openspec`).
- Never create, modify, or delete files outside this repository directory — no dotfiles, shell
  configs, other projects, or system paths. Documented exceptions: tool-managed caches written
  by standard builds (`~/.cargo`, `~/.agents/skills` maintained by `openspec init/update`).
  Anything else outside the repo requires owner approval.
- Before committing or pushing, check `git status` and verify nothing unintended is staged.

## Git hygiene

- Never commit credentials, API keys, tokens, or `.env` files. `INCEPTRON_API_KEY` lives in the
  environment only; engine config resolves keys via `api_key_env`, never inline values.
- `config.toml` is gitignored; `config.example.toml` is the committed reference. World runtime
  state (`worlds/*/history/`, `HEAD`, `current.png`) is gitignored data — only `theme.toml`
  files are committed. `worlds/*/history/` never enters git, GitHub, or logs.
- Before every push, inspect the diff and commits for token-shaped values and key material.
- Treat a leaked secret as compromised: tell the owner immediately and rotate/revoke it.

## Rust discipline

- One blocking binary, `ascii-we`. No async runtime, no tokio — blocking `reqwest` is a decided
  constraint (openspec/config.yaml). Do not introduce `unsafe`, threads beyond `std::thread`
  sleep, or new deps without owner approval.
- The grid is locked in the engine (default 80×24): never trust model output dimensions
  anywhere — sanitise, then pad/truncate to exactly rows × cols.
- Frames are immutable: no code path may modify or delete an existing
  `worlds/*/history/NNNNNN.txt`. The fork guard (refuse when the next number exists) is a spec
  requirement, not an optimisation opportunity.
- `cargo fmt` and `cargo clippy` clean before you report work done; `cargo test` is the gate.
- Do not read or grep `target/`; use command summaries, not raw build output.

## Tests

- Never weaken, skip, filter, or delete tests to make a run green.
- Every bugfix ships a regression test that fails without the fix.
- Sanitiser, frame numbering, HEAD resolution, and the fork guard are pure logic — cover them
  exhaustively with unit tests; do not rely on manual provider runs for them.
- Provider/network behaviour is verified manually against Inceptron (real key from the
  environment) and Ollama (local) per the change tasks; never hardcode keys in tests.
- A run is only green when `cargo test` reports 0 failed and 0 filtered-out tests.

## OpenSpec workflow

- `openspec/` is the source of truth; hard constraints live in `openspec/config.yaml`, project
  background in `openspec/project.md` — read both for planning and implementation.
- Planning creates change artifacts only: `proposal.md`, `specs/**/spec.md`, `design.md`,
  `tasks.md` as applicable. Use `.opencode/commands/plan.md` for planning sessions.
- At the plan→build handoff, start a fresh session and give it only the OpenSpec change path
  (`Implement OpenSpec change openspec/changes/<name>/`). Do not carry exploration or planning
  chat into implementation.
- Keep implementation changes focused on the change's `tasks.md`; update task checkboxes
  immediately as work completes.
- `openspec validate <change> --strict` must pass before a change is archived; the skills under
  the `openspec-*` names (propose/apply/update/archive/sync/explore) drive the workflow.

### GitHub issues

- One GitHub issue per OpenSpec change (not per task); the body links
  `openspec/changes/<name>/` and carries the tasks checklist.
- Show the draft (title, labels, body) to the owner and wait for approval before creating;
  create only in the repository matching `git remote get-url origin`.
- `openspec/` is the source of truth: update `tasks.md` first, then the issue.
- When a change is archived, close its issue and reference the archive commit.

## Context efficiency

- Batch related edits and feedback into one turn when possible. Prefer whole-file or multi-file
  edits over repeated small nudges.
- Delegate search-heavy, detail-only investigations to the `explore` subagent. It should return
  paths and a concise conclusion, not repository excerpts.
- Do not read `target/`, `Cargo.lock` diffs, or verbose build/test logs. Summarize failures
  with `cargo test`/`cargo clippy` output, not raw compiler dumps.
- Keep one model and reasoning effort for an entire session. Switches and long pauses can force
  fresh cache reads.
- Do not use compaction as a substitute for short planning/build handoffs. End sessions when
  work is complete.

## Scoped instructions

- Repository-wide rules live here.
- World/theme conventions live in `worlds/AGENTS.md` and load only for work below `worlds/`.
- Project constraints also live in `openspec/config.yaml` and `openspec/project.md`; read them
  for planning and implementation where applicable.
