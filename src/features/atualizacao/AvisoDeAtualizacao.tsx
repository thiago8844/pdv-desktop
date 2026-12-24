import { useMutation, useQuery } from "@tanstack/react-query";
import { Download, Loader2 } from "lucide-react";
import { useState } from "react";

import { Button } from "@/components/ui/button";
import { instalarAtualizacao, mensagemDeErro, type OfertaDeAtualizacao } from "@/lib/comandos";

import { consultaDaAtualizacao, consultaDaVersao } from "./consultas";

const megas = (bytes: number) => `${(bytes / 1048576).toLocaleString("pt-BR", { maximumFractionDigits: 1 })} MB`;

function Instalacao({ oferta }: { oferta: OfertaDeAtualizacao }) {
  const [confirmando, setConfirmando] = useState(false);
  const instalar = useMutation({ mutationFn: instalarAtualizacao });

  if (instalar.isPending) {
    return (
      <p role="status" className="flex items-center gap-2 text-sm">
        <Loader2 className="size-4 animate-spin" aria-hidden /> Baixando e conferindo a atualização ({megas(oferta.tamanho)}). Não feche o PDV.
      </p>
    );
  }
  if (instalar.data?.resultado === "reiniciando") {
    return (
      <p role="status" className="text-sm">
        Instalando. O PDV vai fechar e abrir sozinho em instantes.
      </p>
    );
  }
  if (instalar.data?.resultado === "manual") {
    return (
      <p role="status" className="text-sm">
        O instalador foi aberto. Conclua a instalação e abra o PDV de novo. Arquivo: {instalar.data.arquivo}
      </p>
    );
  }
  return (
    <div className="flex flex-col gap-2 text-sm">
      {instalar.error && (
        <p role="alert" className="text-destructive">
          {mensagemDeErro(instalar.error)}
        </p>
      )}
      {confirmando ? (
        <div className="flex flex-wrap items-center gap-2">
          <span>O PDV vai fechar para atualizar. Termine ou cancele a venda em andamento antes.</span>
          <Button type="button" size="sm" onClick={() => instalar.mutate()}>
            Atualizar agora
          </Button>
          {!oferta.obrigatoria && (
            <Button type="button" size="sm" variant="outline" onClick={() => setConfirmando(false)}>
              Voltar
            </Button>
          )}
        </div>
      ) : (
        <div>
          <Button type="button" size="sm" onClick={() => (oferta.obrigatoria ? instalar.mutate() : setConfirmando(true))}>
            <Download aria-hidden /> {oferta.obrigatoria ? "Atualizar agora" : "Atualizar"}
          </Button>
        </div>
      )}
    </div>
  );
}

/**
 * Aviso de versão nova. Opcional: faixa no topo, que o operador adia. Obrigatória (correção grave publicada pelo painel):
 * a tela inteira, sem como vender até atualizar.
 */
export function AvisoDeAtualizacao() {
  const { data: oferta } = useQuery(consultaDaAtualizacao);
  const { data: versao } = useQuery(consultaDaVersao);
  const [adiada, setAdiada] = useState<string | null>(null);

  if (!oferta) return null;

  if (oferta.obrigatoria) {
    return (
      <div role="alertdialog" aria-modal="true" aria-label="Atualização obrigatória" className="fixed inset-0 z-50 flex items-center justify-center bg-background p-6">
        <div className="flex max-w-lg flex-col gap-3">
          <p className="text-xl font-semibold">Atualização obrigatória</p>
          <p className="text-sm text-muted-foreground">
            A versão {oferta.versao} corrige um problema importante. {versao ? `Este PDV está na ${versao}. ` : ""}É preciso atualizar para continuar vendendo.
          </p>
          {oferta.notas && <p className="whitespace-pre-line rounded-md border p-3 text-sm">{oferta.notas}</p>}
          <Instalacao oferta={oferta} />
        </div>
      </div>
    );
  }

  if (adiada === oferta.versao) return null;
  return (
    <div role="status" className="flex flex-col gap-2 bg-accent px-4 py-2 text-sm text-accent-foreground">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span>
          <b>Nova versão {oferta.versao} disponível.</b> {versao ? `Você está na ${versao}.` : ""}
        </span>
        <Button type="button" size="sm" variant="ghost" onClick={() => setAdiada(oferta.versao)}>
          Depois
        </Button>
      </div>
      {oferta.notas && <p className="whitespace-pre-line text-xs">{oferta.notas}</p>}
      <Instalacao oferta={oferta} />
    </div>
  );
}
