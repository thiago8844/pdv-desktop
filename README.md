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

Telas: liberação do computador, login (usuário e senha), abertura do caixa (`src/features/caixa`), PDV (`src/features/pdv`), venda com formas de pagamento (`src/features/venda`) e configurações (`src/features/configuracoes`, só gerente).

Caixa: um por computador (`src-tauri/src/caixa.rs`). Quem entra depois continua o caixa aberto. A abertura passa pela fila de envio (`src-tauri/src/fila.rs`): fica gravada no banco e sai para `POST /operacoes/lote` em ordem. A sessão do operador fica só na memória do núcleo.

Configurações do PDV: ficam só neste computador (`src-tauri/src/configuracao.rs`), com as mesmas opções do web. O núcleo confere a permissão de gerente em cada leitura e gravação.

A interface não fala com a API nem com o banco: chama comandos do Rust.
Em desenvolvimento a chave de liberação pode apontar para um endereço `http`; no build final só `https`.

Catálogo: baixado de `GET /catalogo` para o banco local (`src-tauri/src/catalogo.rs`), com o cursor gravado na mesma transação. Venda: `src-tauri/src/venda.rs` busca no catálogo local, refaz as contas em inteiros (preço em 1/100.000, quantidade em milésimos, total em centavos) e grava `venda.registrar` na fila; a tela só mostra o total.

Pagamento (`venda.rs`): a venda aceita uma ou mais formas do catálogo (dinheiro, cartão, débito e Pix; boleto e cheque ficam de fora por dependerem de emissão no servidor). Condição de uma parcela é à vista: parcela quitada hoje. Mais de uma parcela é venda a prazo (só com "permitir venda a prazo"): parcelas em aberto, a primeira no mês seguinte e as outras de mês em mês, com o centavo que sobra na última. A soma das formas precisa fechar os itens; o acréscimo da condição soma ao total e a taxa só entra em `valor_receber`. O troco sai só da parte em dinheiro. `previa_da_venda` devolve as contas para a tela, que não calcula acréscimo.

Cliente (`cliente.rs`, `ClienteDaVenda.tsx`): a busca (`GET /clientes`, mínimo de 3 caracteres) só funciona com conexão, porque o terminal não guarda cadastro de clientes. O cadastro mínimo (nome e CPF/CNPJ opcional) entra na fila como `cliente.registrar` e vale offline: a venda cita `cliente_operacao` e passa a depender dele em `depende_de`. `exigir_cliente` e `exigir_cliente_saldo_aberto` são conferidos no núcleo.

Clientes fora da venda (`ClientesDoPdv.tsx`, botão "Clientes" no cabeçalho e na tela de abrir o caixa): cadastro com nome e CPF/CNPJ opcional (o contrato do servidor não aceita mais campos), lista dos cadastros feitos neste computador com a situação de cada envio (aguardando, enviado ou recusado, com o motivo do servidor, via `cliente::cadastros`) e consulta dos clientes da empresa (precisa de conexão). O CPF/CNPJ tem os dígitos verificadores conferidos no núcleo, também no cadastro de dentro da venda.

Atalhos de teclado (`src/features/atalhos`): a tabela única está em `mapa.ts` (tecla, rótulo e grupo de cada atalho); ela alimenta a ajuda (F1), a barra do rodapé e as teclas desenhadas nos botões. Quem executa a ação é o componente dono dela, com `useAtalho(id, manipulador)`; o `AtalhosProvider` tem um único ouvinte de teclado, que entrega ao último registrado, segura todos os atalhos enquanto houver diálogo ou lista aberta (só `emDialogo` passa), deixa teclas soltas (Delete, setas, +, -) fora dos campos de texto e impede F5, Ctrl+R e afins de recarregar a venda no aplicativo instalado. Letras e dígitos valem pela posição da tecla (`code`), por causa do Alt no macOS e dos teclados ABNT2. Na venda: F2 busca, F3 quantidade, F4 cliente, F5 vendedor, F6/F7 desconto do item/da venda, F8 observação, F9 combinar formas, F10 dinheiro recebido, F12 ou Ctrl+Enter finaliza, Alt+1..9 forma de pagamento, Alt+P parcelas, setas/Delete/+/- no item selecionado, Ctrl+Delete limpa a venda (com confirmação) e Alt+V/C/S/U/F abrem vendas, clientes, sangria, suprimento e fechamento. No campo de busca, `3*código` vende três unidades, ↑ ↓ Enter escolhem da lista e o Enter espera a resposta da busca (o leitor termina com Enter antes de a lista chegar). O leitor de código de barras também vale com o foco fora do campo. Para mudar uma tecla basta mexer em `mapa.ts`; um teste garante que não há combinações repetidas nem teclas do sistema.

Cancelamento (`cancelamento.rs`, `VendasDoCaixa.tsx`): só vendas do caixa aberto. Vira `venda.cancelar` (`venda` = id da operação da venda, `motivo`) preso ao caixa e à venda. Pode cancelar o administrador, ou o operador com a permissão `cancelar_venda` (que já embute `operador_pode_cancelar`) nas próprias vendas. A venda cancelada deixa de entrar no saldo da gaveta e na contagem de vendas. O servidor recusa (`conflito`) venda com nota fiscal ou alterada pelo web.

Desconto, vendedor e observação: desconto por item e no total, em reais (`5,00`) ou percentual (`10%`); vale o menor limite entre o PDV (`desconto_maximo_percentual`) e o operador, e só com `permitir_desconto` e a permissão `aplicar_desconto`. A venda sai com `desconto` por item e `desconto_adicional`, e as formas de pagamento cobrem o que sobra (`totais_da_venda`). Vendedor vem do catálogo (`vendedor_id`) e a observação aceita até 255 caracteres.

Saldo de estoque: `GET /estoque/saldos` é baixado junto do catálogo (tabela `saldo`) e só informa na busca e no carrinho; quem decide se a venda cabe é o servidor. A reserva de estoque (`POST /reservas-estoque`, modo "com conferência") não foi feita.

Comprovante (`Comprovante.tsx`, `index.css`): 80 mm, sem valor fiscal, impresso pelo diálogo de impressão do sistema (`window.print`). `impressao.comprovante` manda: DESATIVADO, ao clicar, ou AUTOMATICA. Impressora térmica ESC/POS e gaveta não estão ligadas.

Caixa: o saldo da gaveta é derivado da fila (abertura + vendas em dinheiro + suprimentos − sangrias, sem as operações recusadas) em `caixa.rs`; sangria, suprimento e fechamento viram `caixa.sangria`, `caixa.suprimento` e `caixa.fechar`, presos ao caixa aberto. Só quem abriu o caixa ou um administrador movimenta e fecha, como no servidor. As contas em inteiros ficam em `dinheiro.rs`.

Teste contra o servidor de verdade: `servidor_real_vende_cancela_e_fecha_o_caixa` (em `testes.rs`, marcado `#[ignore]`) ativa o computador, entra, baixa o catálogo, abre o caixa, vende (dinheiro, desconto, cartão em 2x, cliente novo e existente), cancela, faz sangria, envia a fila e fecha. Precisa de um código de ativação novo a cada rodada (`php artisan pdv:terminais codigo --tenant=<id> --caixa=<codigo> --substituir`, que revoga o computador anterior do caixa) e de um servidor com a branch `feature/api-pdv-desktop`: `PDV_URL=http://dev.localhost:8000 PDV_CODIGO=XXXX-XXXX PDV_EMAIL=... PDV_SENHA=... cargo test --offline servidor_real -- --ignored --nocapture`. Grava vendas, cliente e caixa de verdade no tenant.
