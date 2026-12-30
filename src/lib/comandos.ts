// Única porta de entrada para o núcleo Rust: as telas não chamam `invoke` direto.
import { invoke } from "@tauri-apps/api/core";

export type Erro = { codigo: string; mensagem: string };

export type DadosDoTerminal = {
  configurado: boolean;
  empresa: {
    razao_social: string;
    nome_fantasia: string | null;
    cnpj: string | null;
    cidade: string | null;
    uf: string | null;
  } | null;
};

export type EstadoDoTerminal = {
  url: string;
  terminal: { id: number; codigo: string; nome: string; removido: boolean };
  revogado: boolean;
  dados: DadosDoTerminal | null;
};

export type Operador = { id: number; nome: string; email: string };

export type OperadorLogado = {
  operador: { id: number; nome: string };
  permissoes: { administrador: boolean; aplicar_desconto: boolean; cancelar_venda: boolean; configurar_pdv: boolean };
  desconto_maximo_percentual: string;
};

export const estadoDoTerminal = () => invoke<EstadoDoTerminal | null>("estado_do_terminal");
export const ativarTerminal = (chave: string) => invoke<void>("ativar_terminal", { chave });
export const atualizarTerminal = () => invoke<void>("atualizar_terminal");

export type Comprovante = "DESATIVADO" | "CLIQUE" | "AUTOMATICA";
export type NotaPromissoria = "DESATIVADO" | "CLIQUE";
export type PoliticaNfce = "nfc_nao" | "nfc_perguntar" | "nfc_automatica";
export type ModoBusca = "autocomplete" | "memoria" | "pesquisa";

export type Turno = { nome: string; inicio: string; fim: string };

export type CaixaLocal = {
  codigo: string;
  nome: string;
  centro_custo_id: number | null;
  serie_nfce: number | null;
  numero_nfce: number | null;
};

export type Operacao = {
  modo_busca: ModoBusca;
  validar_estoque: boolean;
  controlar_caixa: boolean;
  turnos_habilitados: boolean;
  turnos: Turno[];
  permitir_sangria: boolean;
  permitir_suprimento: boolean;
  exigir_motivo_movimentacao: boolean;
  conferencia_cega: boolean;
  exigir_justificativa_diferenca: boolean;
  alerta_saldo_maximo: string | null;
  exigir_cliente: boolean;
  exigir_cliente_saldo_aberto: boolean;
  permitir_venda_prazo: boolean;
  permitir_alterar_preco: boolean;
  permitir_desconto: boolean;
  desconto_maximo_percentual: string;
  permitir_troco: boolean;
  permitir_cupons_espera: boolean;
  operador_pode_cancelar: boolean;
};

export type ConfiguracaoPdv = {
  centro_custo_id: number | null;
  plano_contas_id: number | null;
  comprovante: Comprovante;
  nota_promissoria: NotaPromissoria;
  nfce: PoliticaNfce;
  caixa: CaixaLocal;
  operacao: Operacao;
};

export type OpcoesPdv = {
  centros: { id: number; nome: string }[];
  planos_entrada: { id: number; codigo: string; nome: string; rotulo: string }[];
};

export const lerConfiguracaoPdv = () => invoke<ConfiguracaoPdv>("ler_configuracao_pdv");
export const salvarConfiguracaoPdv = (configuracao: ConfiguracaoPdv) =>
  invoke<void>("salvar_configuracao_pdv", { configuracao });
export const buscarOpcoesPdv = () => invoke<OpcoesPdv>("buscar_opcoes_pdv");

export type CaixaAberto = {
  operacao_id: string;
  aberto_por: { id: number; nome: string };
  turno: string | null;
  valor_abertura: string;
  aberto_em: string;
  servidor_caixa_id: number | null;
};

export type Abertura = {
  controlar_caixa: boolean;
  turnos_habilitados: boolean;
  turnos: Turno[];
  permitir_sangria: boolean;
  permitir_suprimento: boolean;
  exigir_motivo_movimentacao: boolean;
  conferencia_cega: boolean;
  exigir_justificativa_diferenca: boolean;
  /** O PDV permite desconto (o operador ainda precisa da permissão dele). */
  permitir_desconto: boolean;
  comprovante: Comprovante;
  nota_promissoria: NotaPromissoria;
  nfce: PoliticaNfce;
};

