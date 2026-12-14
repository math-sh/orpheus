# Contributing to Orpheus

<p>
  <b>English</b> · <a href="CONTRIBUTING.pt-BR.md">Português</a>
</p>

Thanks for helping out with Orpheus. This guide covers how to run Orpheus from source, run the tests, and send a pull request.

To report a bug or suggest a feature, [open an issue](https://github.com/nahtanpng/orpheus/issues/new).

## Project layout

| Folder | Contents |
|---|---|
| `crates/orpheus-core` | agents, terminals, hooks, worktrees, bots, messages and the daemon |
| `crates/orpheus-cli` | the `orpheus` CLI used by the agents |
| `app/` | Tauri window and React interface |
| `design/` | v2 identity tokens and sprites |
| `site/` | landing page (React, Tailwind CSS, Vite) |

## Development setup

You need what [building from source](README.md#installation) needs.

```sh
cd app
npm install
npm run tauri dev             # run in development mode
npm run tauri build           # build the AppImage and .deb into target/release/bundle/
```

To keep a development build away from your own tasks and bots, give it a folder of its own:

```sh
ORPHEUS_HOME=~/.orpheus-dev npm run tauri dev
```

Only one Orpheus window runs at a time, so quit the other one first.

## Tests

```sh
cd app && npm install && npm test && npm run build && cd ..
cargo test
cargo clippy --workspace --all-targets -- -D warnings
```

End-to-end smoke tests run against the real Claude Code and count towards your plan usage. The folder you pass must be trusted and outside any git repository:

```sh
cargo build -p orpheus-cli && cargo run --example smoke -- <folder>
cargo run --example smoke_question -- <folder>
```

## Design

The interface has a dark theme only, and amber means only "your turn". Read [design/README.md](design/README.md) before changing how things look.

## Pull requests

- Keep each pull request small and focused on one change.
- Title it in the [Conventional Commits](https://www.conventionalcommits.org) style, `type: summary`, for example `feat: …` or `fix: …`.
- There is no CI, so run the tests and Clippy above before you open the pull request.
- If the change is visible to users, update `README.md` and `docs/guide.md`, and their Portuguese versions.

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE), the same license as Orpheus.
