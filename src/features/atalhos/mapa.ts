// A única tabela de atalhos do PDV. A ajuda, a barra de rodapé e as teclas desenhadas nos botões saem daqui;
// quem executa cada ação é o componente dono dela (`useAtalho`).

export const GRUPOS = ["Venda", "Pagamento", "Caixa", "Geral"] as const;
export type Grupo = (typeof GRUPOS)[number];

type Definicao = {
  /** A primeira é a que aparece na tela; as outras são apelidos. */
  teclas: readonly string[];
  rotulo: string;
  grupo: Grupo;
  /** Texto no lugar das teclas, para uma faixa como "Alt+1 a 9". */
  resumo?: string;
  /** `false` tira da ajuda (as outras teclas da faixa). */
  naAjuda?: false;
};

export const ATALHOS = {
  buscar: { teclas: ["F2"], rotulo: "Buscar produto", grupo: "Venda" },
  quantidade: { teclas: ["F3"], rotulo: "Alterar a quantidade do item selecionado", grupo: "Venda" },
  cliente: { teclas: ["F4"], rotulo: "Identificar o cliente", grupo: "Venda" },
  vendedor: { teclas: ["F5"], rotulo: "Escolher o vendedor", grupo: "Venda" },
  descontoDoItem: { teclas: ["F6"], rotulo: "Desconto no item selecionado", grupo: "Venda" },
  descontoDaVenda: { teclas: ["F7"], rotulo: "Desconto na venda toda", grupo: "Venda" },
  observacao: { teclas: ["F8"], rotulo: "Observação da venda", grupo: "Venda" },
  itemAnterior: { teclas: ["ArrowUp"], rotulo: "Selecionar o item de cima", grupo: "Venda" },
  proximoItem: { teclas: ["ArrowDown"], rotulo: "Selecionar o item de baixo", grupo: "Venda" },
  maisUm: { teclas: ["+"], rotulo: "Mais uma unidade do item selecionado", grupo: "Venda" },
  menosUm: { teclas: ["-"], rotulo: "Menos uma unidade do item selecionado", grupo: "Venda" },
  removerItem: { teclas: ["Delete"], rotulo: "Tirar o item selecionado da venda", grupo: "Venda" },
  limparVenda: { teclas: ["Ctrl+Delete"], rotulo: "Limpar a venda inteira", grupo: "Venda" },

  forma1: { teclas: ["Alt+1"], rotulo: "Escolher a forma de pagamento pela posição", grupo: "Pagamento", resumo: "Alt+1 a 9" },
  forma2: { teclas: ["Alt+2"], rotulo: "Forma de pagamento 2", grupo: "Pagamento", naAjuda: false },
  forma3: { teclas: ["Alt+3"], rotulo: "Forma de pagamento 3", grupo: "Pagamento", naAjuda: false },
  forma4: { teclas: ["Alt+4"], rotulo: "Forma de pagamento 4", grupo: "Pagamento", naAjuda: false },
  forma5: { teclas: ["Alt+5"], rotulo: "Forma de pagamento 5", grupo: "Pagamento", naAjuda: false },
  forma6: { teclas: ["Alt+6"], rotulo: "Forma de pagamento 6", grupo: "Pagamento", naAjuda: false },
  forma7: { teclas: ["Alt+7"], rotulo: "Forma de pagamento 7", grupo: "Pagamento", naAjuda: false },
  forma8: { teclas: ["Alt+8"], rotulo: "Forma de pagamento 8", grupo: "Pagamento", naAjuda: false },
  forma9: { teclas: ["Alt+9"], rotulo: "Forma de pagamento 9", grupo: "Pagamento", naAjuda: false },
  condicao: { teclas: ["Alt+P"], rotulo: "Parcelas da forma de pagamento", grupo: "Pagamento" },
  combinarFormas: { teclas: ["F9"], rotulo: "Combinar com outra forma de pagamento", grupo: "Pagamento" },
  dinheiroRecebido: { teclas: ["F10"], rotulo: "Dinheiro recebido (troco)", grupo: "Pagamento" },
  finalizar: { teclas: ["F12", "Ctrl+Enter"], rotulo: "Finalizar a venda", grupo: "Pagamento" },
  emitirNfce: { teclas: ["Alt+N"], rotulo: "Emitir a NFC-e da venda registrada", grupo: "Pagamento" },
  imprimirDanfe: { teclas: ["Alt+D"], rotulo: "Imprimir o DANFE da NFC-e emitida", grupo: "Pagamento" },
  imprimir: { teclas: ["Ctrl+P"], rotulo: "Imprimir o comprovante da venda registrada", grupo: "Pagamento" },

  vendasDoCaixa: { teclas: ["Alt+V"], rotulo: "Vendas do caixa (cancelar venda)", grupo: "Caixa" },
  clientes: { teclas: ["Alt+C"], rotulo: "Clientes: cadastrar e consultar", grupo: "Caixa" },
  sangria: { teclas: ["Alt+S"], rotulo: "Sangria", grupo: "Caixa" },
  suprimento: { teclas: ["Alt+U"], rotulo: "Suprimento", grupo: "Caixa" },
  contingencia: { teclas: ["Alt+K"], rotulo: "Notas em contingência (transmitir)", grupo: "Caixa" },
  pendenciasFiscais: { teclas: ["Alt+G"], rotulo: "NFC-e com pendência (tentar de novo)", grupo: "Caixa" },
  fecharCaixa: { teclas: ["Alt+F"], rotulo: "Fechar o caixa", grupo: "Caixa" },

  telaCheia: { teclas: ["F11"], rotulo: "Entrar e sair da tela cheia", grupo: "Geral" },
  menu: { teclas: ["Alt+M"], rotulo: "Voltar ao menu do PDV", grupo: "Geral" },
  ajuda: { teclas: ["F1"], rotulo: "Mostrar e esconder esta ajuda", grupo: "Geral" },
} as const satisfies Record<string, Definicao>;

export type IdDoAtalho = keyof typeof ATALHOS;

export const IDS_DOS_ATALHOS = Object.keys(ATALHOS) as IdDoAtalho[];

/** Qual atalho cada combinação aciona. */
export const IDS_POR_COMBINACAO: ReadonlyMap<string, IdDoAtalho> = new Map(
  IDS_DOS_ATALHOS.flatMap((id) => ATALHOS[id].teclas.map((tecla): [string, IdDoAtalho] => [tecla, id])),
);

/** Segurar a tecla repete a ação (subir e descer a lista, somar unidades); nos demais, só o primeiro toque vale. */
export const PODE_REPETIR: ReadonlySet<IdDoAtalho> = new Set(["itemAnterior", "proximoItem", "maisUm", "menosUm"]);

export const teclaDe = (id: IdDoAtalho): string => ATALHOS[id].teclas[0];

const FORMAS = [
  "forma1", "forma2", "forma3", "forma4", "forma5", "forma6", "forma7", "forma8", "forma9",
] as const satisfies readonly IdDoAtalho[];

/** O atalho da N-ésima forma de pagamento (1 a 9). */
export const atalhoDaForma = (posicao: number): IdDoAtalho | null => FORMAS[posicao - 1] ?? null;
