# PDV Desktop ClickFinanças

Especificação de produto e integração · 26 de novembro de 2026

O operador deve conseguir ligar um caixa já ativado, abrir o turno, passar os produtos e receber em dinheiro mesmo que a internet da loja tenha caído. O catálogo completo de itens vendáveis daquele estabelecimento fica no equipamento. Ler um código de barras, alterar uma quantidade e calcular o troco são operações locais nos dois modos de estoque. A loja escolhe se exige confirmação do saldo central para concluir a venda. As exigências de pagamento e emissão fiscal também precisam estar atendidas para liberar a entrega.

A proposta usa um aplicativo Tauri com três formas de trabalhar. O **balcão** privilegia leitor e teclado. O **restaurante** acrescenta mesa, comanda e produção. O **modo toque** pode ser ativado em ambos. Os três usam o mesmo cadastro, cálculo de preços, caixa, emissão fiscal e protocolo de sincronização.

## 1. O que trazer do PDV online

A referência para a paridade é o comportamento da versão web do ClickFinanças em 26/11/2026, incluindo as opções que cada empresa pode desativar. Os nomes dos arquivos abaixo partem da raiz do projeto web, vizinho ao repositório desktop.

| Área | Comportamento que o desktop deve preservar |
| --- | --- |
| Configuração | Centro de custo para preço e estoque, plano de contas, caixas disponíveis, turnos opcionais, controle de abertura e fechamento configurável. Restringir mudança de centro ou desativação do controle com caixa aberto. |
| Produtos | Busca por nome, código interno e código de barras, sugestões, pesquisa detalhada e catálogo completo. Mostrar unidade, preço do centro e, quando habilitado, saldo com a data da última atualização. Distinguir produto, composição e serviço. |
| Cupom | Incluir, alterar quantidade, retirar item, identificar cliente por nome ou CPF, cadastrar cliente, informar vendedor e observação. Preservar preços editáveis por permissão, desconto e acréscimo por item e no total em reais ou percentual, comissão e limites do PDV e do operador. |
| Teclado | F2 leva à busca, F4 ao pagamento, F9 ou Ctrl+Enter conclui. Depois de cada leitura o foco volta ao leitor. Desabilitar nova conclusão durante a gravação. |
| Pagamento | Formas e condições cadastradas, combinação de formas, parcelamento, vencimentos, acréscimos, recebimento parcial e saldo a prazo. Aplicar as regras de cliente obrigatório sempre ou apenas com saldo em aberto. Calcular troco apenas sobre dinheiro. |
| Caixa | Fundo inicial, suprimento, sangria, motivo conforme configuração e alerta de saldo máximo. Um caixa aberto por operador e um operador por terminal. Fechamento com contagem, diferença, justificativa e opção de conferência cega. Administrador pode fechar caixa alheio com auditoria. |
| Recebimentos | Consultar parcelas por cliente ou venda, receber o saldo de uma parcela em uma ou mais formas, conferir a soma e lançar uma única vez no caixa aberto. Separar dinheiro em gaveta, outros recebimentos e valores a receber. |
| Vendas em aberto | Pesquisar por código ou cliente, trazer a venda existente e concluir o mesmo registro. Trazer condicional concluído elegível quando o módulo estiver ativo. Preservar seus itens e cliente e refazer o pagamento no caixa. |
| Histórico e devolução | Pesquisar por venda, cliente e período. Operador consulta as próprias vendas conforme permissão. Cancelamento exige motivo, devolve estoque e insumos e estorna o caixa uma vez. Venda com documento fiscal ou financeiro alterado segue o fluxo especializado correspondente. |
| Impressão e fiscal | Comprovantes de venda, abertura, movimento e fechamento, relatório completo em A4 ou 80 mm, reimpressão e promissória conforme configuração. Manter NFC-e desativada no PDV, sob consulta ou automática conforme a política fiscal aplicável. |

O web já tem ações de guardar e retomar carrinho, mas sua interface atual oculta os controles de cupons suspensos. No desktop, expor **Suspender atendimento** como função configurável. Guardar itens, cliente e observações, solicitar nova conferência de pagamento na retomada e jamais transformar a suspensão em venda.

