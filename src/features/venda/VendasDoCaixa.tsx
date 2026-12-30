import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ChevronDown, ChevronRight, Loader2, RefreshCw } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";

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
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { useAtalho } from "@/features/atalhos/contexto";
import { Tecla } from "@/features/atalhos/Tecla";
import { consultaDaAbertura, consultaDaFila, consultaDasVendasDoCaixa, consultaDoResumo } from "@/features/caixa/consultas";
import { cancelarVenda, mensagemDeErro, notaDaVenda, sincronizarVendas, type VendaDoCaixa } from "@/lib/comandos";

import { centavosDe, emReais } from "./calculos";
import { DetalheDaVenda } from "./DetalheDaVenda";

const hora = (instante: string) =>
  new Date(instante).toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });

const ROTULO_DA_NOTA = {
  pendente: "NFC-e pendente",
  emitindo: "NFC-e em andamento",
  autorizada: "NFC-e autorizada",
  contingencia: "NFC-e em contingência",
  rejeitada: "NFC-e rejeitada",
  incerta: "NFC-e incerta",
  cancelada: "NFC-e cancelada",
} as const;

// Situação da NFC-e da venda, na linha fechada; o que fazer com ela fica nos detalhes.
function NfceDaLinha({ venda }: { venda: string }) {
  const { data: nota } = useQuery({ queryKey: ["nfce", venda], queryFn: () => notaDaVenda(venda) });
  if (!nota) return null;
  return <span className="text-xs text-muted-foreground">{ROTULO_DA_NOTA[nota.situacao]}</span>;
}

