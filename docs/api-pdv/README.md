# API do PDV desktop — referência (`/api/pdv/v1`)

Protocolo `1`. Esta versão cobre **liberação do terminal, login do operador, catálogo, saldos, clientes, envio da fila, reserva de estoque, documentos do servidor e NFC-e online**. A NFC-e em contingência local não existe ([o que falta](#o-que-ainda-não-existe)).

O desenho completo está no [plano da API](../../plans/2026-11-26-pdv-desktop-api.md). Onde os dois divergirem, vale este documento.

## Convenções

- **Endereço:** o domínio da empresa, por exemplo `https://minhaloja.exemplo.com.br/api/pdv/v1`. Cada empresa tem o seu; no domínio central a API responde `404`.
- **Formato:** JSON na ida e na volta. Envie `Content-Type: application/json`.
- **Protocolo:** envie `X-PDV-Protocolo: 1` em todas as rotas, menos em `GET /status`.
- **Datas:** ISO 8601 com fuso (`2026-11-26T18:30:00-03:00`).
- **Sem cookies:** a API não usa sessão nem CSRF. Ignore qualquer cookie recebido.

## Identidades e cabeçalhos

| Identidade | O que é | Como se apresenta | Validade |
|---|---|---|---|
| Terminal | Um caixa do tipo **Desktop** nas configurações do PDV | definido pela chave de liberação | permanente |
| Dispositivo | Uma instalação do aplicativo vinculada ao terminal | `Authorization: Bearer <token>` | token de 1 hora |
| Operador | A pessoa usando o caixa | `X-PDV-Operador: <token>` | token de 12 horas |

Um terminal tem no máximo um dispositivo ativo. O token do operador só vale no dispositivo em que foi emitido.

## Liberar um computador

No ClickFinanças, em **Configurações > PDV**:

1. **Adicionar caixa** e escolher o tipo **Desktop**.
2. **Salvar configurações**.
3. **Gerar chave** e **Copiar**.
4. Colar a chave no PDV desktop.

A chave vale **uma vez, por 10 minutos**. Gerar outra invalida a anterior. Para trocar de computador, use **Desvincular** e gere uma nova.

Caixas Web são usados só no navegador; caixas Desktop, só pelo aplicativo.

### Formato da chave

```
CFPDV1.<base64url de {"url":"https://minhaloja.exemplo.com.br","codigo":"K7QF-3MZP"}>
```

Sem `=` no final. O aplicativo lê o JSON, usa `url` como endereço da empresa e envia `codigo` em `POST /ativacoes`. Remova espaços e quebras de linha ao redor do texto colado. Se o prefixo não for `CFPDV1.`, recuse a chave. Aceite `url` sem HTTPS apenas em desenvolvimento.

## Primeiro uso

```
1. ler a chave colada         endereço e código
2. GET  /status               confere o endereço e o relógio
3. gerar o par de chaves Ed25519 no computador
4. POST /ativacoes            troca o código pelo dispositivo_id
5. POST /dispositivos/tokens  assina o pedido e recebe o token do dispositivo
6. GET  /terminal             dados do caixa, da empresa e opções do PDV
7. GET  /catalogo             produtos, formas de pagamento e vendedores
8. POST /sessoes              login do operador
9. POST /operacoes/lote       envia o que foi feito no caixa
```

Guarde a chave privada no cofre de credenciais do sistema operacional. Ela nunca é enviada.

Quando o token do dispositivo vencer, repita o passo 5. Quando o do operador estiver perto de vencer, use `POST /sessoes/renovar`.

## Rotas

| Método e rota | Autenticação | Resposta |
|---|---|---|
| `GET /status` | nenhuma | `200` |
| `POST /ativacoes` | código de ativação | `201` |
| `POST /dispositivos/tokens` | assinatura | `201` |
| `DELETE /dispositivos` | dispositivo | `204` |
| `GET /terminal` | dispositivo | `200` |
| `GET /operadores` | dispositivo | `200` |
| `GET /catalogo` | dispositivo | `200` |
| `GET /estoque/saldos` | dispositivo | `200` |
| `GET /clientes` | dispositivo e operador | `200` |
| `POST /sessoes` | dispositivo | `201` |
| `POST /operacoes/lote` | dispositivo | `200` |
| `GET /operacoes/{id}` | dispositivo | `200` |
| `POST /operacoes/quarentena` | assinatura (computador revogado) | `200` |
| `POST /terminais/estado` | dispositivo | `200` |
| `POST /reservas-estoque` | dispositivo e operador | `201` |
| `POST /reservas-estoque/{id}/renovar` · `/liberar` | dispositivo e operador | `200` · `204` |
| `GET /vendas` | dispositivo e operador | `200` |
| `GET /vendas-em-aberto` · `/{id}` | dispositivo e operador | `200` |
| `POST /condicionais/{id}/converter` | dispositivo e operador | `200` |
| `GET /parcelas` · `POST /parcelas/{id}/receber` | dispositivo e operador | `200` |
| `POST /vendas/{operacao}/nfce` | dispositivo e operador | `200` |
| `GET /nfce/{id}` · `/danfe` · `/xml` · `POST /nfce/{id}/cancelamentos` | dispositivo e operador | `200` |
| `POST /sessoes/renovar` | dispositivo e operador | `201` |
| `DELETE /sessoes` | dispositivo e operador | `204` |

### `GET /status`

```json
{
  "servico": "clickfinancas-pdv",
  "protocolo": 1,
  "protocolo_minimo": 1,
  "agora": "2026-11-26T18:30:00-03:00",
  "agora_ms": 1795728600000
}
```

### `POST /ativacoes`

| Campo | Tipo | Observação |
|---|---|---|
| `codigo` | texto | o `codigo` que veio na chave de liberação; maiúsculas, minúsculas e hífen são indiferentes |
| `chave_publica` | texto | chave pública Ed25519 (32 bytes) em base64 padrão |
| `nome_maquina` | texto | até 100 caracteres |
| `versao_app` | texto | até 30 caracteres |

```json
{
  "dispositivo_id": "01k3x9d6v0q2m8b4c7t1a5e9hz",
  "terminal": { "id": 1, "codigo": "principal", "nome": "Caixa 1" },
  "chave_publica_servidor": "base64 de 32 bytes"
}
```

A ativação **não é repetível**: se a resposta se perder, o código já foi consumido. No painel, desvincule o caixa e gere outra chave.

Erros: `422 codigo_invalido` · `409 terminal_ocupado`.

### `POST /dispositivos/tokens`

| Campo | Tipo | Observação |
|---|---|---|
| `dispositivo_id` | texto | recebido na ativação |
| `instante_ms` | inteiro | agora, em milissegundos desde 1970 (UTC) |
| `assinatura` | texto | assinatura Ed25519 em base64 padrão |

A assinatura cobre exatamente estes bytes, com quebra de linha `\n` e sem quebra no final:

```
pdv-token-v1
<dispositivo_id>
<instante_ms>
```

Use o `dispositivo_id` como foi recebido, sem mudar maiúsculas e minúsculas.

```json
{ "token": "64 caracteres", "expira_em": "2026-11-26T19:30:00-03:00" }
```

Regras do `instante_ms`:

- diferença máxima de 5 minutos para o relógio do servidor;
- sempre **maior** que o do pedido anterior deste dispositivo (um pedido capturado não pode ser reenviado).

Em `401 instante_invalido` o corpo traz `agora_ms`: calcule o desvio do relógio local e assine de novo.

Erros: `401 assinatura_invalida` · `401 instante_invalido` · `403 dispositivo_revogado`.

### `DELETE /dispositivos`

Sem corpo. O próprio computador se desvincula: é revogado, as autorizações offline dele deixam de valer e o caixa fica livre para uma nova chave. Envie a fila antes.

### `GET /terminal`

```json
{
  "terminal": { "id": 1, "codigo": "principal", "nome": "Caixa 1", "removido": false },
  "empresa": {
    "razao_social": "…", "nome_fantasia": "…", "cnpj": "…", "inscricao_estadual": "…",
    "logradouro": "…", "numero": "…", "complemento": null, "bairro": "…",
    "cidade": "…", "uf": "MG", "cep": "…"
  },
  "configurado": true,
  "opcoes": {
    "modo_busca": "autocomplete",
    "validar_estoque": true,
    "controlar_caixa": true,
    "turnos_habilitados": false,
    "turnos": [{ "nome": "Manhã", "inicio": "08:00", "fim": "12:00" }],
    "permitir_sangria": true,
    "permitir_suprimento": true,
    "exigir_motivo_movimentacao": true,
    "conferencia_cega": false,
    "exigir_justificativa_diferenca": true,
    "alerta_saldo_maximo": null,
    "exigir_cliente": false,
    "exigir_cliente_saldo_aberto": false,
    "permitir_venda_prazo": true,
    "permitir_alterar_preco": true,
    "permitir_desconto": true,
    "desconto_maximo_percentual": 100,
    "permitir_troco": true,
    "permitir_cupons_espera": true,
    "operador_pode_cancelar": false
  },
  "impressao": { "comprovante": "CLIQUE", "nota_promissoria": "DESATIVADO", "nfce": "nfc_perguntar" },
  "chave_publica_servidor": "base64 de 32 bytes"
}
```

- `configurado: false` significa que faltam centro de custo ou plano de contas nas configurações do PDV. Não deixe vender.
- `terminal.removido: true` significa que o caixa saiu das configurações ou deixou de ser Desktop. O login passa a responder `403 terminal_removido`.
- `impressao.comprovante`: `DESATIVADO`, `CLIQUE` ou `AUTOMATICA`. `nota_promissoria`: `DESATIVADO` ou `CLIQUE`. `nfce`: `nfc_nao`, `nfc_perguntar` ou `nfc_automatica`. Os três vêm `null` se o PDV nunca foi configurado.

### `GET /operadores`

Quem pode entrar neste terminal, em ordem de nome, para a tela de login. São os usuários com a permissão **PDV**; a conta de suporte não aparece.

```json
{ "operadores": [{ "id": 7, "nome": "Maria", "email": "maria@minhaloja.com.br" }] }
```

O aplicativo mostra o nome e envia o `email` escolhido, com a senha, em `POST /sessoes`.

Erros: `403 terminal_removido`.

### `POST /sessoes`

```json
{ "email": "operador@minhaloja.com.br", "password": "a senha do painel" }
```

Resposta:

```json
{
  "token": "64 caracteres",
  "expira_em": "2026-11-27T06:30:00-03:00",
  "operador": { "id": 7, "nome": "Maria" },
  "permissoes": { "administrador": false, "aplicar_desconto": true, "cancelar_venda": false },
  "desconto_maximo_percentual": "10.00",
  "autorizacao_offline": {
    "id": "01k3x9…",
    "expira_em": "2026-11-29T18:30:00-03:00",
    "assinada": "<dados>.<assinatura>"
  }
}
```

- O operador precisa da permissão **PDV**.
- `desconto_maximo_percentual` já é o menor entre o limite do PDV e o do operador.
- `cancelar_venda`: quem não é administrador cancela apenas as próprias vendas.
- Depois de 5 senhas erradas em um minuto para o mesmo e-mail e dispositivo: `429 muitas_tentativas`, com `aguardar_segundos`.

Erros: `422 credenciais_invalidas` · `403 sem_permissao_pdv` · `403 terminal_removido` · `429 muitas_tentativas`.

### `POST /sessoes/renovar` e `DELETE /sessoes`

Sem corpo. `renovar` devolve o mesmo formato do login, com token e autorização novos, e **invalida o token usado**. Se a resposta se perder, faça login de novo.

A sessão também cai quando a senha do operador muda, o usuário é excluído ou perde a permissão do PDV.

`DELETE` encerra o token do operador. A autorização offline já emitida não é afetada.

## Catálogo

### `GET /catalogo`

Carga inicial e atualizações são a mesma chamada: tudo o que mudou depois do cursor.

| Parâmetro | Observação |
|---|---|
| `cursor` | o recebido na resposta anterior; omita para baixar tudo |
| `limite` | de 1 a 1000; padrão 500 |

```json
{
  "cursor": "1-4821",
  "tem_mais": false,
  "itens": [
    { "tipo": "produto", "id": 12, "removido": false, "dados": { "…": "…" } },
    { "tipo": "produto", "id": 31, "removido": true, "dados": null }
  ]
}
```

Como aplicar:

1. Para cada item, na ordem recebida: `removido: true` apaga o registro `tipo` + `id`; senão grave `dados` por cima do que houver.
2. Grave o `cursor` **junto** com os itens, na mesma transação local.
3. Enquanto `tem_mais` for `true`, peça a próxima página.
4. Depois, repita de tempos em tempos (sugestão: a cada 1 a 5 minutos).

Se o download cair, retome do último cursor gravado. Trate o cursor como texto opaco.

Em `410 catalogo_reiniciar`, apague o catálogo local e baixe sem cursor. Acontece quando o centro de custo do PDV muda.

Mudanças no cadastro aparecem em até 1 minuto. Preço que vence também gera atualização.

**`produto`** (produtos e serviços ativos)

```json
{
  "nome": "Jogo de copos 300ml", "codigo": "1001", "codigo_barras": "7896603440960",
  "unidade": "JG", "estoque_inteiro": true, "servico": false, "estocavel": true,
  "preco": "45.90000",
  "receita": [{ "id": 8, "quantidade": "2" }],
  "consumos": [{ "id": 9, "quantidade": "1" }]
}
```

- `preco` é texto decimal, com até 5 casas, do centro de custo do PDV. `null` significa sem preço: não venda sem o operador informar um (e só se `permitir_alterar_preco`).
- `receita`: itens de estoque que compõem o produto quando `estocavel` é `false`. `consumos`: itens gastos a cada venda.

**`forma_pagamento`** (só as aceitas no centro de custo do PDV)

```json
{
  "nome": "Cartão de crédito", "tipo": "…", "somente_avista": false,
  "parcelamentos": [
    { "id": 3, "grupo": "Padrão", "numero_parcelas": 2, "taxa": "3.50", "acrescimo": "0.00", "prazo_recebimento": 30 }
  ]
}
```

**`vendedor`**: `{ "nome": "Maria" }`.

Operadores não vêm no catálogo: cada um é liberado pela própria autorização offline.

Erros: `409 pdv_nao_configurado` · `410 catalogo_reiniciar` · `503 catalogo_em_preparo` (tente em instantes).

### `GET /estoque/saldos`

Saldo **informativo** no centro de custo do PDV, só de produtos ativos com estoque próprio. Quem decide se a venda cabe é o servidor.

Parâmetros: `apos` (id do último produto recebido) e `limite` (até 1000, padrão 1000).

```json
{
  "calculado_em": "2026-11-26T18:30:00-03:00",
  "saldos": [{ "id": 12, "saldo": "19.00000" }],
  "proximo": null
}
```

Enquanto `proximo` não for `null`, chame de novo com `apos=<proximo>`. Para produtos sem estoque próprio, calcule pela `receita`.

### `GET /clientes?busca=`

Busca por nome ou documento, com pelo menos 3 caracteres. Devolve até 20.

```json
{ "clientes": [{ "id": 5, "nome": "Zuleide", "documento": "123.456.789-09" }] }
```

Funciona só com conexão. Não há cadastro de clientes guardado no terminal.

## Envio da fila

Tudo o que o caixa faz é gravado primeiro no terminal e depois enviado aqui. Cada operação é um **fato que já aconteceu**: o servidor não recusa por preço, estoque ou limite, e sim grava e aponta uma **divergência** para o gerente. Só é recusado o que não fecha ou não tem autorização.

Basta o token do dispositivo: a fila sobe sem ninguém logado.

### `POST /operacoes/lote`

De 1 a 50 operações, no máximo 1 MB.

```json
{"operacoes": [{
  "id": "01J8ZK0Q4N5T6V7W8X9Y0ABCDE",
  "tipo": "venda.registrar",
  "versao": 1,
  "sequencia": 1042,
  "operador_id": 7,
  "ocorrido_em": "2026-11-27T23:58:00-03:00",
  "caixa": "01J8ZHXXXXXXXXXXXXXXXXXXXX",
  "catalogo_cursor": "1-5321",
  "depende_de": ["01J8ZHXXXXXXXXXXXXXXXXXXXX"],
  "dados": {}
}]}
```

| Campo | Regra |
|---|---|
| `id` | ULID gerado no terminal. É a chave de idempotência: nunca reutilize |
| `sequencia` | inteiro crescente por terminal. O servidor processa o lote nessa ordem |
| `operador_id` | `operador.id` de `POST /sessoes` |
| `ocorrido_em` | ISO 8601 **com o fuso da loja**; a data da venda sai daqui. Aceita milissegundos |
| `caixa` | `id` da operação `caixa.abrir` da sessão. Em `caixa.abrir` e `cliente.registrar`, omita |
| `catalogo_cursor` | cursor do catálogo usado na venda, para conferir o preço cobrado |
| `depende_de` | operações que precisam estar confirmadas antes desta |

**Autorização.** O operador precisa ter feito login neste dispositivo, e `ocorrido_em` precisa estar dentro da validade da autorização offline (tolerância de 10 minutos no início).

### Resposta

Sempre `200` para um lote bem formado; olhe a `situacao` de cada operação.

```json
{"operacoes": [{
  "id": "01J8ZK0Q4N5T6V7W8X9Y0ABCDE",
  "situacao": "confirmada_com_divergencia",
  "servidor": {"venda_id": 8892, "registro_id": 8783},
  "divergencias": [{"tipo": "sem_caixa", "mensagem": "Venda feita sem caixa aberto, com o controle de caixa ligado."}],
  "erro": null
}]}
```

| `situacao` | Gravou? | O que o terminal faz |
|---|---|---|
| `confirmada`, `confirmada_com_divergencia` | sim | tirar da fila e guardar os ids de `servidor` |
| `aguardando_dependencia` | não | reenviar depois de confirmar a anterior |
| `conflito` | não | manter na fila, mostrar `erro.mensagem` e reenviar mais tarde |
| `rejeitada` | não | manter guardada e avisar. O mesmo conteúdo será recusado de novo |
| `erro` | não | falha do servidor: reenviar |
| `quarentena` | não | só de computador revogado: foi entregue e aguarda aprovação |
| `descartada` | não | descartada no painel: tirar da fila |

Reenviar uma operação confirmada devolve o mesmo resultado, sem gravar de novo. **Reenvie exatamente o mesmo conteúdo** (a ordem das chaves não importa; os valores, sim): o mesmo `id` com outro conteúdo responde `conflito` / `conteudo_diferente`. Para corrigir uma operação rejeitada, gere outro `id`.

### `GET /operacoes/{id}`

O resultado de uma operação enviada por este terminal, para quando a resposta do lote se perdeu. `404 operacao_nao_encontrada` significa que não chegou: envie.

### Tipos e `dados`

Dinheiro e quantidade podem ir como string (`"38.50"`).

| `tipo` | `dados` | `servidor` |
|---|---|---|
| `cliente.registrar` | `nome`, `documento` (CPF ou CNPJ, opcional) | `cliente_id` (o existente, se o documento já estiver cadastrado) |
| `caixa.abrir` | `valor`, `turno` (opcional) | `caixa_id` |
| `caixa.sangria`, `caixa.suprimento` | `valor`, `motivo` | `caixa_id`, `movimento_id` |
| `caixa.fechar` | `valor_contado`, `motivo` | `caixa_id` |
| `venda.registrar` | abaixo | `venda_id`, `registro_id` |
| `venda.cancelar` | `venda` (`id` da operação da venda), `motivo` | `venda_id` |

```json
{
  "cliente_id": null, "cliente_operacao": null, "vendedor_id": null, "observacao": null,
  "valor_bruto": "38.50", "valor": "38.50", "valor_entregue": "50.00",
  "desconto_adicional": "0", "acrescimo_adicional": "0",
  "itens": [{"id": 12, "quantidade": "1", "valor_unitario": "38.50", "desconto": "0", "acrescimo": false, "subtotal": "38.50"}],
  "pagamentos": [{
    "codigo_identificacao": "01J...", "forma_pagamento_id": 1, "parcelamento_id": 1,
    "valor_base": "38.50", "valor_total": "38.50", "dia_vencimento": 27, "periodicidade": "P1M", "modalidade": "avista",
    "parcelas": [{"numero_parcela": "1/1", "numero_documento": "01J...", "valor": "38.50", "valor_receber": "38.50",
      "data_vencimento": "2026-11-27", "status": "QUITADO", "valor_pago": "38.50", "data_pagamento": "2026-11-27"}]
  }]
}
```

Para concluir uma venda puxada de `GET /vendas-em-aberto`, envie `venda_em_aberto_id` (a venda do sistema é concluída, sem criar outra). Se ela foi reservada, envie `reserva_id`.

Para um cliente cadastrado offline, envie `cliente_operacao` com o `id` do `cliente.registrar` e inclua-o em `depende_de`.

**Contas que precisam fechar ao centavo** (senão, `rejeitada`):

- `subtotal` = `quantidade × valor_unitario − desconto` (ou `+ desconto` quando `acrescimo` é `true`);
- `valor_bruto` = soma de `quantidade × valor_unitario`;
- `valor` = soma dos subtotais − `desconto_adicional` + `acrescimo_adicional` + acréscimos das formas (`valor_total − valor_base`);
- soma de `pagamentos.valor_total` = `valor`; soma das parcelas = `valor_total`;
- `valor_total` = `valor_base × (1 + acréscimo da condição)`; `valor_receber` = `valor × (1 − taxa da condição)`;
- número de parcelas igual ao da condição; `modalidade` = `avista` nas formas somente à vista;
- `valor_entregue` só com pagamento em dinheiro e nunca menor que ele;
- cada produto uma vez só, no máximo 300 itens.

### Regras de caixa

- Um caixa aberto por operador e por terminal. Uma abertura que esbarra nisso fica em `conflito` / `caixa_ja_aberto` até o outro caixa ser fechado.
- O PDV web não vende nem faz sangria ou suprimento no caixa do desktop, mas um administrador pode fechá-lo. O que chegar depois é gravado com a divergência `caixa_ja_fechado`, sem mudar o resumo do fechamento.
- Sangria, suprimento e fechamento: só o operador do caixa ou um administrador.
- Só é possível cancelar vendas do próprio terminal. Venda com nota fiscal, ou alterada pelo web, fica em `conflito`.

### Divergências

`relogio_adiantado`, `sem_caixa`, `caixa_ja_fechado`, `turno_invalido`, `preco_divergente`, `produto_inativo`, `estoque_negativo`, `estoque_nao_baixado`, `desconto_acima_do_limite`, `cliente_nao_identificado`, `venda_a_prazo_nao_permitida`, `parcela_vencida`, `movimentacao_desativada`, `motivo_ausente`, `sangria_maior_que_saldo`, `diferenca_sem_justificativa`, `venda_ja_cancelada`, `devolucao_maior_que_saldo`.

A lista pode crescer: trate o `tipo` desconhecido como as demais e mostre a `mensagem`.

### `POST /operacoes/quarentena`: computador revogado

Ao receber `403 dispositivo_revogado`, entregue o que ficou na fila. O corpo é o mesmo do lote (até 50 operações) e os cabeçalhos são:

```
X-PDV-Protocolo: 1
X-PDV-Dispositivo: <dispositivo_id>
X-PDV-Instante: <milissegundos>
X-PDV-Assinatura: base64( Ed25519("pdv-fila-v1\n{dispositivo_id}\n{instante}\n{sha256 hex do corpo}") )
```

Nada é gravado: as operações ficam em `quarentena` até alguém aprovar ou descartar no painel. Só entra o que aconteceu antes da revogação (`rejeitada` / `posterior_a_revogacao`). Com dispositivo ativo responde `409 dispositivo_ativo`. Com a resposta em mãos, o aplicativo pode marcar a fila como entregue.

## Reserva de estoque

Para o modo "com conferência": reserve **antes de cobrar**. Exige conexão.

`POST /reservas-estoque`

```json
{"id": "01J...", "revisao": 1, "itens": [{"id": 12, "quantidade": "2"}]}
```

- `id`: ULID da venda no terminal. `revisao`: aumente a cada mudança do cupom; a mesma ou maior substitui a reserva.
- Reserva tudo ou nada, já expandida para receita e consumos. Resposta: `{"id", "revisao", "expira_em"}`.
- Sem estoque: `409 estoque_insuficiente`, com `itens: [{id, nome, solicitado, disponivel}]` (`id` é o do item de estoque, que pode ser um ingrediente). **Nada fica reservado**, nem a revisão anterior.
- Empresas que permitem vender com estoque negativo recebem a reserva sem conferência.
- Vale por 10 minutos: use `renovar` enquanto o pagamento estiver em andamento e `liberar` ao desistir.
- Ao concluir, envie `reserva_id` em `venda.registrar`. Até a venda subir, a reserva segura o estoque; se ela vencer antes, outra venda pode levar a unidade.

## Documentos do servidor

Exigem conexão.

- `GET /vendas?busca=&de=&ate=`: últimas 50 vendas do PDV. O operador vê as próprias; o administrador, todas. `operacao_id` só vem nas vendas deste terminal.
- `GET /vendas-em-aberto?busca=&pagina=`: `{vendas, condicionais, pagina, tem_proxima}`.
- `GET /vendas-em-aberto/{id}`: itens e dados para montar o cupom.
- `POST /condicionais/{id}/converter`: gera a venda em aberto e devolve os mesmos dados. Repetir devolve a venda já gerada.
- `GET /parcelas?busca=&cliente_id=&pagina=`: parcelas de venda a receber.
- `POST /parcelas/{id}/receber`, com o cabeçalho `Idempotency-Key: <ULID>`:

```json
{"caixa": "<id da operação caixa.abrir>", "pagamentos": [{"forma_pagamento_id": 1, "valor": "100.00"}]}
```

As formas precisam somar o saldo da parcela. A abertura do caixa precisa ter subido (`409 caixa_nao_sincronizado`). Repetir com a mesma chave devolve o recebimento já feito.

## NFC-e

Emitida pelo servidor, com conexão. A venda precisa já ter subido pela fila.

`POST /vendas/{id da operação venda.registrar}/nfce`

```json
{"cpf": null, "email": null, "contingencia": false}
```

Resposta (igual à do PDV web): `{"sucesso", "message", "data": {id, numero, serie, chave, contingencia, reaproveitada, imprimivel}}`. Recusa do emissor vem com `422` e `errors`.

- A chamada pode levar mais de 60 s. Use um tempo limite maior que isso.
- Sem resposta, **repita a mesma chamada**: se a nota saiu e foi gravada, ela volta com `reaproveitada: true`.
- `409 nfce_resultado_incerto`: o servidor não sabe se a nota saiu. **Não tente emitir por outro caminho**; alguém precisa conferir no emissor e liberar em Configurações > PDV.
- `409 nfce_em_andamento`: aguarde.

`GET /nfce/{id}` (situação), `/danfe` (PDF), `/xml`. `POST /nfce/{id}/cancelamentos` com `justificativa` (15 a 255 caracteres) exige a permissão de cancelar nota. Só notas de vendas deste terminal.

## Estado do terminal

`POST /terminais/estado`, periodicamente:

```json
{"versao_app": "0.2.0", "catalogo_cursor": "1-5321", "fila_tamanho": 3, "fila_mais_antiga_em": "2026-11-27T10:00:00-03:00"}
```

Responde `{"agora", "protocolo", "protocolo_minimo", "terminal_removido"}`. O painel mostra a fila parada.

## Autorização offline

O servidor nunca envia a senha nem o resumo dela. Para operar sem internet:

1. No primeiro login, o aplicativo pede ao operador um PIN local.
2. Guarde `autorizacao_offline.assinada`.
3. Offline, confira o PIN, a assinatura e a validade antes de liberar o caixa.

`assinada` é `base64url(dados) + "." + base64url(assinatura)`, sem `=` no final. A assinatura Ed25519 cobre os bytes de `dados` já decodificados e é conferida com `chave_publica_servidor`.

```json
{
  "versao": 1,
  "id": "01k3x9…",
  "tenant": "identificador da empresa",
  "dispositivo_id": "01k3x9d6…",
  "terminal": "principal",
  "operador": { "id": 7, "nome": "Maria" },
  "permissoes": { "administrador": false, "aplicar_desconto": true, "cancelar_venda": false },
  "desconto_maximo_percentual": "10.00",
  "emitida_em": "2026-11-26T18:30:00-03:00",
  "expira_em": "2026-11-29T18:30:00-03:00"
}
```

Confira também se `dispositivo_id` é o deste aparelho. A validade padrão é de 72 horas (`PDV_AUTORIZACAO_OFFLINE_HORAS` no servidor). Uma permissão retirada no painel só chega ao terminal quando ele voltar a se conectar.

## Erros

Erros da API:

```json
{ "codigo": "dispositivo_revogado", "message": "Este dispositivo foi revogado no painel." }
```

Decida o comportamento pelo `codigo`; a `message` pode ser mostrada ao operador e pode mudar.

Erros de validação (`422`) seguem o padrão do Laravel, sem `codigo`:

```json
{ "message": "…", "errors": { "chave_publica": ["Envie a chave pública Ed25519 (32 bytes) em base64."] } }
```

| HTTP | `codigo` | O que o aplicativo faz |
|---|---|---|
| 401 | `token_ausente`, `token_invalido` | pedir novo token de dispositivo |
| 401 | `token_expirado` | pedir novo token de dispositivo |
| 401 | `assinatura_invalida` | conferir chave e mensagem; se persistir, ativar de novo |
| 401 | `instante_invalido` | ajustar o relógio com `agora_ms` e repetir |
| 401 | `sessao_ausente`, `sessao_invalida`, `sessao_expirada` | pedir login do operador |
| 403 | `dispositivo_revogado` | parar de operar e avisar; só uma nova ativação resolve |
| 403 | `sem_permissao_pdv`, `terminal_removido` | avisar o operador |
| 409 | `dispositivo_ativo` | enviar a fila pelo lote comum |
| 409 | `terminal_ocupado` | pedir para desvincular o caixa no painel |
| 409 | `pdv_nao_configurado` | avisar: faltam as configurações do PDV |
| 413 | `lote_grande_demais` | dividir o lote |
| 422 | `lote_invalido` | conferir o formato do lote |
| 404 | `operacao_nao_encontrada` | enviar a operação |
| 409 | `estoque_insuficiente`, `reserva_expirada`, `revisao_antiga`, `reserva_consumida`, `reserva_de_outro_dispositivo` | ajustar o cupom ou reservar de novo |
| 409 | `venda_nao_sincronizada`, `caixa_nao_sincronizado` | enviar a fila e repetir |
| 409 | `caixa_fechado`, `venda_cancelada`, `nfce_desativada`, `nota_nao_autorizada`, `conteudo_diferente` | avisar o operador |
| 409 | `nfce_em_andamento`, `nfce_resultado_incerto` | ver [NFC-e](#nfc-e) |
| 403 | `caixa_de_outro_operador`, `sem_permissao_cancelar_nota`, `condicional_desativado` | avisar o operador |
| 410 | `catalogo_reiniciar` | apagar o catálogo local e baixar de novo |
| 503 | `catalogo_em_preparo` | tentar de novo em instantes |
| 422 | `codigo_invalido`, `credenciais_invalidas` | corrigir os dados |
| 426 | `protocolo_nao_suportado` | exigir atualização do aplicativo |
| 429 | `muitas_tentativas` ou sem `codigo` | esperar (`aguardar_segundos` ou cabeçalho `Retry-After`) |

## Limites de requisições

| Rotas | Limite por minuto |
|---|---|
| `status`, `ativacoes`, `dispositivos/tokens` | 30 por IP |
| demais | 600 por token de dispositivo e 1.200 por IP |

## Administração

Um caixa desktop pode ter um centro de custo próprio (outra loja); o catálogo, os saldos, as reservas e as vendas dele passam a usá-lo, e trocá-lo faz o terminal baixar o catálogo de novo.

As divergências, as operações recusadas e as NFC-e sem resposta aparecem em **Configurações > PDV**, em "Pendências dos caixas desktop".

O dia a dia é feito em **Configurações > PDV**, por quem tem a permissão de configuração comercial. Para suporte, no servidor:

```bash
php artisan pdv:terminais listar --tenant=<id>                              # caixas desktop e computadores
php artisan pdv:terminais revogar --tenant=<id> --dispositivo=<id>          # bloquear um computador
php artisan pdv:terminais codigo --tenant=<id> --caixa=<código> --substituir # código avulso
```

Na instalação: `php artisan tenants:migrate`.

A chave de assinatura do servidor é derivada do `APP_KEY`. Trocar o `APP_KEY` obriga a liberar todos os computadores de novo.

## O que ainda não existe

| Parte | Situação |
|---|---|
| NFC-e em contingência local (emitida no terminal) | espera o IntegraNotas confirmar o envio de XML assinado no cliente; só então vem a série por terminal |
| Restaurante, TEF, cota de estoque | plano próprio |
| Caixas web em tabela, perfil e série por terminal | não feito; hoje só o centro de custo é por caixa desktop |
| Reserva respeitada pelo módulo de vendas fora do PDV, e por produtos com receita nessa conferência | a conferência desconta reservas dos itens de estoque, mas só o PDV web e a reserva se travam entre si |
| Reservar a atribuição operador–terminal para abrir offline | depois |
| Clientes guardados no terminal, códigos de barras alternativos e promoções por quantidade | depois |
