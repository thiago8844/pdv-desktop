import type { FormaDePagamento, PagamentoDaVenda, ProdutoDoCatalogo } from "@/lib/comandos";

// Só para mostrar o total ao operador: quem confere e grava a venda é o núcleo, com a mesma conta em inteiros.
// Preço em 1/100.000 de real, quantidade em milésimos, total em centavos.

export type Linha = {
  produto: ProdutoDoCatalogo;
  quantidade: string;
  /** Preço digitado, usado só quando o produto não tem preço no catálogo. */
  preco: string;
  /** Desconto digitado no item: reais ("5,00") ou percentual ("10%"). */
  desconto: string;
};

/** Lê um decimal não negativo (vírgula ou ponto) multiplicado por 10^casas. `null` se não for válido. */
export function escalar(texto: string, casas: number): bigint | null {
  const partes = /^(\d{0,9})(?:[.,](\d*))?$/.exec(texto.trim());
  if (!partes || (!partes[1] && !partes[2])) return null;
  const fracao = partes[2] ?? "";
  if (fracao.length > casas && /[1-9]/.test(fracao.slice(casas))) return null;
  return BigInt((partes[1] || "0") + fracao.slice(0, casas).padEnd(casas, "0"));
}

export function precoDaLinha(linha: Linha): bigint | null {
  return escalar(linha.produto.preco ?? linha.preco, 5);
}

/** Subtotal em centavos, ou `null` se a quantidade ou o preço não servem. */
export function subtotalDaLinha(linha: Linha): bigint | null {
  const quantidade = escalar(linha.quantidade, 3);
  const preco = precoDaLinha(linha);
  if (quantidade === null || preco === null || quantidade <= 0n || quantidade >= 1_000_000_000n) return null;
  if (linha.produto.estoque_inteiro && quantidade % 1000n !== 0n) return null;
  return (quantidade * preco * 2n + 1_000_000n) / 2_000_000n;
}

/** Total em centavos; `null` se o carrinho está vazio ou alguma linha é inválida. */
export function totalDaVenda(linhas: Linha[]): bigint | null {
  if (linhas.length === 0) return null;
  let total = 0n;
  for (const linha of linhas) {
    const subtotal = subtotalDaLinha(linha);
    if (subtotal === null) return null;
    total += subtotal;
  }
  return total;
}

export function emReais(centavos: bigint): string {
  return (Number(centavos) / 100).toLocaleString("pt-BR", { style: "currency", currency: "BRL" });
}

/** Milésimos em texto, com até três casas e sem zeros que sobram: 2500n vira "2,5". */
function quantidadeEmTexto(milesimos: bigint): string {
  const inteiro = milesimos / 1000n;
  const fracao = (milesimos % 1000n).toString().padStart(3, "0").replace(/0+$/, "");
  return fracao ? `${inteiro},${fracao}` : `${inteiro}`;
}

/** Soma duas quantidades digitadas (o que não for número vale zero), mantendo até três casas. */
export function somarQuantidades(quantidade: string, outra: string): string {
  return quantidadeEmTexto((escalar(quantidade, 3) ?? 0n) + (escalar(outra, 3) ?? 0n));
}

/** Soma 1 à quantidade digitada, mantendo até três casas. */
export const maisUm = (quantidade: string) => somarQuantidades(quantidade, "1");

/** Tira 1 da quantidade, sem passar de 1: para tirar o item da venda, use remover. */
export function menosUm(quantidade: string): string {
  const atual = escalar(quantidade, 3);
  return atual === null || atual <= 1000n ? quantidade : quantidadeEmTexto(atual - 1000n);
}

/** Centavos como texto para digitar ("31,80"). */
export const emTexto = (centavos: bigint) => (Number(centavos) / 100).toFixed(2).replace(".", ",");

/** Lê um valor do núcleo ("12.30", ou "-0.05") em centavos. */
export const centavosDe = (texto: string) => BigInt(texto.replace(".", ""));

/** Uma forma de pagamento na tela. Valor vazio quer dizer "o que falta". */
export type LinhaDePagamento = {
  chave: number;
  forma_id: number;
  condicao_id: number;
  valor: string;
  /** Parcelado: 1º vencimento (AAAA-MM-DD) e intervalo escolhidos; sem eles vale o padrão do núcleo. */
  primeiro_vencimento?: string;
  periodicidade?: string;
};

/**
 * Quanto cada forma cobre dos itens, em centavos. A primeira forma sem valor digitado recebe o que falta; valor
 * inválido, zero ou sem o que receber fica `null`.
 */
export function valoresDasFormas(linhas: LinhaDePagamento[], total: bigint | null): (bigint | null)[] {
  const digitados = linhas.map((linha) => (linha.valor.trim() === "" ? undefined : escalar(linha.valor, 2)));
  const soma = digitados.reduce<bigint>((acumulado, valor) => acumulado + (valor ?? 0n), 0n);
  const vazia = digitados.indexOf(undefined);
  return digitados.map((valor, indice) => {
    if (valor === undefined) {
      if (indice !== vazia || total === null) return null;
      return total - soma > 0n ? total - soma : null;
    }
    return valor !== null && valor > 0n ? valor : null;
  });
}

/** A condição com que uma forma começa: à vista, se ela tiver. */
export const condicaoPadrao = (forma: FormaDePagamento) =>
  (forma.condicoes.find(({ parcelas }) => parcelas === 1) ?? forma.condicoes[0]).id;

/** O que vai para o núcleo, ou `null` se alguma forma ainda não tem valor válido. */
export function pagamentosDaVenda(linhas: LinhaDePagamento[], valores: (bigint | null)[]): PagamentoDaVenda[] | null {
  if (linhas.length === 0 || valores.some((valor) => valor === null)) return null;
  return linhas.map(({ forma_id, condicao_id, primeiro_vencimento, periodicidade }, indice) => ({
    forma_id,
    condicao_id,
    primeiro_vencimento: primeiro_vencimento || undefined,
    periodicidade,
    valor: emTexto(valores[indice] as bigint),
  }));
}
