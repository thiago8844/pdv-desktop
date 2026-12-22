import { createPortal } from "react-dom";

import { centavosDe, emReais } from "./calculos";
import type { ReciboDaVenda } from "./Comprovante";

const dinheiro = (texto: string) => emReais(centavosDe(texto)).replace(/\s/g, " ");
const data = (iso: string) => iso.split("-").reverse().join("/");

/** Parcelas que ficaram em aberto: é o que a nota promissória cobre. */
export function parcelasDaPromissoria(recibo: ReciboDaVenda) {
  return recibo.pagamentos.filter((pagamento) => pagamento.a_prazo).flatMap((pagamento) => pagamento.parcelas_detalhe);
}

export const temPromissoria = (recibo: ReciboDaVenda) => parcelasDaPromissoria(recibo).length > 0;

// Nota promissória das parcelas a prazo. Escondida na tela, sai na impressão (veja `index.css`). O texto é o de modelo
// comum: o gerente confere com o contador se o dele exige outra redação. Sem cliente, o nome e o documento ficam em
// branco para preencher à mão.
export function NotaPromissoria({ recibo }: { recibo: ReciboDaVenda }) {
  const parcelas = parcelasDaPromissoria(recibo);
  const total = parcelas.reduce((soma, parcela) => soma + centavosDe(parcela.valor), 0n);
  const emissao = new Date(recibo.ocorrido_em);
  return createPortal(
    <div className="promissoria-impressao" aria-hidden>
      <div className="text-center">
        {recibo.empresa && <p className="font-bold">{recibo.empresa}</p>}
        {recibo.documento && <p>CNPJ {recibo.documento}</p>}
        <p className="font-bold">NOTA PROMISSÓRIA</p>
        <p>Venda nº {recibo.numero_local}</p>
      </div>
      <hr />
      <p>
        Valor: <strong>{emReais(total)}</strong>
      </p>
      {parcelas.map((parcela) => (
        <div key={parcela.numero} className="flex justify-between">
          <span>
            Parcela {parcela.numero}/{parcelas.length} · venc. {data(parcela.vencimento)}
          </span>
          <span className="whitespace-nowrap">{dinheiro(parcela.valor)}</span>
        </div>
      ))}
      <hr />
      <p>
        Pagarei por esta única via de NOTA PROMISSÓRIA a {recibo.empresa ?? "o credor"}
        {recibo.documento ? `, CNPJ ${recibo.documento},` : ""} ou à sua ordem, nos vencimentos acima, a quantia de {emReais(total)} em moeda
        corrente nacional, referente à venda nº {recibo.numero_local}.
      </p>
      <p className="mt-2">Emitida em {emissao.toLocaleDateString("pt-BR")}.</p>
      <p className="mt-4">
        Devedor: {recibo.cliente ?? "______________________________"}
      </p>
      <p>CPF/CNPJ: {recibo.clienteDocumento ?? "______________________"}</p>
      <p className="mt-6 text-center">______________________________</p>
      <p className="text-center">Assinatura do devedor</p>
    </div>,
    document.body,
  );
}
