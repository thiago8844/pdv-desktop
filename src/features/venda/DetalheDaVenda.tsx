import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Loader2, RefreshCw } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { consultaDaAbertura } from "@/features/caixa/consultas";
import { consultaDaImpressora } from "@/features/impressora/consultas";
import { consultaDaSessao } from "@/features/login/consultas";
import { NfceDaVenda } from "@/features/nfce/NfceDaVenda";
import { consultaDoTerminal } from "@/features/terminal/consultas";
import { cancelarNfce, detalhesDaVenda, mensagemDeErro, notaDaVenda, type VendaDoCaixa } from "@/lib/comandos";

import { centavosDe, emReais } from "./calculos";
import { ImpressoesDaVenda } from "./ImpressoesDaVenda";

const dinheiro = (texto: string) => emReais(centavosDe(texto));
const data = (iso: string) => iso.split("-").reverse().join("/");
const quantidade = (texto: string) => Number(texto).toLocaleString("pt-BR", { maximumFractionDigits: 3 });

// Cancela só a nota; a venda continua de pé. (Cancelar as duas é o "Cancelar" da linha.)
function CancelarSoANota({ venda }: { venda: string }) {
  const queryClient = useQueryClient();
  const [aberto, setAberto] = useState(false);
  const [justificativa, setJustificativa] = useState("");
  const tamanho = justificativa.trim().length;
  const cancelamento = useMutation({
    mutationFn: () => cancelarNfce(venda, justificativa.trim()),
    onSuccess: async (nota) => {
      queryClient.setQueryData(["nfce", venda], nota);
      setAberto(false);
      if (nota.situacao === "cancelada") toast.success("NFC-e cancelada.");
      else toast.warning("A nota ainda não consta como cancelada. Sincronize a venda em instantes.");
    },
  });

  if (!aberto) {
    return (
      <Button type="button" variant="outline" size="sm" className="self-start" onClick={() => setAberto(true)}>
        Cancelar NFC-e
      </Button>
    );
  }
  return (
    <form
      className="flex flex-col gap-2 rounded-md border p-3"
      noValidate
      onSubmit={(evento) => {
        evento.preventDefault();
        cancelamento.mutate();
      }}
    >
      <Label htmlFor={`justificativa-${venda}`}>Justificativa do cancelamento da nota (15 a 255 caracteres)</Label>
      <Textarea id={`justificativa-${venda}`} autoFocus value={justificativa} onChange={(evento) => setJustificativa(evento.target.value)} />
      {cancelamento.error && (
        <p role="alert" className="text-sm text-destructive">
          {mensagemDeErro(cancelamento.error)}
        </p>
      )}
      <div className="flex gap-2">
        <Button type="submit" variant="destructive" size="sm" disabled={cancelamento.isPending || tamanho < 15 || tamanho > 255}>
          {cancelamento.isPending && <Loader2 className="animate-spin" aria-hidden />}
          Cancelar a nota
        </Button>
        <Button type="button" variant="ghost" size="sm" disabled={cancelamento.isPending} onClick={() => setAberto(false)}>
          Voltar
        </Button>
      </div>
    </form>
  );
}

