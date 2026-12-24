import { useQuery } from "@tanstack/react-query";
import { Loader2, RefreshCw } from "lucide-react";

import { Button } from "@/components/ui/button";
import { mensagemDeErro } from "@/lib/comandos";

import { consultaDaAtualizacao, consultaDaVersao } from "./consultas";

/** Versão instalada e botão para procurar atualização na hora (a consulta automática roda a cada 6 horas). */
export function VersaoDoPdv() {
  const { data: versao } = useQuery(consultaDaVersao);
  const { data: oferta, error, isFetching, refetch, isFetched } = useQuery(consultaDaAtualizacao);

  return (
    <div className="flex items-center justify-between gap-3 py-3 text-sm">
      <div>
        <p className="font-medium">Versão do PDV: {versao ?? "…"}</p>
        <p className="text-muted-foreground" role="status">
          {isFetching
            ? "Procurando atualização…"
            : error
              ? `Não consegui procurar agora: ${mensagemDeErro(error)}`
              : oferta
                ? `Nova versão ${oferta.versao} disponível (aviso no topo da tela).`
                : isFetched
                  ? "Este PDV está atualizado."
                  : ""}
        </p>
      </div>
      <Button type="button" variant="outline" size="sm" disabled={isFetching} onClick={() => void refetch()}>
        {isFetching ? <Loader2 className="animate-spin" aria-hidden /> : <RefreshCw aria-hidden />} Procurar atualização
      </Button>
    </div>
  );
}
