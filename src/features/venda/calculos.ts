import type { ProdutoDoCatalogo } from "@/lib/comandos";

// Só para mostrar o total ao operador: quem confere e grava a venda é o núcleo, com a mesma conta em inteiros.
// Preço em 1/100.000 de real, quantidade em milésimos, total em centavos.

export type Linha = {
  produto: ProdutoDoCatalogo;
  quantidade: string;
  /** Preço digitado, usado só quando o produto não tem preço no catálogo. */
  preco: string;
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

/** Soma 1 à quantidade digitada, mantendo até três casas. */
export function maisUm(quantidade: string): string {
  const atual = escalar(quantidade, 3) ?? 0n;
  const novo = atual + 1000n;
  const inteiro = novo / 1000n;
  const fracao = (novo % 1000n).toString().padStart(3, "0").replace(/0+$/, "");
  return fracao ? `${inteiro},${fracao}` : `${inteiro}`;
}