/** Tudo de uma venda: itens, pagamentos, parcelas, NFC-e e impressões. */
export function DetalheDaVenda({
  venda,
  sincronizando,
  aoSincronizar,
}: {
  venda: VendaDoCaixa;
  sincronizando: boolean;
  aoSincronizar: () => void;
}) {
  const id = venda.operacao_id;
  const { data: detalhes, error } = useQuery({ queryKey: ["detalhes-da-venda", id], queryFn: () => detalhesDaVenda(id) });
  const { data: nota } = useQuery({ queryKey: ["nfce", id], queryFn: () => notaDaVenda(id) });
  const { data: abertura } = useQuery(consultaDaAbertura);
  const { data: impressora } = useQuery(consultaDaImpressora);
  const { data: terminal } = useQuery(consultaDoTerminal);
  const { data: sessao } = useQuery(consultaDaSessao);
  // Sem NFC-e ativada neste PDV, nada de nota aparece.
  const comNfce = abertura !== undefined && abertura.nfce !== "nfc_nao";

  if (error) return <p role="alert" className="p-3 text-sm text-destructive">{mensagemDeErro(error)}</p>;
  if (!detalhes) return <p className="p-3 text-sm text-muted-foreground">Carregando…</p>;

  const empresa = terminal?.dados?.empresa;
  const resumo: [string, string | null][] = [
    ["Data", new Date(detalhes.ocorrido_em).toLocaleString("pt-BR", { dateStyle: "short", timeStyle: "short" })],
    ["Cliente", detalhes.cliente],
    ["Vendedor", detalhes.vendedor],
    ["Observação", detalhes.observacao],
  ];
  const totais: [string, string | null][] = [
    ["Subtotal", dinheiro(detalhes.bruto)],
    ["Descontos", centavosDe(detalhes.descontos) > 0n ? `− ${dinheiro(detalhes.descontos)}` : null],
    ["Acréscimos", centavosDe(detalhes.acrescimos) > 0n ? dinheiro(detalhes.acrescimos) : null],
    ["Total", dinheiro(detalhes.total)],
    ["Dinheiro recebido", detalhes.entregue && dinheiro(detalhes.entregue)],
    ["Troco", detalhes.troco && dinheiro(detalhes.troco)],
  ];

  return (
    <div className="flex flex-col gap-3 border-t bg-muted/40 p-3 text-sm">
      <dl className="flex flex-wrap gap-x-6 gap-y-1">
        {resumo.map(
          ([rotulo, valor]) =>
            valor && (
              <div key={rotulo} className="flex gap-1">
                <dt className="text-muted-foreground">{rotulo}:</dt>
                <dd>{valor}</dd>
              </div>
            ),
        )}
      </dl>

      <table className="w-full tabular-nums" aria-label="Itens da venda">
        <thead className="text-muted-foreground">
          <tr className="border-b text-left">
            <th scope="col" className="py-1 font-normal">Produto</th>
            <th scope="col" className="py-1 text-right font-normal">Qtd.</th>
            <th scope="col" className="py-1 text-right font-normal">Unitário</th>
            <th scope="col" className="py-1 text-right font-normal">Desconto</th>
            <th scope="col" className="py-1 text-right font-normal">Subtotal</th>
          </tr>
        </thead>
        <tbody>
          {detalhes.itens.map((item, indice) => (
            <tr key={indice} className="border-b last:border-0">
              <td className="py-1 [overflow-wrap:anywhere]">{item.nome}</td>
              <td className="py-1 text-right whitespace-nowrap">
                {quantidade(item.quantidade)} {item.unidade ?? ""}
              </td>
              <td className="py-1 text-right">{Number(item.valor_unitario).toLocaleString("pt-BR", { style: "currency", currency: "BRL" })}</td>
              <td className="py-1 text-right">{centavosDe(item.desconto) > 0n ? dinheiro(item.desconto) : "—"}</td>
              <td className="py-1 text-right">{dinheiro(item.subtotal)}</td>
            </tr>
          ))}
        </tbody>
      </table>

      <div className="grid gap-4 sm:grid-cols-2">
        <div className="flex flex-col gap-2">
          <p className="font-medium">Pagamentos</p>
          {detalhes.pagamentos.map((pagamento, indice) => (
            <div key={indice}>
              <p className="flex justify-between gap-2">
                <span>
                  {pagamento.forma}
                  {pagamento.a_prazo && ` · ${pagamento.parcelas}x (a receber)`}
                </span>
                <span className="whitespace-nowrap">{dinheiro(pagamento.valor)}</span>
              </p>
              {pagamento.a_prazo &&
                pagamento.parcelas_detalhe.map((parcela) => (
                  <p key={parcela.numero} className="flex justify-between gap-2 pl-3 text-xs text-muted-foreground">
                    <span>
                      {parcela.numero}/{pagamento.parcelas} · vence {data(parcela.vencimento)}
                    </span>
                    <span>{dinheiro(parcela.valor)}</span>
                  </p>
                ))}
            </div>
          ))}
        </div>
        <dl className="grid grid-cols-2 content-start gap-y-1">
          {totais.map(
            ([rotulo, valor]) =>
              valor && (
                <div key={rotulo} className={`col-span-2 flex justify-between ${rotulo === "Total" ? "text-base font-semibold" : ""}`}>
                  <dt>{rotulo}</dt>
                  <dd>{valor}</dd>
                </div>
              ),
          )}
        </dl>
      </div>

      <div>
        <Button type="button" variant="outline" size="sm" disabled={sincronizando} onClick={aoSincronizar}>
          {sincronizando ? <Loader2 className="animate-spin" aria-hidden /> : <RefreshCw aria-hidden />}
          Sincronizar esta venda
        </Button>
      </div>

      {venda.cancelada ? (
        <p className="rounded-md border p-3">
          Venda cancelada.{comNfce && nota ? ` NFC-e ${nota.numero ?? ""}: ${nota.situacao}.` : ""}
        </p>
      ) : (
        <>
          {comNfce && (
            <>
              <NfceDaVenda venda={id} politica={abertura.nfce} documentoDoCliente={null} manual />
              {nota?.situacao === "autorizada" && <CancelarSoANota venda={id} />}
            </>
          )}
          <ImpressoesDaVenda
            key={id}
            recibo={{
              ...detalhes,
              cliente: detalhes.cliente,
              clienteDocumento: null,
              operador: sessao?.operador.nome ?? "",
              empresa: empresa?.nome_fantasia ?? empresa?.razao_social ?? null,
              documento: empresa?.cnpj ?? null,
            }}
            comprovante="CLIQUE"
            promissoria="CLIQUE"
            termica={impressora ?? null}
          />
        </>
      )}
    </div>
  );
}
