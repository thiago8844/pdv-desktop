import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { FileWarning, Loader2, RefreshCw } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { useAtalho } from "@/features/atalhos/contexto";
import { Tecla } from "@/features/atalhos/Tecla";
import { emitirNfce, mensagemDeErro, type MotivoDaPendencia, type PendenciaFiscal, reenviarNfcePendentes } from "@/lib/comandos";

import { consultaDasPendenciasFiscais } from "./consultas";

const reais = (valor: string) => Number(valor).toLocaleString("pt-BR", { style: "currency", currency: "BRL" });

const quando = (iso: string) => {
  const data = new Date(iso);
  return Number.isNaN(data.getTime()) ? "" : data.toLocaleString("pt-BR", { dateStyle: "short", timeStyle: "short" });
};

export const textoDasPendencias = (quantidade: number) =>
  quantidade === 1 ? "1 NFC-e precisa de atenção." : `${quantidade} NFC-e precisam de atenção.`;

const ROTULO: Record<MotivoDaPendencia, string> = {
  nao_saiu: "Não saiu",
  interrompida: "Interrompida",
  rejeitada: "Rejeitada",
  incerta: "Resultado incerto",
  sem_nota: "Venda sem NFC-e",
};

/** A partir daqui a nota sai tarde demais para o prazo habitual da SEFAZ: o operador precisa ver. */
export const HORAS_URGENTES = 20;

export const ehUrgente = (pendencia: PendenciaFiscal) => pendencia.motivo !== "incerta" && pendencia.horas >= HORAS_URGENTES;

export const textoDaIdade = (horas: number) => (horas < 1 ? "agora há pouco" : horas === 1 ? "há 1 hora" : horas < 48 ? `há ${horas} horas` : `há ${Math.floor(horas / 24)} dias`);

const ORIENTACAO: Record<MotivoDaPendencia, string> = {
  nao_saiu: "A venda está salva. Tente emitir de novo: a nota não será duplicada.",
  interrompida: "A emissão ficou pela metade (rede ou aplicativo fechado). Tente de novo: a nota não será duplicada.",
  rejeitada: "A SEFAZ recusou a nota. Corrija o que está listado (cadastro do produto, CPF) e tente de novo.",
  sem_nota:
    "A nota desta venda ainda não foi pedida (sem conexão na hora, ou o aplicativo foi fechado). Emita agora, sem CPF: a data da nota será a de hoje.",
  incerta:
    "Não dá para saber se a nota saiu. NÃO emita de novo: peça ao gerente para conferir no emissor e liberar em Configurações > PDV.",
};

// Problemas do sistema, não da venda: não adianta corrigir o cadastro nem tentar de novo antes de resolvidos.
const ORIENTACAO_POR_CODIGO: Record<string, string> = {
  nfce_certificado: "O problema é o certificado digital da empresa, não esta venda. Chame o gerente: nenhuma nota sai até renovar. Depois, tente de novo.",
  nfce_token_invalido: "O problema é a ligação do sistema com o emissor, não esta venda. Chame o suporte. Depois, tente de novo.",
  nfce_configuracao_incompleta: "Falta configurar a NFC-e da empresa (série, número, CSC). Chame o gerente: Configurações > NFC-e da empresa. Depois, tente de novo.",
};

export const orientacaoDaPendencia = (pendencia: PendenciaFiscal) =>
  (pendencia.codigo && ORIENTACAO_POR_CODIGO[pendencia.codigo]) || ORIENTACAO[pendencia.motivo];

/** Faixa no topo quando alguma NFC-e deste computador não chegou a bom termo. Só lê o banco local. */
export function FaixaDePendencias() {
  const { data } = useQuery(consultaDasPendenciasFiscais);
  const [aberta, setAberta] = useState(false);
  useAtalho("pendenciasFiscais", () => setAberta(true));
  const quantidade = data?.length ?? 0;
  const urgente = data?.some(ehUrgente) ?? false;

  return (
    <>
      {quantidade > 0 && (
        <button
          type="button"
          onClick={() => setAberta(true)}
          className={`flex w-full items-center justify-center gap-2 px-4 py-2 text-sm font-medium text-white ${urgente ? "animate-pulse bg-destructive" : "bg-orange-500"}`}
        >
          <FileWarning className="size-4" aria-hidden />
          {textoDasPendencias(quantidade)}
          {urgente ? " Há venda esperando nota há mais de 20 horas." : ""} Clique aqui para resolver.
        </button>
      )}
      <CentralDePendencias aberta={aberta} aoMudar={setAberta} />
    </>
  );
}

