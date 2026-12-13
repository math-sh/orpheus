# Orpheus

A development environment for AI coding agents. Each task runs an agent (Claude Code,
Codex or a plain terminal) in its own git worktree, a kanban board shows which ones are
waiting for you, and the bots you create can talk to each other.

> Early stage, Linux only. The interface is currently in Portuguese.

## Requirements

- Linux with the [Tauri system dependencies](https://tauri.app/start/prerequisites/)
- A recent stable Rust toolchain (edition 2024) and Node.js
- `git`, plus [Claude Code](https://docs.claude.com/en/docs/claude-code) and/or [Codex](https://github.com/openai/codex) on your `PATH`
- Optional: [`gh`](https://cli.github.com/) to merge pull requests, `libayatana-appindicator` for the tray icon

## Running

```sh
cd app
npm install
npm run tauri dev
```

## Layout

| Folder | Contents |
|---|---|
| `crates/orpheus-core` | agents, terminals, hooks, worktrees, bots and messages |
| `crates/orpheus-cli` | the `orpheus` CLI used by the agents |
| `app/` | Tauri window and React interface |
| `design/` | v2 identity tokens and sprites |

## How it works

- Agent states come from the agent's own hooks, passed in through `--settings`, so your user configuration is never touched.
- There are no built-in bots: create yours on the Bots screen. Each one lives in `~/.orpheus/bots/<name>/` (`bot.json`, `SOUL.md`, `MEMORY.md`). Deleting a bot moves its folder to `~/.orpheus/bots-excluidos/`.
- Claude's permission requests and questions can be answered on the card or on the agent screen, and the terminal dialog keeps working. Codex and plain terminals are answered in the terminal only.
- "Approve and merge" uses `gh pr merge` when there is an open pull request. Otherwise it runs `git merge --no-ff` into the branch the worktree was created from, and aborts the merge on conflict.
- Worktrees live in `~/.orpheus/worktrees/` and the database in `~/.local/share/orpheus/`.
- `ORPHEUS_HOME=<folder>` keeps everything inside a single folder.
- Without `libayatana-appindicator` the app runs with no tray icon.

## Shortcuts

| Keys | Action |
|---|---|
| `Ctrl N` | new task |
| `Ctrl K` | search |
| `Alt N` | jump to the agent that has been waiting the longest |
| `Alt B` | board |

## Messaging

From inside an agent:

```sh
orpheus send --to bot:<name> --type question --subject "..." --body "..."
orpheus send --to bot:<name> --type handoff --worktree my-branch --body-file PLAN.md
orpheus ls
```

## Tests

```sh
cargo test && cargo clippy --workspace --all-targets -- -D warnings
cd app && npm test && npm run build
```

End-to-end smoke tests run against the real Claude Code and count towards your plan usage.
The folder you pass must be trusted and outside any git repository:

```sh
cargo build -p orpheus-cli && cargo run --example smoke -- <folder>
cargo run --example smoke_question -- <folder>
```

## Not there yet

- Agents that survive closing the window (closing the app currently stops all of them).
- Resuming conversations after a restart.
- Orchestrator mode, races, spend tracking and a mobile app.
- Windows and macOS.
