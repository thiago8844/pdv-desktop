import type { ProdutoFiscalIncompleto } from "@/lib/comandos";

/** Aviso na linha do item: a venda segue, mas a NFC-e seria rejeitada. Nada aparece com o cadastro em ordem. */
export function AvisoFiscalDoProduto({ produto, incompletos }: { produto: number; incompletos: ProdutoFiscalIncompleto[] }) {
  const incompleto = incompletos.find((item) => item.id === produto);
  if (!incompleto) return null;
  return (
    <span className="block text-xs text-orange-700" role="status">
      Cadastro fiscal incompleto: {incompleto.problemas.join(" ")} A venda segue, mas a NFC-e será rejeitada. Corrija o produto no sistema.
    </span>
  );
}
