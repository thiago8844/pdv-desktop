import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AlertTriangle, Loader2, RefreshCw } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { useAtalho } from "@/features/atalhos/contexto";
import { Tecla } from "@/features/atalhos/Tecla";
import { consultarContingencia, mensagemDeErro, type ResultadoDaTransmissao, transmitirContingencia } from "@/lib/comandos";

import { consultaDaContingencia } from "./consultas";

const reais = (valor: number | null) =>
  valor === null ? "—" : valor.toLocaleString("pt-BR", { style: "currency", currency: "BRL" });

export const textoDaEspera = (horas: number) => (horas < 1 ? "há menos de 1 hora" : horas === 1 ? "há 1 hora" : `há ${horas} horas`);

export const textoDoAviso = (quantidade: number) =>
  quantidade === 1 ? "Você possui 1 nota em contingência." : `Você possui ${quantidade} notas em contingência.`;

/** Faixa fixa no topo, em qualquer tela depois do login. Vermelha quando a transmissão está perto do prazo. */
export function FaixaDeContingencia() {
  const { data } = useQuery(consultaDaContingencia);
  const [aberta, setAberta] = useState(false);
  useAtalho("contingencia", () => setAberta(true));

  return (
    <>
      {data && data.quantidade > 0 && (
        <button
          type="button"
          onClick={() => setAberta(true)}
          className={`flex w-full items-center justify-center gap-2 px-4 py-2 text-sm font-medium ${
            data.urgente ? "animate-pulse bg-destructive text-destructive-foreground" : "bg-amber-400 text-amber-950"
          }`}
        >
          <AlertTriangle className="size-4" aria-hidden />
          {textoDoAviso(data.quantidade)}
          {data.urgente ? ` A mais antiga espera ${textoDaEspera(data.horas_da_mais_antiga).replace("há ", "")}: ` : " "}
          Clique aqui para emitir.
        </button>
      )}
      <CentralDeContingencia aberta={aberta} aoMudar={setAberta} />
    </>
  );
}

function Resumo({ resultado }: { resultado: ResultadoDaTransmissao }) {
  return (
    <p role="status" className="rounded-md border p-3 text-sm">
      {resultado.autorizadas} autorizada(s), {resultado.rejeitadas} rejeitada(s), {resultado.aguardando} ainda aguardando a SEFAZ.
      {resultado.rejeitadas > 0 && " As rejeitadas precisam de correção: chame o gerente."}
    </p>
  );
}

export function CentralDeContingencia({ aberta, aoMudar }: { aberta: boolean; aoMudar: (aberta: boolean) => void }) {
  const queryClient = useQueryClient();
  const { data, isFetching, error, refetch } = useQuery({ ...consultaDaContingencia, enabled: aberta });
  const [resultado, setResultado] = useState<ResultadoDaTransmissao | null>(null);
  const [consultando, setConsultando] = useState<number | null>(null);

  const atualizar = () => queryClient.invalidateQueries(consultaDaContingencia);
  const transmitir = useMutation({
    mutationFn: () => transmitirContingencia(),
    onSuccess: async (feito) => {
      setResultado(feito);
      queryClient.setQueryData(consultaDaContingencia.queryKey, feito.situacao);
      await queryClient.invalidateQueries({ queryKey: ["nfce"] });
    },
  });
  const consultar = useMutation({
    mutationFn: (id: number) => consultarContingencia(id),
    onMutate: (id) => setConsultando(id),
    onSettled: async () => {
      setConsultando(null);
      await atualizar();
    },
    onSuccess: (feito) => (feito.ok ? toast.success(feito.mensagem) : toast.warning(feito.mensagem)),
    onError: (erro) => toast.error(mensagemDeErro(erro)),
  });

  const mudar = (abrir: boolean) => {
    if (transmitir.isPending) return;
    if (abrir) {
      setResultado(null);
      transmitir.reset();
    }
    aoMudar(abrir);
  };

  return (
    <Dialog open={aberta} onOpenChange={mudar}>
      <DialogContent className="max-w-2xl">
        <DialogHeader>
          <DialogTitle>Notas em contingência</DialogTitle>
          <DialogDescription>
            Notas da empresa toda emitidas sem a SEFAZ. Elas já foram entregues ao cliente; falta transmiti-las, até o fim do próximo dia útil. O
            sistema também tenta sozinho a cada 10 minutos.
          </DialogDescription>
        </DialogHeader>

        {error && (
          <p role="alert" className="text-sm text-destructive">
            {mensagemDeErro(error)}
          </p>
        )}
        {data?.urgente && (
          <p role="alert" className="rounded-md border border-destructive p-3 text-sm text-destructive">
            Há nota esperando {textoDaEspera(data.horas_da_mais_antiga).replace("há ", "há mais de ")}: perto do prazo da SEFAZ. Transmita agora.
          </p>
        )}
        {resultado && <Resumo resultado={resultado} />}
        {transmitir.error && (
          <p role="alert" className="text-sm text-destructive">
            {mensagemDeErro(transmitir.error)}
          </p>
        )}

        {data && data.quantidade === 0 ? (
          <p className="py-4 text-center text-sm text-muted-foreground">Nenhuma nota esperando a SEFAZ.</p>
        ) : (
          <ul className="max-h-80 divide-y overflow-auto rounded-md border">
            {data?.notas.map((nota) => (
              <li key={nota.id} className="flex items-center justify-between gap-3 px-3 py-2 text-sm">
                <div>
                  <p className="font-medium">
                    NFC-e {nota.numero ?? "—"} · série {nota.serie ?? "—"} · {reais(nota.valor)}
                  </p>
                  <p className="text-xs text-muted-foreground">Em contingência {textoDaEspera(nota.horas)}</p>
                </div>
                <Button type="button" variant="outline" size="sm" disabled={consultando !== null || transmitir.isPending} onClick={() => consultar.mutate(nota.id)}>
                  {consultando === nota.id && <Loader2 className="animate-spin" aria-hidden />}
                  Consultar
                </Button>
              </li>
            ))}
            {data && data.quantidade > data.notas.length && (
              <li className="px-3 py-2 text-xs text-muted-foreground">E mais {data.quantidade - data.notas.length} nota(s).</li>
            )}
          </ul>
        )}

        <DialogFooter>
          <Button type="button" variant="ghost" onClick={() => refetch()} disabled={isFetching || transmitir.isPending}>
            <RefreshCw className={isFetching ? "animate-spin" : undefined} aria-hidden />
            Atualizar
          </Button>
          <Button type="button" variant="outline" onClick={() => mudar(false)} disabled={transmitir.isPending}>
            Fechar
          </Button>
          <Button type="button" onClick={() => transmitir.mutate()} disabled={transmitir.isPending || !data || data.quantidade === 0}>
            {transmitir.isPending && <Loader2 className="animate-spin" aria-hidden />}
            Transmitir todas
          </Button>
        </DialogFooter>
        <p className="text-right text-xs text-muted-foreground">
          Abrir esta lista: <Tecla id="contingencia" />
        </p>
      </DialogContent>
    </Dialog>
  );
}
