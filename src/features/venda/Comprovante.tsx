import { createPortal } from "react-dom";

import type { VendaRegistrada } from "@/lib/comandos";

import { centavosDe, emReais } from "./calculos";

export type ReciboDaVenda = VendaRegistrada & {
  cliente: string | null;
  /** Documento do cliente: vira o CPF da NFC-e se o operador não digitar outro. */
  clienteDocumento: string | null;
  operador: string;
  empresa: string | null;
  documento: string | null;
};

const dinheiro = (texto: string) => emReais(centavosDe(texto)).replace(/\s/g, " ");
const unitario = (texto: string) =>
  Number(texto).toLocaleString("pt-BR", { minimumFractionDigits: 2, maximumFractionDigits: 5 });
const quantidade = (texto: string) => Number(texto).toLocaleString("pt-BR", { maximumFractionDigits: 3 });

const Linha = ({ esquerda, direita, forte }: { esquerda: string; direita: string; forte?: boolean }) => (
  <div className={`flex justify-between gap-2 ${forte ? "font-bold" : ""}`}>
    <span>{esquerda}</span>
    <span className="whitespace-nowrap">{direita}</span>
  </div>
);

// Comprovante de 80 mm. Fica escondido na tela e só aparece na impressão (veja `index.css`), direto no `body`,
// fora do diálogo, para a impressão não levar a tela junto. Não tem valor fiscal.
export function Comprovante({ recibo }: { recibo: ReciboDaVenda }) {
  const instante = new Date(recibo.ocorrido_em);
  return createPortal(
    <div className="comprovante-impressao" aria-hidden>
      <div className="text-center">
        {recibo.empresa && <p className="font-bold">{recibo.empresa}</p>}
        {recibo.documento && <p>CNPJ {recibo.documento}</p>}
        <p>COMPROVANTE DE VENDA</p>
        <p>Não é documento fiscal</p>
      </div>
      <p>
        Venda nº {recibo.numero_local} · {instante.toLocaleDateString("pt-BR")}{" "}
        {instante.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" })}
      </p>
      <p>Operador: {recibo.operador}</p>
      {recibo.vendedor && <p>Vendedor: {recibo.vendedor}</p>}
      {recibo.cliente && <p>Cliente: {recibo.cliente}</p>}
      <hr />
      {recibo.itens.map((item, indice) => (
        <div key={indice} className="mb-1">
          <p>{item.nome}</p>
          <Linha
            esquerda={`${quantidade(item.quantidade)} ${item.unidade ?? ""} × ${unitario(item.valor_unitario)}`}
            direita={dinheiro((Number(item.subtotal) + Number(item.desconto)).toFixed(2))}
          />
          {Number(item.desconto) > 0 && <Linha esquerda="  desconto" direita={`- ${dinheiro(item.desconto)}`} />}
        </div>
      ))}
      <hr />
      <Linha esquerda="Itens" direita={dinheiro(recibo.bruto)} />
      {Number(recibo.descontos) > 0 && <Linha esquerda="Descontos" direita={`- ${dinheiro(recibo.descontos)}`} />}
      {Number(recibo.acrescimos) > 0 && <Linha esquerda="Acréscimos" direita={dinheiro(recibo.acrescimos)} />}
      <Linha esquerda="TOTAL" direita={dinheiro(recibo.total)} forte />
      <hr />
      {recibo.pagamentos.map((pagamento, indice) => (
        <Linha
          key={indice}
          esquerda={`${pagamento.forma}${pagamento.parcelas > 1 ? ` ${pagamento.parcelas}x` : ""}${pagamento.a_prazo ? " (a receber)" : ""}`}
          direita={dinheiro(pagamento.valor)}
        />
      ))}
      {recibo.entregue !== null && recibo.troco !== null && (
        <>
          <Linha esquerda="Dinheiro recebido" direita={dinheiro(recibo.entregue)} />
          <Linha esquerda="Troco" direita={dinheiro(recibo.troco)} forte />
        </>
      )}
      {recibo.observacao && <p className="mt-1">Obs.: {recibo.observacao}</p>}
      <p className="mt-2 text-center">Obrigado pela preferência!</p>
    </div>,
    document.body,
  );
}
