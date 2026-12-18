# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What exists today

AgentWorkspace is a planned single-user web studio, a personal AI consulting office on top of the Tuzygent CLI: an intake agent talks with the owner, then a multi-step workflow produces a business analysis and strategy options, checked by a Reviewer and finally accepted by the owner. `BUSINESS.md` (Vietnamese) holds the agreed business requirements; `FUNCTIONS.md` breaks them into numbered system functions (`CN-xx`), use cases, output templates and data; `PLAN.md` is the source of truth for architecture, milestones and acceptance criteria. When they differ, the order of precedence is BUSINESS, then FUNCTIONS, then PLAN. Read all three before implementing.

- `demo/index.html` is a clickable reference for the six screens in `BUSINESS.md`, with simulated data and `CN-xx` labels from `FUNCTIONS.md`. New UI follows `BUSINESS.md`.
- `server/` (Rust, Axum, SQLite) implements milestones 1 to 6. `web/` (React, TypeScript, Vite) holds the token screen and the six screens of `BUSINESS.md` (case list, chat, progress, documents, inputs, team) and is served by the server from `web/dist`. See [server/README.md](server/README.md) for setup, API routes, tests and scope.
- `tuzygent/` is a separate project with its own git repository. It may be modified.

## Commands

```bash
# build agent-ctl; binary lands in tuzygent/target/release/
(cd tuzygent && cargo build --release -p agent-cli)

# checks that tuzygent CI runs; use after changing it
(cd tuzygent && cargo fmt --all -- --check)
(cd tuzygent && cargo clippy --workspace --all-targets --locked -- -D warnings)
(cd tuzygent && cargo test --workspace --locked)
(cd tuzygent && python3 harness/test_backlog_format.py && python3 harness/test_version_policy.py)

git -C tuzygent status      # tuzygent changes are tracked here, not in the root repo
```

## Tuzygent boundary

Changes to `tuzygent/` are allowed. The server is still to depend only on the public `agent-ctl` CLI, invoked at a configured path with arguments passed directly. The first release uses `run` and `engines`; persona data is passed with `--agent-id` and `--persona-path`; the `--agent-id` value must equal the ID inside that agent's profile. CLI behavior that PLAN.md lists as unverified (milestone 0) should be checked in a temporary workspace rather than assumed.

Studio defaults to Claude and supports Antigravity when selected. Pass the Studio `--engines-config` to both `agent-ctl engines` and `agent-ctl run`. Pass the selected `--engine` explicitly to `run`. For Antigravity, check sign-in with `spike/moc-0/dang-nhap-agy-sandbox.sh --status` and run whole tasks with `--single-step` in Bubblewrap. Antigravity's terms (checked 2026-12-11) allow calling the unmodified `agy -p` as a tool or subagent from another harness. They forbid using Antigravity credentials (OAuth tokens) in other software, modifying or bypassing its runtime, using it as a raw model proxy for an external agent loop, and sharing an account across users. Keep the dedicated Antigravity login directory scoped to its own sandbox and add an `engines` list to each new `mount_credentials` entry. For planning and remediation, Tuzygent hands off whole tasks to Antigravity. The built-in critic and refiner use other engines.

## Language

UI copy and project docs are in Vietnamese.
