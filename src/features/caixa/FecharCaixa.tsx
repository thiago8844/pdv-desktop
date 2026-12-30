import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Loader2 } from "lucide-react";
import { useId, useState, type FormEvent } from "react";

import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { useAtalho } from "@/features/atalhos/contexto";
import { Tecla } from "@/features/atalhos/Tecla";
import { consultaDaContingencia, consultaDasPendenciasFiscais } from "@/features/nfce/consultas";
import { textoDoAviso } from "@/features/nfce/CentralDeContingencia";
import { textoDasPendencias } from "@/features/nfce/CentralDePendencias";
import { escalar } from "@/features/venda/calculos";
import { fecharCaixa, mensagemDeErro, type Fechamento } from "@/lib/comandos";

import { consultaDaAbertura, consultaDaFila, consultaDoCaixa, consultaDoResumo } from "./consultas";

const reais = (texto: string) => `R$ ${texto.replace(".", ",")}`;

// Fechamento: o operador conta o dinheiro; na conferência cega não vê o esperado até fechar.
export function FecharCaixa({ className }: { className?: string } = {}) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const idContado = useId();
  const idMotivo = useId();
  const [aberto, setAberto] = useState(false);
  const [contado, setContado] = useState("");
  const [motivo, setMotivo] = useState("");
  const [fechado, setFechado] = useState<Fechamento | null>(null);

  const { data: resumo } = useQuery(consultaDoResumo);
  const cega = useQuery(consultaDaAbertura).data?.conferencia_cega === true;
  const { data: contingencia } = useQuery(consultaDaContingencia);
  const { data: pendencias } = useQuery(consultaDasPendenciasFiscais);
  const valores = resumo?.valores;
  const esperado = valores ? escalar(valores.saldo, 2) : null;
  const contadoEmCentavos = escalar(contado, 2);
  const diferenca = esperado !== null && contadoEmCentavos !== null ? contadoEmCentavos - esperado : null;

  const fechamento = useMutation({
    mutationFn: () => fecharCaixa(contado, motivo),
    onSuccess: async (resultado) => {
      setFechado(resultado);
      await queryClient.invalidateQueries(consultaDaFila);
    },
  });

  // Só sai da tela de venda depois de o operador ver o resultado.
  const concluir = async () => {
    queryClient.setQueryData(consultaDoCaixa.queryKey, null);
    queryClient.setQueryData(consultaDoResumo.queryKey, null);
    await navigate({ to: "/" });
  };

  const enviar = (evento: FormEvent) => {
    evento.preventDefault();
    fechamento.mutate();
  };

  const mudar = (abrir: boolean) => {
    if (fechamento.isPending || fechado) return;
    if (abrir) {
      setContado("");
      setMotivo("");
      fechamento.reset();
    }
    setAberto(abrir);
  };
  useAtalho("fecharCaixa", () => mudar(true));

  return (
    <Dialog open={aberto} onOpenChange={mudar}>
      <DialogTrigger asChild>
        <Button variant="outline" className={className}>
          Fechar caixa <Tecla id="fecharCaixa" />
        </Button>
      </DialogTrigger>
      <DialogContent showCloseButton={false}>
        {fechado ? (
          <>
            <DialogHeader>
              <DialogTitle>Caixa fechado</DialogTitle>
              <DialogDescription>O fechamento segue para o servidor assim que houver conexão.</DialogDescription>
            </DialogHeader>
            <dl className="grid grid-cols-2 gap-y-2 text-lg">
              {fechado.esperado && (
                <>
                  <dt className="text-muted-foreground">Esperado</dt>
                  <dd className="text-right">{reais(fechado.esperado)}</dd>
                </>
              )}
              <dt className="text-muted-foreground">Contado</dt>
              <dd className="text-right">{reais(fechado.contado)}</dd>
              {fechado.diferenca && (
                <>
                  <dt className="font-semibold">Diferença</dt>
                  <dd className="text-right font-semibold">{reais(fechado.diferenca)}</dd>
                </>
              )}
            </dl>
            <DialogFooter>
              <Button autoFocus onClick={() => void concluir()}>
                Concluir
              </Button>
            </DialogFooter>
          </>
        ) : (
          <form onSubmit={enviar} className="flex flex-col gap-4" noValidate>
            <DialogHeader>
              <DialogTitle>Fechar o caixa</DialogTitle>
              <DialogDescription>Conte o dinheiro da gaveta e informe o total.</DialogDescription>
            </DialogHeader>
            {contingencia && contingencia.quantidade > 0 && (
              <p role="alert" className="rounded-md border border-amber-500 bg-amber-50 p-3 text-sm text-amber-900">
                {textoDoAviso(contingencia.quantidade)} Antes de ir embora, transmita pela faixa no topo (Alt+K): elas precisam chegar à SEFAZ
                até o fim do próximo dia útil.
              </p>
            )}
            {pendencias && pendencias.length > 0 && (
              <p role="alert" className="rounded-md border border-orange-500 bg-orange-50 p-3 text-sm text-orange-900">
                {textoDasPendencias(pendencias.length)} Resolva pela lista de NFC-e com pendência (Alt+G) antes de ir embora: a nota não sai com o
                aplicativo fechado.
              </p>
            )}
            {valores && (
              <dl className="grid grid-cols-2 gap-y-1 text-sm">
                <dt className="text-muted-foreground">Abertura</dt>
                <dd className="text-right">{reais(valores.abertura)}</dd>
                <dt className="text-muted-foreground">Vendas em dinheiro ({valores.quantidade_vendas})</dt>
                <dd className="text-right">{reais(valores.vendas_em_dinheiro)}</dd>
                <dt className="text-muted-foreground">Suprimentos</dt>
                <dd className="text-right">{reais(valores.suprimentos)}</dd>
                <dt className="text-muted-foreground">Sangrias</dt>
                <dd className="text-right">− {reais(valores.sangrias)}</dd>
                <dt className="font-semibold">Esperado na gaveta</dt>
                <dd className="text-right font-semibold">{reais(valores.saldo)}</dd>
              </dl>
            )}
            <div className="flex flex-col gap-2">
              <Label htmlFor={idContado}>Dinheiro contado (R$)</Label>
              <Input
                id={idContado}
                inputMode="decimal"
                autoFocus
                placeholder="0,00"
                className="h-12 text-right text-lg"
                value={contado}
                aria-invalid={contado !== "" && contadoEmCentavos === null}
                disabled={fechamento.isPending}
                onChange={(evento) => setContado(evento.target.value)}
              />
              {diferenca !== null && diferenca !== 0n && (
                <p className="text-sm text-amber-700">
                  {diferenca < 0n ? "Faltam" : "Sobram"} R$ {(Number(diferenca < 0n ? -diferenca : diferenca) / 100).toFixed(2).replace(".", ",")}.
                </p>
              )}
            </div>
            <div className="flex flex-col gap-2">
              <Label htmlFor={idMotivo}>{cega ? "Observação (opcional)" : `Motivo da diferença${diferenca === 0n ? " (opcional)" : ""}`}</Label>
              <Textarea id={idMotivo} value={motivo} disabled={fechamento.isPending} onChange={(evento) => setMotivo(evento.target.value)} />
            </div>
            {fechamento.error && (
              <p role="alert" className="text-sm text-destructive">
                {mensagemDeErro(fechamento.error)}
              </p>
            )}
            <DialogFooter>
              <Button type="button" variant="ghost" disabled={fechamento.isPending} onClick={() => setAberto(false)}>
                Cancelar
              </Button>
              <Button type="submit" disabled={fechamento.isPending || contadoEmCentavos === null}>
                {fechamento.isPending && <Loader2 className="animate-spin" aria-hidden />}
                Fechar caixa
              </Button>
            </DialogFooter>
          </form>
        )}
      </DialogContent>
    </Dialog>
  );
}
