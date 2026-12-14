# Contribuindo com o Orpheus

<p>
  <a href="CONTRIBUTING.md">English</a> · <b>Português</b>
</p>

Obrigado por ajudar o Orpheus. Este guia explica como rodar o Orpheus a partir do código, rodar os testes e enviar um pull request.

Para reportar um bug ou sugerir um recurso, [abra uma issue](https://github.com/nahtanpng/orpheus/issues/new).

## Estrutura do projeto

| Pasta | Conteúdo |
|---|---|
| `crates/orpheus-core` | agentes, terminais, hooks, worktrees, bots, mensagens e o daemon |
| `crates/orpheus-cli` | a CLI `orpheus` usada pelos agentes |
| `app/` | janela Tauri e interface em React |
| `design/` | tokens e sprites da identidade v2 |
| `site/` | landing page (React, Tailwind CSS, Vite) |

## Ambiente de desenvolvimento

Você precisa do mesmo que para [compilar a partir do código](README.pt-BR.md#instalação).

```sh
cd app
npm install
npm run tauri dev             # roda em modo de desenvolvimento
npm run tauri build           # gera o AppImage e o .deb em target/release/bundle/
```

Para uma build de desenvolvimento não mexer nas suas tarefas e bots, dê a ela uma pasta própria:

```sh
ORPHEUS_HOME=~/.orpheus-dev npm run tauri dev
```

Só uma janela do Orpheus roda por vez, então feche a outra antes.

## Testes

```sh
cd app && npm install && npm test && npm run build && cd ..
cargo test
cargo clippy --workspace --all-targets -- -D warnings
```

Os smoke tests de ponta a ponta usam o Claude Code de verdade e contam no uso do seu plano. A pasta que você passar precisa ser confiável e estar fora de qualquer repositório git:

```sh
cargo build -p orpheus-cli && cargo run --example smoke -- <pasta>
cargo run --example smoke_question -- <pasta>
```

## Design

A interface só tem tema escuro, e o âmbar significa apenas "sua vez". Leia o [design/README.md](design/README.md) (em inglês) antes de mudar a aparência de algo.

## Pull requests

- Mantenha cada pull request pequeno e focado em uma mudança.
- Use um título no estilo [Conventional Commits](https://www.conventionalcommits.org/pt-br), `tipo: resumo`, por exemplo `feat: …` ou `fix: …`, em inglês.
- Não há CI, então rode os testes e o Clippy acima antes de abrir o pull request.
- Se a mudança aparece para o usuário, atualize o `README.md` e o `docs/guide.md`, e as versões em português.

## Licença

Ao contribuir, você concorda que suas contribuições sejam licenciadas sob a [Licença MIT](LICENSE), a mesma do Orpheus.