export type ValoresDoCaixa = {
  abertura: string;
  vendas_em_dinheiro: string;
  suprimentos: string;
  sangrias: string;
  quantidade_vendas: number;
  /** Dinheiro que deveria estar na gaveta. */
  saldo: string;
};
/** `valores` é `null` na conferência cega. */
export type ResumoDoCaixa = { valores: ValoresDoCaixa | null; acima_do_limite: boolean };
/** `esperado` e `diferenca` são `null` na conferência cega. */
export type Fechamento = { esperado: string | null; contado: string; diferenca: string | null };
export type Movimento = "sangria" | "suprimento";

export type ResumoDaFila = { pendentes: number; aviso: string | null };

export const estadoDoCaixa = () => invoke<CaixaAberto | null>("estado_do_caixa");
export const opcoesDeAbertura = () => invoke<Abertura>("opcoes_de_abertura");
export const abrirCaixa = (valor: string, turno: string | null) => invoke<CaixaAberto>("abrir_caixa", { valor, turno });
export const resumoDoCaixa = () => invoke<ResumoDoCaixa | null>("resumo_do_caixa");
export const movimentarCaixa = (movimento: Movimento, valor: string, motivo: string) =>
  invoke<void>("movimentar_caixa", { movimento, valor, motivo });
export const fecharCaixa = (valorContado: string, motivo: string) =>
  invoke<Fechamento>("fechar_caixa", { valorContado, motivo });
export const sincronizarFila = () => invoke<ResumoDaFila>("sincronizar_fila");
export const estadoDaFila = () => invoke<ResumoDaFila>("estado_da_fila");

export type SituacaoDoCatalogo = {
  baixado: boolean;
  produtos: number;
  formas_pagamento: number;
  vendedores: number;
};

export const sincronizarCatalogo = () => invoke<SituacaoDoCatalogo>("sincronizar_catalogo");
export const estadoDoCatalogo = () => invoke<SituacaoDoCatalogo>("estado_do_catalogo");

export type ProdutoDoCatalogo = {
  id: number;
  nome: string;
  codigo: string | null;
  codigo_barras: string | null;
  unidade: string | null;
  estoque_inteiro: boolean;
  /** Texto decimal com até 5 casas; `null` quando o produto não tem preço. */
  preco: string | null;
  /** Saldo de estoque informado pelo servidor na última sincronização. Só informativo. */
  saldo: string | null;
};

/** `desconto`: reais ("5,00") ou percentual ("10%"); vazio é sem desconto. */
export type ItemDaVenda = { id: number; quantidade: string; valor_unitario: string | null; desconto: string | null };
export type PagamentoDaVenda = {
  forma_id: number;
  condicao_id: number;
  valor: string;
  /** AAAA-MM-DD e intervalo ("P1M"): só valem para condição parcelada; sem eles, daqui a um mês e mensal. */
  primeiro_vencimento?: string;
  periodicidade?: string;
};
export type Condicao = { id: number; grupo: string; parcelas: number; a_prazo: boolean; taxa: string; acrescimo: string };
export type FormaDePagamento = { id: number; nome: string; tipo: string; condicoes: Condicao[] };
/** Contas do núcleo enquanto o operador escolhe as formas. Valores em reais com ponto ("12.30"). */
export type TotaisDaVenda = { bruto: string; descontos: string; liquido: string };
export type PreviaDaVenda = {
  bruto: string;
  descontos: string;
  /** Os itens depois dos descontos: o que as formas de pagamento precisam cobrir. */
  total_itens: string;
  acrescimos: string;
  total: string;
  /** O que falta cobrir dos itens; negativo se as formas passaram do total. */
  restante: string;
  dinheiro: string;
  a_prazo: string;
  /** Cada forma com as parcelas que a venda vai gerar, na ordem escolhida. */
  pagamentos: PagamentoRegistrado[];
};
export type ItemDoComprovante = {
  nome: string;
  quantidade: string;
  unidade: string | null;
  valor_unitario: string;
  desconto: string;
  subtotal: string;
};
export type ParcelaRegistrada = { numero: number; valor: string; /** AAAA-MM-DD */ vencimento: string };
export type PagamentoRegistrado = {
  forma: string;
  valor: string;
  parcelas: number;
  a_prazo: boolean;
  parcelas_detalhe: ParcelaRegistrada[];
};
export type VendaRegistrada = {
  operacao_id: string;
  numero_local: number;
  /** Instante da venda, no formato da fila (ISO com fuso). */
  ocorrido_em: string;
  itens: ItemDoComprovante[];
  bruto: string;
  descontos: string;
  acrescimos: string;
  vendedor: string | null;
  observacao: string | null;
  total: string;
  pagamentos: PagamentoRegistrado[];
  /** Só quando parte da venda é paga em dinheiro. */
  entregue: string | null;
  troco: string | null;
};

