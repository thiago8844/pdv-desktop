# PDV ClickFinanças (desktop)

Tauri 2, React, TypeScript e Tailwind. Produto: `docs/especificacao-pdv-desktop.md`. API: `docs/api-pdv/README.md`.

```bash
pnpm tauri dev                  # aplicativo em desenvolvimento
pnpm test                       # testes da interface
pnpm build                      # checagem de tipos e build da interface
cd src-tauri && cargo test      # testes do núcleo
```

## Organização

| Pasta | Conteúdo |
|---|---|
| `src/app` | rotas e provedores |
| `src/features/<assunto>` | telas e consultas de cada assunto |
| `src/components/ui` | componentes do shadcn |
| `src/lib/comandos.ts` | chamadas ao núcleo Rust |
| `src-tauri/src` | regras, banco local (SQLite), cofre e API |

Telas: liberação do computador, login (usuário e senha), PDV (`src/features/pdv`) e configurações (`src/features/configuracoes`, só gerente). A sessão do operador fica só na memória do núcleo.

Configurações do PDV: ficam só neste computador (`src-tauri/src/configuracao.rs`), com as mesmas opções do web. O núcleo confere a permissão de gerente em cada leitura e gravação.

A interface não fala com a API nem com o banco: chama comandos do Rust.
Em desenvolvimento a chave de liberação pode apontar para um endereço `http`; no build final só `https`.