Para homologar a paridade, usar as rotas de `src/routes/tenant/financeiro.php`, a tela `src/resources/views/tenant/formularios/pdv-form.blade.php`, a configuração `src/resources/views/tenant/Settings/pdv-tab.blade.php` e os casos de `src/tests/Feature/Comercial/PdvTest.php`. Uma nova opção publicada no web deve entrar nessa matriz antes de ser liberada para lojas que utilizam os dois canais.

## 2. Ativação e abertura do primeiro caixa

1. O administrador cadastra o caixa no painel web, escolhe empresa, estabelecimento, centro de custo, plano de contas, perfil de uso e política de estoque. O cadastro representa o terminal físico. Cada abertura cria uma sessão de caixa, com identificador próprio.
2. O painel gera um código de uso único com validade curta, por exemplo dez minutos. O instalador pode digitá-lo ou ler um QR Code. O desktop apresenta o estabelecimento e o nome do caixa para conferência. O código expira ao ativar e o painel permite revogá-lo antes disso.
3. A instalação gera sua própria chave e usa o código para vincular a chave ao terminal. A API consome o código atomicamente, limita tentativas e devolve a identidade do dispositivo e as permissões. O operador entra com sua própria identidade. O código de ativação não serve para abrir o turno.
4. O desktop baixa a primeira carga, verifica integridade, prepara os índices e mostra o número de itens disponíveis e a data dos preços. Valida impressora, leitor e recursos fiscais exigidos pela loja. A tela indica quando é possível iniciar o atendimento e qual recurso precisa de configuração.
5. O painel passa a mostrar terminal, versão, última comunicação, sessão, versão do catálogo e pendências. Na troca de computador, conferir ou recuperar a fila antiga, revogar o vínculo e emitir novo código. Proteger a sequência fiscal e enviar pendências recuperadas por um procedimento auditado.

Para operar sem rede, o equipamento precisa ter sido ativado e o operador autorizado previamente. A autorização offline tem escopo de terminal, prazo e permissões definidos pela empresa, com desbloqueio local, limite de tentativas e bloqueio por inatividade. Reservar antecipadamente a atribuição operador–terminal para turnos que possam abrir offline e respeitá-la no web e nos outros terminais. Sem essa atribuição, permitir apenas retomar a sessão válida ou aguardar a conexão para abrir. Aplicar revogações ao reconectar e encaminhar operações legítimas já gravadas para conciliação.

## 3. Catálogo local e velocidade de atendimento

| Componente proposto | Responsabilidade |
| --- | --- |
| Interface empacotada no Tauri | Abrir mesmo sem rede. Renderizar cupom, busca e pagamento. Manter em memória o carrinho, os favoritos e um índice compacto dos códigos mais usados. |
| Núcleo Rust | Expor comandos de negócio como adicionar item, preparar pagamento, concluir e retomar venda. Validar permissão e totais, controlar gravações, sincronização, impressora e leitor. Restringir os comandos Tauri às janelas que precisam deles. |
| SQLite no disco do terminal | Manter o catálogo completo, tabelas de preço, configuração versionada, sessões, vendas, pagamentos, fila de envio e cursores de atualização. Indexar código de barras e código interno para igualdade e nome normalizado para pesquisa textual. |
| API do ClickFinanças | Fornecer catálogos por empresa e centro, validar operações compartilhadas, consolidar vendas e acionar as regras comerciais, financeiras e fiscais do servidor. O aplicativo conversa com a API autenticada. |