export const buscarProdutos = (termo: string) => invoke<ProdutoDoCatalogo[]>("buscar_produtos", { termo });
export type Vendedor = { id: number; nome: string };
export const vendedoresDoCatalogo = () => invoke<Vendedor[]>("vendedores_do_catalogo");
export const formasDePagamento = () => invoke<FormaDePagamento[]>("formas_de_pagamento");
export const totaisDaVenda = (itens: ItemDaVenda[], desconto: string | null) =>
  invoke<TotaisDaVenda>("totais_da_venda", { itens, desconto });
export const previaDaVenda = (itens: ItemDaVenda[], pagamentos: PagamentoDaVenda[], desconto: string | null) =>
  invoke<PreviaDaVenda>("previa_da_venda", { entrada: { itens, pagamentos, desconto } });
export type ClienteBuscado = { id: number; nome: string; documento: string | null };
export type ClienteNovo = { operacao_id: string; nome: string; documento: string | null };
/** Quem compra: um cliente do servidor, ou um cadastrado aqui e ainda na fila de envio. */
export type ClienteDaVenda = { nome: string; documento: string | null } & (
  | { tipo: "existente"; id: number }
  | { tipo: "novo"; operacao_id: string }
);

export type VendaDoCaixa = {
  operacao_id: string;
  numero_local: number;
  ocorrido_em: string;
  total: string;
  formas: string[];
  /** O servidor já recebeu a venda. */
  enviada: boolean;
  cancelada: boolean;
  pode_cancelar: boolean;
};
export type DetalhesDaVenda = VendaRegistrada & { cliente: string | null };
export const detalhesDaVenda = (venda: string) => invoke<DetalhesDaVenda>("detalhes_da_venda", { venda });
/** Traz do servidor a NFC-e e o cancelamento das vendas, inclusive o que foi feito pelo sistema web. */
export const sincronizarVendas = (vendas: string[]) => invoke<void>("sincronizar_vendas", { vendas });
export const vendasDoCaixa = () => invoke<VendaDoCaixa[]>("vendas_do_caixa");
/** `cancelarNota`: a venda tem NFC-e autorizada e o motivo também serve de justificativa para cancelá-la (15 a 255 caracteres). */
export const cancelarVenda = (venda: string, motivo: string, cancelarNota = false) =>
  invoke<void>("cancelar_venda", { venda, motivo, cancelarNota });

/** Cadastro de cliente feito neste computador e o que aconteceu com o envio. */
export type CadastroDeCliente = {
  operacao_id: string;
  nome: string;
  documento: string | null;
  ocorrido_em: string;
  situacao: "pendente" | "enviado" | "recusado";
  cliente_id: number | null;
  mensagem: string | null;
};
export const cadastrosDeClientes = () => invoke<CadastroDeCliente[]>("cadastros_de_clientes");
export const buscarClientes = (termo: string) => invoke<ClienteBuscado[]>("buscar_clientes", { termo });
export const cadastrarCliente = (nome: string, documento: string) =>
  invoke<ClienteNovo>("cadastrar_cliente", { nome, documento });

export type VendaParaRegistrar = {
  itens: ItemDaVenda[];
  pagamentos: PagamentoDaVenda[];
  valorEntregue: string | null;
  desconto: string | null;
  vendedorId: number | null;
  observacao: string | null;
  cliente: ClienteDaVenda | null;
};

export const registrarVenda = ({ itens, pagamentos, valorEntregue, desconto, vendedorId, observacao, cliente }: VendaParaRegistrar) =>
  invoke<VendaRegistrada>("registrar_venda", {
    entrada: {
      itens,
      pagamentos,
      valor_entregue: valorEntregue,
      desconto,
      vendedor_id: vendedorId,
      observacao,
      cliente: !cliente
        ? null
        : cliente.tipo === "existente"
          ? { tipo: "existente", id: cliente.id }
          : { tipo: "novo", operacao_id: cliente.operacao_id },
    },
  });

export const desvincularTerminal = () => invoke<void>("desvincular_terminal");
export const listarOperadores = () => invoke<Operador[]>("listar_operadores");
export const entrar = (email: string, senha: string) => invoke<OperadorLogado>("entrar", { email, senha });
export const operadorLogado = () => invoke<OperadorLogado | null>("operador_logado");
export const sair = () => invoke<void>("sair");

export function mensagemDeErro(erro: unknown): string {
  if (typeof erro === "object" && erro && "mensagem" in erro) return String(erro.mensagem);
  return String(erro);
}

