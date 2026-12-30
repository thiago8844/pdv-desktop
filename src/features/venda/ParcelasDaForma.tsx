import { useId } from "react";

import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import type { PagamentoRegistrado } from "@/lib/comandos";

import { centavosDe, emReais, type LinhaDePagamento } from "./calculos";

/** Os intervalos que o servidor aceita, com os nomes do ERP. */
const INTERVALOS = [
  ["P7D", "Semanal"],
  ["P15D", "Quinzenal"],
  ["P1M", "Mensal"],
  ["P2M", "Bimestral"],
  ["P3M", "Trimestral"],
  ["P6M", "Semestral"],
  ["P12M", "Anual"],
] as const;

const data = (iso: string) => iso.split("-").reverse().join("/");

type Props = {
  linha: LinhaDePagamento;
  /** Forma e bandeira, para os rótulos. */
  nome: string;
  /** Calculado pelo núcleo; ausente enquanto a venda não fecha a conta. */
  pagamento?: PagamentoRegistrado;
  onChange: (mudanca: Partial<LinhaDePagamento>) => void;
};

// Parcelas de uma forma a prazo. O operador escolhe o 1º vencimento e o intervalo; valores e situação são só leitura.
export function ParcelasDaForma({ linha, nome, pagamento, onChange }: Props) {
  const id = useId();
  const parcelas = pagamento?.parcelas_detalhe ?? [];
  return (
    <div className="flex flex-col gap-2 border-t pt-2">
      <div className="grid grid-cols-2 gap-2">
        <div className="flex flex-col gap-1">
          <Label htmlFor={`${id}-vencimento`}>1º vencimento</Label>
          <Input
            id={`${id}-vencimento`}
            type="date"
            value={linha.primeiro_vencimento ?? parcelas[0]?.vencimento ?? ""}
            onChange={(evento) => onChange({ primeiro_vencimento: evento.target.value })}
          />
        </div>
        {parcelas.length !== 1 && (
          <div className="flex flex-col gap-1">
            <Label htmlFor={`${id}-intervalo`}>Intervalo</Label>
            <Select value={linha.periodicidade ?? "P1M"} onValueChange={(periodicidade) => onChange({ periodicidade })}>
              <SelectTrigger id={`${id}-intervalo`} className="h-10 w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {INTERVALOS.map(([valor, rotulo]) => (
                  <SelectItem key={valor} value={valor}>
                    {rotulo}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
        )}
      </div>
      {parcelas.length > 0 && pagamento && (
        <table className="w-full text-sm tabular-nums" aria-label={`Parcelas de ${nome}`}>
          <caption className="pb-1 text-left font-medium">
            {nome} · {parcelas.length}x · total {emReais(centavosDe(pagamento.valor))}
          </caption>
          <thead className="text-muted-foreground">
            <tr className="border-b">
              <th scope="col" className="py-1 text-left font-normal">
                Parcela
              </th>
              <th scope="col" className="py-1 text-left font-normal">
                Vencimento
              </th>
              <th scope="col" className="py-1 text-right font-normal">
                Valor
              </th>
            </tr>
          </thead>
          <tbody>
            {parcelas.map((parcela) => (
              <tr key={parcela.numero} className="border-b last:border-0">
                <td className="py-1">
                  {parcela.numero}/{parcelas.length}
                </td>
                <td className="py-1">{data(parcela.vencimento)}</td>
                <td className="py-1 text-right">{emReais(centavosDe(parcela.valor))}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}
