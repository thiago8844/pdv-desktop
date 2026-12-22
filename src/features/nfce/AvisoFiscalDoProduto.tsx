import type { ProdutoFiscalIncompleto } from "@/lib/comandos";

/** Texto do aviso de cadastro fiscal do item, ou `null` quando o cadastro está em ordem. */
export function mensagemFiscalDoProduto(produto: number, incompletos: ProdutoFiscalIncompleto[]): string | null {
  const incompleto = incompletos.find((item) => item.id === produto);
  if (!incompleto) return null;
  return `Cadastro fiscal incompleto: ${incompleto.problemas.join(" ")} A venda segue, mas a NFC-e será rejeitada. Corrija o produto no sistema.`;
}