// Vendas do caixa aberto, para ver, reimprimir, emitir a nota e cancelar. O dinheiro de uma venda cancelada sai do saldo da gaveta.
export function VendasDoCaixa({ className }: { className?: string } = {}) {
  const queryClient = useQueryClient();
  const [aberto, setAberto] = useState(false);
  const [alvo, setAlvo] = useState<VendaDoCaixa | null>(null);
  const [motivo, setMotivo] = useState("");
  const [expandida, setExpandida] = useState<string | null>(null);
  const { data: abertura } = useQuery(consultaDaAbertura);
  const comNfce = abertura !== undefined && abertura.nfce !== "nfc_nao";

  // A nota da venda escolhida decide o que o cancelamento exige.
  const { data: notaDoAlvo } = useQuery({
    queryKey: ["nfce", alvo?.operacao_id],
    queryFn: () => notaDaVenda(alvo!.operacao_id),
    enabled: alvo !== null,
  });
  const comNotaAutorizada = notaDoAlvo?.situacao === "autorizada";
  const justificativaCurta = comNotaAutorizada && (motivo.trim().length < 15 || motivo.trim().length > 255);

  const { data: vendas = [], isLoading } = useQuery({ ...consultaDasVendasDoCaixa, enabled: aberto });

  const cancelamento = useMutation({
    mutationFn: (venda: VendaDoCaixa) => cancelarVenda(venda.operacao_id, motivo, notaDoAlvo?.situacao === "autorizada"),
    onSuccess: async () => {
      setAlvo(null);
      setMotivo("");
      await Promise.all([
        queryClient.invalidateQueries(consultaDasVendasDoCaixa),
        queryClient.invalidateQueries({ queryKey: ["nfce"] }),
        queryClient.invalidateQueries(consultaDoResumo),
        queryClient.invalidateQueries(consultaDaFila),
      ]);
    },
  });

  const sincronizacao = useMutation({
    mutationFn: sincronizarVendas,
    onSuccess: () => toast.success("Vendas sincronizadas.", { id: "vendas-sincronizadas", duration: 2000 }),
    onError: (erro) => toast.error(mensagemDeErro(erro)),
    // Mesmo com falha no meio, o que chegou já foi gravado: a tela relê.
    onSettled: () =>
      Promise.all([
        queryClient.invalidateQueries(consultaDasVendasDoCaixa),
        queryClient.invalidateQueries({ queryKey: ["nfce"] }),
        queryClient.invalidateQueries({ queryKey: ["detalhes-da-venda"] }),
        queryClient.invalidateQueries(consultaDaFila),
      ]),
  });

  const fechar = (abrir: boolean) => {
    if (cancelamento.isPending) return;
    setAberto(abrir);
    if (!abrir) {
      setAlvo(null);
      setMotivo("");
      setExpandida(null);
      cancelamento.reset();
    }
  };

  useAtalho("vendasDoCaixa", () => fechar(true));

  return (
    <Dialog open={aberto} onOpenChange={fechar}>
      <DialogTrigger asChild>
        <Button variant="outline" className={className}>
          Vendas <Tecla id="vendasDoCaixa" />
        </Button>
      </DialogTrigger>
      <DialogContent className="max-h-[90vh] overflow-hidden sm:max-w-4xl">
        <DialogHeader>
          <DialogTitle>Vendas do caixa</DialogTitle>
          <DialogDescription>
            Só as vendas do caixa aberto. Cancelar devolve o estoque e tira do caixa o que foi recebido.
          </DialogDescription>
        </DialogHeader>

        {alvo ? (
          <form
            className="flex flex-col gap-3"
            noValidate
            onSubmit={(evento) => {
              evento.preventDefault();
              cancelamento.mutate(alvo);
            }}
          >
            <p>
              Cancelar a venda <strong>nº {alvo.numero_local}</strong> de {emReais(centavosDe(alvo.total))}?
            </p>
            {comNotaAutorizada && (
              <p role="note" className="rounded-md border border-amber-500 bg-amber-50 p-3 text-sm text-amber-900">
                Esta venda tem a NFC-e {notaDoAlvo?.numero ?? ""} autorizada. Primeiro a nota é cancelada na SEFAZ e, em seguida, a venda. O motivo
                abaixo vai como justificativa da nota: descreva com 15 a 255 caracteres. O prazo do cancelamento é do emissor; fora dele, a SEFAZ recusa e
                nada é cancelado.
              </p>
            )}
            <Label htmlFor="motivo-do-cancelamento">{comNotaAutorizada ? "Motivo (justificativa da NFC-e)" : "Motivo"}</Label>
            <Textarea
              id="motivo-do-cancelamento"
              autoFocus
              value={motivo}
              disabled={cancelamento.isPending}
              onChange={(evento) => setMotivo(evento.target.value)}
            />
            {cancelamento.error && (
              <p role="alert" className="text-sm text-destructive">
                {mensagemDeErro(cancelamento.error)}
              </p>
            )}
            <DialogFooter>
              <Button type="button" variant="ghost" disabled={cancelamento.isPending} onClick={() => setAlvo(null)}>
                Voltar
              </Button>
              <Button type="submit" variant="destructive" disabled={cancelamento.isPending || motivo.trim() === "" || justificativaCurta}>
                {cancelamento.isPending && <Loader2 className="animate-spin" aria-hidden />}
                {comNotaAutorizada ? "Cancelar NFC-e e venda" : "Cancelar venda"}
              </Button>
            </DialogFooter>
          </form>
        ) : (
          <>
          <Button
            type="button"
            variant="outline"
            size="sm"
            className="justify-self-start"
            disabled={vendas.length === 0 || sincronizacao.isPending}
            onClick={() => sincronizacao.mutate(vendas.map((venda) => venda.operacao_id))}
          >
            {sincronizacao.isPending ? <Loader2 className="animate-spin" aria-hidden /> : <RefreshCw aria-hidden />}
            Sincronizar vendas
          </Button>
          <ul className="max-h-[65vh] divide-y overflow-auto rounded-md border">
            {isLoading && <li className="px-3 py-4 text-sm text-muted-foreground">Carregando…</li>}
            {!isLoading && vendas.length === 0 && (
              <li className="px-3 py-4 text-sm text-muted-foreground">Nenhuma venda neste caixa ainda.</li>
            )}
            {vendas.map((venda) => {
              const aberta = expandida === venda.operacao_id;
              return (
                <li key={venda.operacao_id}>
                  <div className="flex items-center justify-between gap-4 px-3 py-2">
                    <button
                      type="button"
                      className="flex flex-1 items-center gap-2 text-left"
                      aria-expanded={aberta}
                      onClick={() => setExpandida(aberta ? null : venda.operacao_id)}
                    >
                      {aberta ? <ChevronDown className="size-4 shrink-0" aria-hidden /> : <ChevronRight className="size-4 shrink-0" aria-hidden />}
                      <span className={venda.cancelada ? "text-muted-foreground line-through" : undefined}>
                        <span className="block font-medium">
                          Venda nº {venda.numero_local} · {hora(venda.ocorrido_em)} · {emReais(centavosDe(venda.total))}
                        </span>
                        <span className="block text-xs text-muted-foreground">{venda.formas.join(", ")}</span>
                      </span>
                    </button>
                    <div className="flex items-center gap-3">
                      <span className="text-xs text-muted-foreground">
                        {venda.cancelada ? "Cancelada" : venda.enviada ? "Enviada" : "Aguardando envio"}
                      </span>
                      {comNfce && venda.enviada && <NfceDaLinha venda={venda.operacao_id} />}
                      {venda.pode_cancelar && (
                        <Button variant="outline" size="sm" onClick={() => setAlvo(venda)}>
                          Cancelar
                        </Button>
                      )}
                    </div>
                  </div>
                  {aberta && (
                    <DetalheDaVenda
                      venda={venda}
                      sincronizando={sincronizacao.isPending}
                      aoSincronizar={() => sincronizacao.mutate([venda.operacao_id])}
                    />
                  )}
                </li>
              );
            })}
          </ul>
          </>
        )}
      </DialogContent>
    </Dialog>
  );
}