Empacotar fontes, ícones e telas com o instalador. Consultar apenas as linhas visíveis na grade. Carregar miniaturas conforme entram na tela e manter uma imagem substituta local. Um catálogo grande cabe no disco mesmo em equipamento com pouca memória. Em SQLite, avaliar WAL com transações curtas, gravação durável e checkpoints fora do pico. Cada máquina mantém seu próprio banco. [Arquitetura do Tauri](https://v2.tauri.app/concept/architecture/) · [Concorrência e durabilidade no SQLite WAL](https://sqlite.org/wal.html)

**Primeira carga e mudanças.** Baixar produtos e serviços ativos, códigos alternativos, unidades e precisão, preços por centro, regras de composição, formas de pagamento, operadores autorizados e configurações. Usar páginas compactadas de uma mesma versão, com contagens, hash e cursor inicial. Preparar a nova versão em área separada e ativá-la por transação somente depois de verificar todas as páginas. Após a carga, trazer apenas alterações e exclusões lógicas por cursor. Um cursor expirado exige recarga do catálogo e preservação das vendas e filas.

**Preço durante o atendimento.** Prender o cupom à versão de preço e regras em uso. Mostrar alterações ao retomar um carrinho antigo e pedir confirmação antes de cobrar se houver recálculo. Para vendas já concluídas offline, o servidor confere as regras vigentes na versão autorizada, preserva o valor cobrado e encaminha divergências à gestão. Versionar também promoções, composição, autorização de desconto e parâmetros fiscais. Registrar valores monetários liquidados em centavos e quantidades, taxas e preços unitários com precisão decimal explícita. Web e desktop devem fechar o mesmo centavo inclusive no último item ou parcela de um rateio.

### Metas propostas para o piloto

Medir o percentil 95, tempo dentro do qual terminam 95% das operações. Referência inicial a validar com um equipamento real da loja: dois núcleos, 4 GB de RAM, SSD, 100 mil itens e cupom de até 100 linhas. Medir com e sem internet e durante sincronização. Registrar separadamente os tempos da adquirente, impressora, API e SEFAZ.

| Operação | Meta de aceite |
| --- | --- |
| Abrir o aplicativo com catálogo já instalado | Até 3 s para aceitar a primeira leitura |
| Bipar item por código exato | Até 50 ms da leitura completa à atualização de quantidade e subtotal, zero chamadas HTTP |
| Buscar por trecho de nome | Até 150 ms da entrada à primeira página de resultados |
| Gravar venda local em dinheiro, modo sem conferência | Até 200 ms da confirmação à gravação durável, excluindo emissão e impressão |
| Conferir estoque no fechamento online | Uma operação de reserva para todo o carrinho. Alvo de até 800 ms com latência de rede de 100 ms, medido à parte do pagamento |
| Operar durante queda prolongada | Em ensaio de 8 h e 5 mil operações, preservar todas após reinício e reconciliar sem duplicidades |

## 4. Dois modos de estoque

| Escolha do administrador | Durante a venda | Ao finalizar com internet | Ao finalizar sem internet |
| --- | --- | --- | --- |
| **Sem conferência** | Busca e cálculo locais. | Gravar a venda localmente e enviar em segundo plano. A falta de saldo permite a venda. | Gravar e gerar comprovante local quando pagamento e fiscal permitirem. A saída fica na fila. |
| **Com conferência ao finalizar** | Mesma busca local. Saldo exibido é informativo. | API confere e reserva todos os itens e insumos de uma vez no centro correto, antes da cobrança. Confirmar a reserva ao concluir. | Manter o carrinho pronto e informar que a confirmação de estoque aguarda conexão. Bloquear a cobrança e oferecer suspensão para continuar atendendo. |

Nos dois modos a venda gera **uma movimentação de saída**. Serviços seguem a regra de item sem controle físico. No modo sem conferência, aceitar saldo negativo e criar uma pendência de reposição quando necessário. No modo com conferência, a reserva precisa ser atômica e respeitada pelo web e pelos demais canais. Havendo insuficiência, informar item, quantidade solicitada e disponível, manter o cupom editável e liberar as demais reservas. Expirar reservas abandonadas. Vincular a reserva ao pagamento iniciado e reconciliar autorizações de resultado incerto antes de liberar o saldo.

**Exemplo de concorrência.** Dois caixas tentam vender a última garrafa. Com conferência, apenas um obtém a reserva e inicia a cobrança. Sem conferência, ambos podem concluir e o gestor verá duas saídas e a divergência após a sincronização. Uma evolução para lojas que precisam de rigor mesmo offline é **cota pré-alocada por terminal**. O servidor retira a cota do disponível global antes da queda, o terminal consome-a no próprio disco e a devolução exige reconciliação. A cota só deve ser liberada depois de testar também restauração de backup e troca de equipamento.

## 5. O que o operador pode fazer offline

| Operação | Conduta sem conexão com o ClickFinanças |
| --- | --- |
| Identificar, abrir ou retomar turno | Aplicar a autorização e a atribuição previstas na seção 2. Registrar sessão, horários e operador. |
| Vender em dinheiro | Usar catálogo e permissões locais. No modo sem conferência, concluir quando a política fiscal da operação puder ser cumprida. |
| Cliente, crediário e fidelidade | Usar o cadastro mínimo permitido. Novo cliente recebe ID local, conciliado antes da venda. Venda a prazo depende da política da loja. Limite de crédito, saldo de vale ou pontos compartilhados exigem consulta central ou limite previamente reservado. |
| Pix, cartão e pagamento misto | Cada parte mantém valor, identificador e estado próprios. Pix integrado depende de confirmação do provedor. TEF depende da resposta autorizadora. Uma maquininha independente pode confirmar por conexão própria, se a loja permitir registro externo com referência para conciliação. Exibir pendência enquanto o resultado for desconhecido. |
| Parcela, condicional e venda em aberto do web | Exibir cópia conhecida com horário. Exigir confirmação central para quitar, converter ou assumir documento compartilhado e impedir dupla baixa. |
| Sangria, suprimento e fechamento | Persistir ações permitidas e recibos no próprio terminal. Fechamento local congela a contagem e sinaliza consolidação pendente. Fechamento administrativo de outro caixa exige conexão e tratamento de eventos ainda em trânsito. |
| Histórico e reimpressão | Exibir o histórico local autorizado. Identificar reimpressão e documento pendente. A busca entre terminais fica disponível ao reconectar. |
| Cancelamento ou devolução | Antes da conclusão, descartar o rascunho. Depois, registrar solicitação vinculada à venda e aplicar as regras de saldo, permissão, provedor e situação fiscal. Mostrar quais estornos foram efetivamente confirmados. |

A tela principal mostra estado da rede, quantidade de operações a enviar, idade da pendência mais antiga e última atualização do catálogo. Uma falha de impressão abre a opção de reimprimir a venda existente. Uma falha de disco interrompe o fechamento antes de confirmar ao operador. Se uma adquirente já autorizou a cobrança, recuperar pela referência registrada antes de tentar novamente.

## 6. API e sincronização

Contrato proposto para `/api/pdv/v1`. As rotas abaixo orientam a implementação. No Laravel, adaptar os casos de uso de `src/app/Actions/Comercial/Pdv/` e preservar as transações de venda, estoque e financeiro. A ação web atual verifica caixa e preços correntes, competência e data de pagamento do dia. O contrato desktop precisa representar explicitamente a sessão, o instante original e a versão das regras para processar, por exemplo, uma venda de sábado recebida na segunda-feira.

| Método e recurso propostos | Entrada e resultado esperados |
| --- | --- |
| `POST /ativacoes` · `POST /sessoes` | Vincular dispositivo por código e chave. Autenticar operador e emitir permissões com expiração e escopo. Renovação e revogação são auditáveis. |
| `GET /carga-inicial` · `GET /alteracoes?cursor=…` | Manifesto e páginas consistentes, próximos cursores, registros desativados e versão mínima do protocolo. |
| `POST /reservas-estoque` · `POST /reservas-estoque/{id}/liberar` | Receber itens de uma venda e sua revisão, confirmar disponibilidade em conjunto, devolver ID, validade ou conflitos por item. A conclusão consome a reserva uma vez. |
| `POST /operacoes/lote` · `GET /operacoes/{id}` | Receber aberturas, movimentos, vendas, estornos e fechamentos. Responder por operação com estado, ID definitivo, motivo e dependência faltante. A consulta recupera o resultado de uma resposta perdida. |
| `GET /vendas-em-aberto` · `POST /condicionais/{id}/converter` · `POST /parcelas/{id}/receber` | Operar sobre o documento e versão do servidor com permissão, validação de estado e chave de idempotência. |
| `POST /vendas/{id}/nfce` · `GET /nfce/{id}` · `POST /nfce/{id}/cancelamentos` | Solicitar emissão, consultar estado/chave/protocolo e registrar evento. Para emissão local, prever `POST /nfce/contingencias` para entregar XML assinado e acompanhar sua autorização. |
| `POST /terminais/estado` | Comunicar versão do app, capacidade fiscal, último cursor e saúde das filas. Retornar alterações de política, revogação e janela de atualização. |

**Identidade e entrega.** Cada operação leva UUID estável, tipo, versão do contrato, terminal, operador, sessão, sequência local, instante com fuso, versão das regras, dependências e dados do negócio. A API deriva empresa e terminal do vínculo autenticado e valida a autorização do operador. Cada venda conserva seu UUID entre a tentativa local, o envio e a emissão fiscal. O número de atendimento local permite encontrá-la antes de receber o número definitivo do web.

1. Em uma transação local, gravar venda, itens, pagamentos, movimento de caixa quando aplicável e mensagem na fila de saída. Só então exibir a confirmação comercial. Manter venda, autorização financeira, situação fiscal, impressão e entrega ao servidor com estados independentes.
2. Enviar lotes limitados em segundo plano. Processar na ordem das dependências de cada sessão, da abertura ao fechamento. Registrar no servidor a chave única e os efeitos comerciais na mesma transação. Mesma chave e conteúdo devolvem o resultado original. Mesma chave com conteúdo diferente gera conflito auditável.
3. Marcar cada operação como confirmada só depois de gravar sua resposta no disco. Repetir falhas transitórias com intervalos crescentes e variação aleatória. Aplicar o intervalo indicado para limitação de tráfego. Credencial vencida pede renovação. Erro de regra vai para análise com contexto. Uma venda problemática pode reter seu fechamento, enquanto outras sessões independentes continuam.
4. Aplicar deltas e avançar o cursor na mesma transação. Queda antes da resposta, reenvio de lote e reinício entre páginas devem produzir o mesmo resultado. Preservar a fila durante nova carga e migração do aplicativo.
5. Expor divergências no painel web com operação, origem, valor, motivo, responsável e ação possível. Preço desatualizado, item desativado, parcela já paga e sessão encerrada têm tratamentos distintos. Corrigir por evento vinculado ao original. Conferir no fim do turno quantidades, totais por forma, troco, saldo de gaveta, baixas de estoque e documentos fiscais nos dois lados.

**Exemplo de ponta a ponta.** Na sexta às 23h58 o terminal 02 conclui uma venda de R$ 38,50, recebe R$ 50,00 e dá R$ 11,50 de troco. Na volta da rede o web recebe a abertura, a venda e o fechamento. Se a resposta da venda se perder, o mesmo UUID retorna a venda já registrada. O relatório de sexta mostra R$ 38,50 líquidos em dinheiro, uma única saída dos itens e a sessão original, mesmo que o servidor receba o lote no sábado.

## 7. NFC-e no caixa

### Quando iniciar a emissão

| Configuração herdada do web | Experiência no desktop |
| --- | --- |
| **Não emitir pelo PDV** (`nfc_nao`) | Concluir o fluxo comercial conforme a política do estabelecimento. Exibir a natureza do comprovante e encaminhar ao fluxo fiscal responsável quando a operação exigir documento. |
| **Perguntar antes** (`nfc_perguntar`) | Mostrar o resumo, permitir informar CPF/CNPJ e e-mail quando aplicáveis e confirmar a emissão. Só oferecer a opção de dispensá-la quando a operação admitir essa escolha. |
| **Emitir automaticamente** (`nfc_automatica`) | Capturar a identificação aplicável antes de receber e iniciar a emissão uma vez, ligada à venda. Mostrar na mesma tela o estado, o DANFE disponível e a ação de reimprimir. |
| **Emissão manual pelo histórico** | Ação proposta para operador autorizado localizar a venda e solicitar a primeira emissão dentro das condições fiscais aplicáveis. Havendo tentativa anterior, abrir seu acompanhamento. Para nota existente, oferecer consulta e segunda via. |

O web já recebe documento do consumidor, e-mail e pedido de contingência. O serviço de emissão monta itens pelo **motor fiscal**, quando ativo na empresa, ou pelos **grupos fiscais de produto**, conforme a configuração. Ele integra com o IntegraNotas e há ações para consultar, transmitir contingências e tratar substituições. Reaproveitar essas regras no caminho online. Para emitir localmente, distribuir a versão fiscal aplicável ao estabelecimento e verificar em homologação que cada item, CFOP, tributo, desconto, forma de pagamento e troco reproduzem o cálculo do web. Referências do projeto em `src/app/Services/Fiscal/Emissao/EmissaoDeNfce.php`, `src/app/Actions/Fiscal/TransmitirContingenciaNfce.php`, `src/resources/views/components/emitir-nfc-modal.blade.php` e `src/routes/tenant/fiscal.php`.

### Como emitir em cada situação

| Situação | Método e comportamento esperado |
| --- | --- |
| Loja, ClickFinanças e autorizador disponíveis | **Emissão normal, modelo 65, tpEmis 1.** A API recebe a intenção idempotente, o emissor transmite e o terminal acompanha até obter protocolo ou rejeição. Disponibilizar o DANFE autorizado quando a autorização estiver confirmada. |
| Loja chega ao servidor, mas a SEFAZ está indisponível | **Contingência pelo emissor remoto**, nas condições admitidas pela UF e pelo provedor. O terminal recebe a chave e o DANFE de contingência. O servidor assume a transmissão posterior e devolve o resultado ao terminal. |
| O terminal perdeu contato com o servidor | **Contingência offline local, tpEmis 9**, quando permitida e previamente habilitada. O emissor instalado no terminal ou em serviço fiscal acessível na rede da loja valida, numera, assina e guarda o XML, registra início e motivo da contingência e gera o DANFE com QR Code e identificação de contingência. O terminal consegue imprimi-lo mesmo isolado da nuvem. Definir um responsável único pela transmissão posterior. |
| A UF e a infraestrutura oferecem EPEC para NFC-e | **Contingência com evento prévio, tpEmis 4**, como extensão específica por UF. Requer comunicação com o serviço do evento e posterior conciliação. Habilitar somente para estabelecimentos e ambientes em que a modalidade esteja disponível e homologada. |
| Operação exige documento e o único emissor disponível está inacessível | Preservar o atendimento com estado “Aguardando emissão fiscal” e orientar o operador antes da cobrança ou entrega. A fila comercial e o recibo simples não equivalem a uma NFC-e emitida. |

Os tipos de emissão, as condições de uso e os procedimentos para pendências devem acompanhar os manuais e a UF do estabelecimento. Registrar por configuração a versão do leiaute, o ambiente, os prazos e os alertas operacionais. [Manual de contingência da NFC-e do Portal Nacional](https://www.nfe.fazenda.gov.br/PORTAl/exibirArquivo.aspx?AspxAutoDetectCookieSupport=1&conteudo=tG8%2BfKpcfbM%3D)

### Numeração, recuperação e operação fiscal

- **Preparação.** Conferir emitente, inscrição, UF, credenciamento, ambiente de homologação ou produção, série, certificado e parâmetros de QR Code/CSC conforme a versão aplicável. Proteger segredos no emissor. Avisar sobre expiração e testar assinatura e impressão antes de habilitar o caixa offline.
- **Séries e titularidade.** Atribuir uma série autorizada exclusiva a cada emissor independente, ou adotar alocação equivalente homologada. Web, emissor local e equipamento substituto precisam concordar sobre quem pode emitir em cada série. Persistir número, chave, XML e vínculo à venda antes da transmissão. Colocar em revisão um banco restaurado antes de voltar a numerar.
- **Resposta incerta.** Se a conexão cair após o envio, registrar “Consultando autorização”, consultar o provedor ou a SEFAZ pela referência original e recuperar o protocolo. Desabilitar nova emissão automática para essa venda enquanto o resultado estiver indefinido. Toda transição excepcional para outra nota segue o procedimento fiscal aplicável e mantém referência entre as tentativas.
- **Fila fiscal.** Distinguir aguardando emissão, enviada, emitida em contingência, autorizada, rejeitada, cancelamento solicitado e cancelada. Priorizar a transmissão das contingências ao restabelecer a comunicação, alertar o responsável antes do prazo aplicável e guardar XML, protocolo e eventos. Uma rejeição identifica item ou campo a corrigir e gera pendência com responsável.
- **Pós-venda.** Consultar chave e protocolo, imprimir DANFE ou segunda via, disponibilizar XML e envio digital quando solicitado. Controlar cancelamento, substituição e inutilização conforme estado e permissão. Relacionar estorno do pagamento, devolução de estoque e evento fiscal, cada qual com sua confirmação. Mostrar pendências fiscais por loja inclusive após o fechamento do turno.

## 8. Restaurante e equipamentos touchscreen

### Da mesa à cozinha e ao fechamento

1. O atendente abre mesa ou comanda, registra pessoas e garçom e escolhe salão, balcão, retirada ou entrega. O mapa de mesas indica livre, ocupada e aguardando pagamento. A conta tem ID próprio mesmo quando a mesa muda.
2. O cardápio oferece categorias, tamanhos, sabores, adicionais, combos, ponto de preparo, observação e item indisponível. Guardar o preço e a composição escolhidos. Uma pizza com dois sabores deve seguir o critério de preço configurado pela casa.
3. Cada rodada manda apenas os itens novos para os setores correspondentes, como cozinha e bar. Impressora ou painel de cozinha (KDS) recebe ID da rodada, mesa e horário e confirma o recebimento. Exibir recebido, em preparo, pronto e entregue. Na falha, sinalizar o setor e permitir reimpressão identificada. Cancelamento após envio gera aviso à produção e motivo auditável.
4. Permitir juntar ou transferir mesas, transferir itens e repartir a conta por pessoa, por item ou por valor. Exibir couvert, taxa de serviço configurável, descontos e pagamentos parciais. Registrar arredondamento no último rateio e quem pagou cada parte. Liberar a mesa quando o saldo chegar a zero e os pagamentos estiverem resolvidos.
5. Fichas técnicas convertem porções e adicionais em consumo de insumos. Definir com a loja o momento da baixa e distinguir cancelamento antes do preparo, devolução e perda após preparo. A venda final referencia a rodada já baixada para evitar consumo duplicado.

**Salão sem internet.** No piloto, cada comanda aberta offline pertence a um terminal. Outro terminal só a assume com transferência confirmada. Para salão com vários garçons, prever um serviço coordenador na rede local para mesas, rodadas e cozinha. O líder registra versões e distribui confirmações enquanto a internet está fora. Se a própria rede local se partir, preservar a titularidade e impedir edição concorrente da mesma mesa. Identificar pedidos ainda não entregues à cozinha.

### Modo toque para balcão e restaurante

- Oferecer grade de favoritos por terminal e turno, categorias, foto opcional, descrição legível, preço e indicação textual de indisponibilidade. Manter total, quantidade e ação de cobrar visíveis mesmo em tela pequena.
- Como alvo inicial de projeto, usar áreas de toque de pelo menos 48 × 48 pixels lógicos nas ações principais e espaçar ações destrutivas. Disponibilizar teclado numérico, separador decimal local, botões de quantidade e desfazer a última inclusão. Garantir navegação por teclado e leitor em paralelo.
- Em autoatendimento opcional, restringir funções administrativas, chamar atendente em caso de divergência, limpar dados pessoais entre clientes e recuperar o pedido se a impressora ou o pagamento falhar.
- Homologar por tarefa no equipamento físico. Em uma tela de 10 polegadas, um operador deve montar um combo com adicional, corrigir quantidade, dividir uma conta e emitir segunda via sem mouse. Com luvas ou mãos úmidas, medir erros de toque antes de definir o espaçamento final.

## 9. Periféricos e recursos para diferentes comércios

| Recurso | Comportamento esperado |
| --- | --- |
| Leitor USB e etiquetas de balança | Leitura contínua, inclusive códigos com zeros à esquerda. Interpretar etiquetas de peso ou preço segundo o padrão da loja. Código ambíguo pede escolha. Dois bipes intencionais do mesmo item somam duas unidades. |
| Balança integrada | Configurar porta, modelo, unidade, precisão e tara. Aceitar leitura estável, mostrar peso ao operador e registrar intervenção manual autorizada. Homologar por modelo e sistema operacional. |
| Impressora térmica, gaveta e visor do cliente | Teste de impressão no cadastro, fila por dispositivo, falhas de papel detectáveis quando suportadas e segunda via identificada. Acionar gaveta por evento autorizado. Visor apresenta itens, total e troco. |
| Promoções de varejo | Oferta por período ou quantidade, kits e preço por embalagem. Calcular localmente e registrar a versão e o motivo do preço. Antes de publicar, conferir exemplos com o mesmo motor de cálculo do web. |
| Troca e devolução parcial | Localizar venda pelo comprovante, selecionar unidades já vendidas e destino do produto. Controlar quantidades já devolvidas, diferença a pagar, crédito ou estorno e tratamento fiscal correspondente. |
| Atendimento em horário de pico | Favoritos de alto giro, consulta rápida de preço sem interromper o cupom, suspensão identificada e recuperação do carrinho após reinício. Relatório por terminal de tempo entre primeira leitura e pagamento. |
| Gestão de loja e rede | Painel por loja com vendas e margem conforme permissão, cancelamentos, diferenças de caixa, ruptura, fila fiscal e terminais atrasados. Mostrar a hora da última sincronização para o gerente interpretar os totais. |

## 10. Instalação, segurança e suporte

Distribuir instalador e atualizações assinadas. Começar pelo sistema operacional e pelos modelos de impressora, leitor, balança e pinpad usados no piloto. Manter matriz de versões homologadas. Baixar atualização em segundo plano, instalar entre atendimentos e testar migração com fila pendente. Preparar backup consistente, validação do banco e recuperação compatível com a versão instalada. [Atualizações assinadas no Tauri](https://v2.tauri.app/plugin/updater/)

O dispositivo e o operador têm permissões distintas. Restringir dados por empresa, centro e papel, usar TLS, proteger credenciais no cofre do sistema e proteger dados locais e backups em repouso. Registrar autor, hora, motivo e aprovação para alteração de preço, desconto excepcional, sangria, cancelamento, reimpressão e reativação. Coletar somente os dados pessoais necessários ao caixa e limitar a retenção por finalidade. Manter credenciais, dados completos de cartão e XML fiscal fora dos logs de diagnóstico.

O suporte deve localizar um incidente pelo número local impresso mesmo antes de a venda chegar ao web. O diagnóstico inclui versão, integridade do catálogo, espaço livre, latência, estado do último backup, falhas de periféricos e operações pendentes com motivo. Testar restauração com uma venda ainda na fila e bloquear uso simultâneo do backup e da instalação original. O gerente precisa saber quem resolve a pendência e se é seguro cobrar, imprimir ou apenas aguardar.

## 11. Ordem de entrega e homologação

| Entrega | Condição para liberar |
| --- | --- |
| 1 · Piloto de balcão | Vincular um caixa pelo web, baixar catálogo completo, abrir turno, vender em dinheiro nos dois modos de estoque, imprimir e reconciliar após queda. Ativar em produção apenas para operações cujo pagamento e método fiscal tenham sido homologados. |
| 2 · Paridade com o web e fiscal | Reproduzir a matriz da seção 1, homologar todos os meios habilitados, modos de emissão, relatório de fechamento e fluxo de recuperação. Executar os mesmos cenários de preço, comissão, caixa, parcelas e estoque no web e no desktop. |
| 3 · Restaurante e toque | Homologar uma jornada completa no salão e outra no balcão touch, com cozinha, conta dividida, falha de impressora e queda de rede. |
| 4 · Operação avançada | Liberar coordenador de salão, cota de estoque, autoatendimento, promoções avançadas e TEF por capacidades homologadas. Implantar em grupos de terminais com telemetria e recuperação testada. |

**Roteiro mínimo de aceite**

1. Derrubar a rede no meio da carga inicial e no meio de uma atualização. Confirmar retomada íntegra, catálogo anterior disponível durante a atualização e fila preservada.
2. Vender simultaneamente a última unidade no web e no desktop em cada modo. Conferir estoque, insumos, falta informada e número de movimentos. Repetir com duas unidades de uma composição que usam o mesmo insumo.
3. Desligar o computador após a gravação local e após o servidor receber o lote. Recuperar a mesma venda, parcelas e sessão. Repetir com virada de dia, fechamento cego e venda cancelada.
4. Interromper o retorno do Pix ou TEF em um pagamento dividido. Recuperar o resultado da primeira parte e cobrar apenas o saldo restante. Conferir que a gaveta contabilizou apenas dinheiro.
5. Executar emissão automática, sob consulta e manual em homologação. Testar emissão normal, SEFAZ indisponível com servidor acessível, loja isolada com emissor local e loja isolada sem emissor apto. Conferir mensagem ao operador, DANFE, chave, XML e protocolo após retorno.
6. Simular nota autorizada com resposta perdida, rejeição de item, certificado vencendo e cancelamento após a emissão. Reabrir o aplicativo e consultar a venda pelo histórico. Conferir uma única cobrança e o vínculo de cada tentativa fiscal.
7. Abrir mesa com duas bebidas e um prato, enviar a rodada, derrubar a conexão, acrescentar uma bebida e dividir a conta entre duas pessoas. Conferir o que cada setor recebeu e a soma dos pagamentos até o último centavo.
8. Medir as metas da seção 3 durante uma sincronização extensa. Restaurar backup em equipamento substituto, revogar o antigo e verificar que vendas, numeração fiscal e relatórios continuam conciliáveis.

Antes do piloto, registrar para cada loja o hardware de referência, volume real do catálogo, política de estoque, prazo de autorização offline, meios de pagamento, UF e método fiscal disponível durante queda. Esses dados determinam quais operações o caixa pode oferecer ao atendente em cada estado da conexão.