export type SituacaoDoCertificado = "valido" | "vencendo" | "vencido" | "desconhecida";

/** Configuração da NFC-e no servidor. O CSC nunca vem inteiro: só se está preenchido e os 4 últimos caracteres. */
export type ConfiguracaoNfce = {
  modulo_ativo: boolean;
  ativo: boolean;
  serie: number | null;
  proximo_numero: number | null;
  csc_id: string | null;
  csc_preenchido: boolean;
  csc_final: string | null;
  ambiente: "homologacao" | "producao" | null;
  token_configurado: boolean;
  certificado: { nome: string | null; validade: string | null; dias_restantes: number | null; situacao: SituacaoDoCertificado };
  politica: string | null;
  simulado: boolean;
  pronto: boolean;
  pendencias: string[];
  pode_editar: boolean;
};

export type DadosDaConfiguracaoNfce = {
  ativo: boolean;
  serie: number | null;
  proximo_numero: number | null;
  csc_id: string | null;
  csc: string | null;
};

export const lerConfiguracaoNfce = () => invoke<ConfiguracaoNfce>("ler_configuracao_nfce");
export const salvarConfiguracaoNfce = (dados: DadosDaConfiguracaoNfce) =>
  invoke<ConfiguracaoNfce>("salvar_configuracao_nfce", { dados });

export type SituacaoDaNfce = "pendente" | "emitindo" | "autorizada" | "contingencia" | "rejeitada" | "incerta" | "cancelada";

/** NFC-e de uma venda neste computador. `venda` é o id da operação que registrou a venda. */
export type NotaDaVenda = {
  venda: string;
  situacao: SituacaoDaNfce;
  nfce_id: number | null;
  numero: number | null;
  serie: number | null;
  chave: string | null;
  imprimivel: boolean;
  codigo: string | null;
  /** Orientação para o operador: o motivo da recusa ou o que fazer em seguida. */
  mensagem: string | null;
  /** Detalhes técnicos da recusa, um por linha. */
  erros: string[];
  cpf: string | null;
  email: string | null;
  tentativas: number;
  atualizado_em: string;
};

/** `motivoDaContingencia` (15 a 255 caracteres) pede a nota em contingência offline: só quando o emissor não responde. */
export const emitirNfce = (venda: string, cpf: string | null, email: string | null, motivoDaContingencia: string | null = null) =>
  invoke<NotaDaVenda>("emitir_nfce", { venda, cpf, email, motivoDaContingencia });
export const notaDaVenda = (venda: string) => invoke<NotaDaVenda | null>("nota_da_venda", { venda });
export const consultarNfce = (venda: string) => invoke<NotaDaVenda>("consultar_nfce", { venda });
export const cancelarNfce = (venda: string, justificativa: string) =>
  invoke<NotaDaVenda>("cancelar_nfce", { venda, justificativa });

/** Baixa o DANFE (se ainda não estiver no computador) e abre o PDF no leitor do sistema. Devolve o caminho do arquivo. */
export const imprimirDanfe = (venda: string) => invoke<string>("imprimir_danfe", { venda });

export type NotaEmContingencia = { id: number; numero: number | null; serie: number | null; valor: number | null; horas: number };

/** NFC-e da empresa (de todos os computadores) esperando a SEFAZ. */
export type SituacaoDaContingencia = {
  quantidade: number;
  horas_da_mais_antiga: number;
  /** Perto do prazo da SEFAZ (20 horas ou mais de espera). */
  urgente: boolean;
  notas: NotaEmContingencia[];
};

export type ResultadoDaTransmissao = {
  pendentes: number;
  autorizadas: number;
  rejeitadas: number;
  aguardando: number;
  mensagem: string;
  situacao: SituacaoDaContingencia;
};

export type ResultadoDaConsulta = { ok: boolean; mensagem: string; status: string };

export const situacaoDaContingencia = () => invoke<SituacaoDaContingencia>("situacao_da_contingencia");
export const transmitirContingencia = () => invoke<ResultadoDaTransmissao>("transmitir_contingencia");
export const consultarContingencia = (id: number) => invoke<ResultadoDaConsulta>("consultar_contingencia", { id });

export type MotivoDaPendencia = "nao_saiu" | "interrompida" | "rejeitada" | "incerta" | "sem_nota";
export type PendenciaFiscal = {
  venda: string;
  numero_local: number;
  ocorrido_em: string;
  total: string;
  motivo: MotivoDaPendencia;
  codigo: string | null;
  mensagem: string | null;
  erros: string[];
  tentativas: number;
  cpf: string | null;
  email: string | null;
  atualizado_em: string;
  /** Horas desde a venda. */
  horas: number;
  pode_tentar_de_novo: boolean;
};
export type ResultadoDoReenvio = {
  tentadas: number;
  emitidas: number;
  rejeitadas: number;
  falharam: number;
  interrompido: boolean;
  mensagem: string;
};

