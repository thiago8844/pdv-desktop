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

Telas: liberação do computador, login (usuário e senha), abertura do caixa (`src/features/caixa`), PDV (`src/features/pdv`), venda em dinheiro (`src/features/venda`) e configurações (`src/features/configuracoes`, só gerente).

Caixa: um por computador (`src-tauri/src/caixa.rs`). Quem entra depois continua o caixa aberto. A abertura passa pela fila de envio (`src-tauri/src/fila.rs`): fica gravada no banco e sai para `POST /operacoes/lote` em ordem. A sessão do operador fica só na memória do núcleo.

Configurações do PDV: ficam só neste computador (`src-tauri/src/configuracao.rs`), com as mesmas opções do web. O núcleo confere a permissão de gerente em cada leitura e gravação.

A interface não fala com a API nem com o banco: chama comandos do Rust.
Em desenvolvimento a chave de liberação pode apontar para um endereço `http`; no build final só `https`.

Catálogo: baixado de `GET /catalogo` para o banco local (`src-tauri/src/catalogo.rs`), com o cursor gravado na mesma transação. Venda: `src-tauri/src/venda.rs` busca no catálogo local, refaz as contas em inteiros (preço em 1/100.000, quantidade em milésimos, total em centavos) e grava `venda.registrar` na fila; a tela só mostra o total.

Caixa: o saldo da gaveta é derivado da fila (abertura + vendas em dinheiro + suprimentos − sangrias, sem as operações recusadas) em `caixa.rs`; sangria, suprimento e fechamento viram `caixa.sangria`, `caixa.suprimento` e `caixa.fechar`, presos ao caixa aberto. Só quem abriu o caixa ou um administrador movimenta e fecha, como no servidor. As contas em inteiros ficam em `dinheiro.rs`.
