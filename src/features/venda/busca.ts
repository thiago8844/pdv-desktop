import { escalar } from "./calculos";

/** O que o operador digitou no campo de busca: o produto procurado e, se houver, a quantidade pedida com "3*". */
export type BuscaDigitada = { quantidade: string | null; termo: string };

const COM_MULTIPLICADOR = /^\s*(\d{1,6}(?:[.,]\d{1,3})?)\s*\*\s*([\s\S]*)$/;

/**
 * "3*7891234" busca 7891234 e pede 3 unidades. Quantidade zero não vale: o texto inteiro vira busca.
 * Só o asterisco multiplica; "x" aparece em nomes de produto ("2x4").
 */
export function analisarBusca(digitado: string): BuscaDigitada {
  const partes = COM_MULTIPLICADOR.exec(digitado);
  if (partes) {
    const quantidade = escalar(partes[1], 3);
    if (quantidade !== null && quantidade > 0n) return { quantidade: partes[1], termo: partes[2].trim() };
  }
  return { quantidade: null, termo: digitado.trim() };
}