export const pendenciasFiscais = () => invoke<PendenciaFiscal[]>("pendencias_fiscais");
export const reenviarNfcePendentes = () => invoke<ResultadoDoReenvio>("reenviar_nfce_pendentes");

export type ProdutoFiscalIncompleto = { id: number; nome: string; problemas: string[] };
/** Produtos que a NFC-e rejeitaria por cadastro fiscal incompleto. Nunca falha: sem rede, vale a última lista. */
export const produtosFiscaisIncompletos = () => invoke<ProdutoFiscalIncompleto[]>("produtos_fiscais_incompletos");

// --- Impressora térmica e gaveta
export type ConexaoDaImpressora =
  | { tipo: "nenhuma" }
  | { tipo: "rede"; endereco: string; porta: number }
  | { tipo: "compartilhada"; servidor: string; nome: string; usuario: string | null }
  | { tipo: "cups"; fila: string }
  | { tipo: "sistema"; nome: string | null }
  | { tipo: "dispositivo"; caminho: string };
export type QuandoAbrirAGaveta = "nunca" | "dinheiro" | "sempre";
export type ConfiguracaoDaImpressora = {
  conexao: ConexaoDaImpressora;
  /** Caracteres por linha: 32 (58 mm), 42 ou 48 (80 mm). */
  colunas: number;
  cortar: boolean;
  abrir_gaveta: QuandoAbrirAGaveta;
  /** 0 (pino 2) ou 1 (pino 5). */
  pino_da_gaveta: number;
  pagina_de_codigos: number;
  /** Só nas leituras: a senha do compartilhamento está no cofre do sistema. */
  tem_senha?: boolean;
};
export type LinhaTermica = {
  texto: string;
  alinhamento?: "esquerda" | "centro" | "direita";
  negrito?: boolean;
  grande?: boolean;
};

export const lerConfiguracaoDaImpressora = () => invoke<ConfiguracaoDaImpressora>("ler_configuracao_impressora");
/** `senha`: ausente mantém a atual; vazia apaga; texto substitui. */
export const salvarConfiguracaoDaImpressora = (configuracao: ConfiguracaoDaImpressora, senha?: string) =>
  invoke<void>("salvar_configuracao_impressora", { configuracao, senha: senha ?? null });
export const imprimirTermico = (linhas: LinhaTermica[]) => invoke<void>("imprimir_termico", { linhas });
/** "Salvar como" em PDF: devolvem o caminho gravado, ou `null` se o operador desistiu. */
export const salvarPdf = (nome: string, linhas: LinhaTermica[], colunas: number) =>
  invoke<string | null>("salvar_pdf", { nome, linhas, colunas });
export const salvarDanfe = (venda: string) => invoke<string | null>("salvar_danfe", { venda });
export const abrirGaveta = () => invoke<void>("abrir_gaveta");
export const testarImpressora = () => invoke<void>("testar_impressora");
export type ImpressoraDoSistema = { nome: string; padrao: boolean };
export const impressorasDoSistema = () => invoke<ImpressoraDoSistema[]>("impressoras_do_sistema");

// --- Atualização automática
export type OfertaDeAtualizacao = {
  versao: string;
  notas: string | null;
  publicada_em: string | null;
  url: string;
  nome_do_arquivo: string;
  tamanho: number;
  obrigatoria: boolean;
};
export type ResultadoDaInstalacao = { resultado: "reiniciando" } | { resultado: "manual"; arquivo: string };

export const versaoDoAplicativo = () => invoke<string>("versao_do_aplicativo");
export const verificarAtualizacao = () => invoke<OfertaDeAtualizacao | null>("verificar_atualizacao");
export const instalarAtualizacao = () => invoke<ResultadoDaInstalacao>("instalar_atualizacao");

// --- Cliente bloqueado
export type Bloqueio = { mensagem: string; desde_ms: number };
/** O que está guardado no computador (instantâneo, sem rede). */
export const situacaoDoBloqueio = () => invoke<Bloqueio | null>("situacao_do_bloqueio");
/** Confere com o servidor se a empresa continua bloqueada; sem conexão devolve o que já se sabia. */
export const verificarBloqueio = () => invoke<Bloqueio | null>("verificar_bloqueio");