function Linha({ pendencia, ocupado, aoTentar }: { pendencia: PendenciaFiscal; ocupado: boolean; aoTentar: (semCpf: boolean) => void }) {
  return (
    <li className="flex flex-col gap-2 px-3 py-3 text-sm">
      <div className="flex items-start justify-between gap-3">
        <div>
          <p className="font-medium">
            Venda {pendencia.numero_local > 0 ? `nº ${pendencia.numero_local} · ` : ""}
            {reais(pendencia.total)}
            <span className="ml-2 rounded bg-muted px-2 py-0.5 text-xs font-normal">{ROTULO[pendencia.motivo]}</span>
            {ehUrgente(pendencia) && <span className="ml-2 rounded bg-destructive px-2 py-0.5 text-xs font-normal text-destructive-foreground">Urgente</span>}
          </p>
          <p className="text-xs text-muted-foreground">
            {quando(pendencia.ocorrido_em)} ({textoDaIdade(pendencia.horas)})
            {pendencia.tentativas > 0 && ` · ${pendencia.tentativas} tentativa(s)`}
            {pendencia.cpf && ` · CPF ${pendencia.cpf}`}
          </p>
        </div>
        {pendencia.pode_tentar_de_novo && (
          <div className="flex shrink-0 gap-2">
            {pendencia.motivo === "rejeitada" && pendencia.cpf && (
              <Button type="button" variant="ghost" size="sm" disabled={ocupado} onClick={() => aoTentar(true)}>
                Sem CPF
              </Button>
            )}
            <Button type="button" variant="outline" size="sm" disabled={ocupado} onClick={() => aoTentar(false)}>
              Tentar de novo
            </Button>
          </div>
        )}
      </div>
      <p className={pendencia.motivo === "incerta" ? "font-medium text-destructive" : "text-muted-foreground"}>{orientacaoDaPendencia(pendencia)}</p>
      {pendencia.mensagem && pendencia.motivo !== "incerta" && <p>{pendencia.mensagem}</p>}
      {pendencia.erros.length > 0 && (
        <ul className="list-disc pl-5 text-xs text-muted-foreground">
          {pendencia.erros.map((erro, indice) => (
            <li key={indice}>{erro}</li>
          ))}
        </ul>
      )}
    </li>
  );
}

export function CentralDePendencias({ aberta, aoMudar }: { aberta: boolean; aoMudar: (aberta: boolean) => void }) {
  const queryClient = useQueryClient();
  const { data = [], isFetching, refetch } = useQuery({ ...consultaDasPendenciasFiscais, enabled: aberta });
  const [tentando, setTentando] = useState<string | null>(null);

  const atualizar = () => queryClient.invalidateQueries({ queryKey: ["nfce"] });

  const tentar = useMutation({
    mutationFn: ({ pendencia, semCpf }: { pendencia: PendenciaFiscal; semCpf: boolean }) =>
      emitirNfce(pendencia.venda, semCpf ? null : pendencia.cpf, pendencia.email),
    onMutate: ({ pendencia }) => setTentando(pendencia.venda),
    onSuccess: (nota) =>
      nota.situacao === "rejeitada" ? toast.warning(nota.mensagem ?? "A SEFAZ recusou a nota de novo.") : toast.success("NFC-e emitida."),
    onError: (erro) => toast.error(mensagemDeErro(erro)),
    onSettled: async () => {
      setTentando(null);
      await atualizar();
    },
  });

  const todas = useMutation({
    mutationFn: reenviarNfcePendentes,
    onSuccess: (feito) => (feito.falharam > 0 || feito.interrompido ? toast.warning(feito.mensagem) : toast.success(feito.mensagem)),
    onError: (erro) => toast.error(mensagemDeErro(erro)),
    onSettled: atualizar,
  });

  const ocupado = tentar.isPending || todas.isPending;
  const reenviaveis = data.filter((p) => p.motivo === "nao_saiu" || p.motivo === "interrompida" || p.motivo === "sem_nota").length;

  return (
    <Dialog open={aberta} onOpenChange={(abrir) => !ocupado && aoMudar(abrir)}>
      <DialogContent className="max-w-2xl">
        <DialogHeader>
          <DialogTitle>NFC-e com pendência</DialogTitle>
          <DialogDescription>
            Vendas deste computador cuja nota não saiu como esperado. As vendas estão salvas; só a nota precisa de atenção.
          </DialogDescription>
        </DialogHeader>

        {data.length === 0 ? (
          <p className="py-4 text-center text-sm text-muted-foreground">Nenhuma NFC-e com pendência.</p>
        ) : (
          <ul className="max-h-96 divide-y overflow-auto rounded-md border">
            {data.map((pendencia) => (
              <Linha
                key={pendencia.venda}
                pendencia={pendencia}
                ocupado={ocupado}
                aoTentar={(semCpf) => tentar.mutate({ pendencia, semCpf })}
              />
            ))}
          </ul>
        )}
        {tentando && (
          <p role="status" className="flex items-center gap-2 text-sm text-muted-foreground">
            <Loader2 className="size-4 animate-spin" aria-hidden /> Emitindo…
          </p>
        )}

        <DialogFooter>
          <Button type="button" variant="ghost" onClick={() => refetch()} disabled={isFetching || ocupado}>
            <RefreshCw className={isFetching ? "animate-spin" : undefined} aria-hidden />
            Atualizar
          </Button>
          <Button type="button" variant="outline" onClick={() => aoMudar(false)} disabled={ocupado}>
            Fechar
          </Button>
          <Button type="button" onClick={() => todas.mutate()} disabled={ocupado || reenviaveis === 0}>
            {todas.isPending && <Loader2 className="animate-spin" aria-hidden />}
            Tentar todas que não saíram
          </Button>
        </DialogFooter>
        <p className="text-right text-xs text-muted-foreground">
          Abrir esta lista: <Tecla id="pendenciasFiscais" />
        </p>
      </DialogContent>
    </Dialog>
  );
}
