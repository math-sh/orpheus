<img src="app/src-tauri/icons/icon.png" width="200" height="200" align="right" alt="Orpheus logo">

# Orpheus

[![License: MIT](https://img.shields.io/github/license/nahtanpng/orpheus)](LICENSE) [![Platform: Linux](https://img.shields.io/badge/platform-Linux-informational)](#installation)

_Step in when it's your turn._

Orpheus is a free, open-source desktop workspace for AI coding agents on Linux. Each task runs Claude Code, Codex or a plain terminal, in its own git worktree if you want. A kanban board shows which ones are waiting for you, the bots you create can talk to each other, and agents keep running when you close the window.

> Early stage, Linux only.

**English** · [Português](README.pt-BR.md)

[Build from source](#installation) · [User guide](docs/guide.md) · [Roadmap](ROADMAP.md)

![The Orpheus board with made-up tasks in the Your turn, Working, Done and Idle columns](docs/images/board.png)

## At a glance

- **See who needs you:** Cards are grouped into Your turn, Working, Done and Idle. Answer permission requests and questions from the card, or jump to the agent that has been waiting the longest.
- **One branch per task:** Give each task its own git worktree, prepared by the project's `.orpheus.toml`, and start it from a prompt or a GitHub issue.
- **Review and ship:** Comment on the diff, open a pull request, send failing checks and review comments back to the agent, then approve and merge.
- **Chat or terminal:** Read a Claude task as a conversation or as its terminal, in the same session; a finished task keeps its history.
- **Agents that work together:** Create bots with their own instructions and memory, let a coordinator split a task between workers, or race 2 to 4 agents on the same task.
- **Run without watching:** Schedule prompts as automations, and let Auto-fix CI send new failures to the agent.
- **Know what you spend:** Estimated spend per task, bot and project, your Claude and Codex plan limits, and a mode that saves tokens.

## Installation

There are no published releases or packages yet, so build Orpheus from source. You need:

- Linux with the [Tauri system dependencies](https://tauri.app/start/prerequisites/)
- A recent stable Rust toolchain (edition 2024) and Node.js 22.12 or later
- `git`, plus [Claude Code](https://docs.claude.com/en/docs/claude-code) and/or [Codex](https://github.com/openai/codex) on your `PATH`
- Optional: [`gh`](https://cli.github.com/) for issues and pull requests, `libayatana-appindicator` for the tray icon

```sh
git clone https://github.com/nahtanpng/orpheus.git
cd orpheus/app
npm install
npm run tauri build -- --no-bundle
../target/release/orpheus-app
```

See the [installation guide](docs/guide.md#installation) for first-launch setup, updates and where your data is kept.

## Documentation

- [Features](docs/guide.md#features)
- [Usage](docs/guide.md#usage)
- [Bots and messaging](docs/guide.md#bots-and-messaging)
- [Keyboard shortcuts](docs/guide.md#keyboard-shortcuts)
- [Configuration](docs/guide.md#configuration)
- [Troubleshooting](docs/guide.md#troubleshooting)
- [Limitations](docs/guide.md#limitations)

## Contributing

Want to help build Orpheus? The [contributing guide](CONTRIBUTING.md) covers local setup, the project layout, tests and pull requests.

## Support

Found a bug or have an idea? [Open an issue](https://github.com/nahtanpng/orpheus/issues/new).

## License

Copyright © 2026 Nathan Ferreira. Licensed under the [MIT License](LICENSE). The agent icons come from [Lobe Icons](https://github.com/lobehub/lobe-icons), also MIT ([notice](app/src/assets/agents/LICENSE)); the brands are trademarks of their owners.
