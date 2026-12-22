import { Printer } from "lucide-react";
import { useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { useAtalho } from "@/features/atalhos/contexto";
import { Tecla } from "@/features/atalhos/Tecla";
import type { Comprovante as ConfiguracaoDoComprovante, NotaPromissoria as ConfiguracaoDaPromissoria } from "@/lib/comandos";

import { Comprovante, type ReciboDaVenda } from "./Comprovante";
import { imprimirDocumento } from "./impressao";
import { NotaPromissoria, temPromissoria } from "./NotaPromissoria";

type Estado = "perguntando" | "impresso" | "dispensado";

function Pergunta({
  texto,
  estado,
  aoImprimir,
  aoDispensar,
  atalho,
}: {
  texto: string;
  estado: Estado;
  aoImprimir: () => void;
  aoDispensar: () => void;
  atalho?: boolean;
}) {
  if (estado === "dispensado") return null;
  return (
    <div className="flex items-center justify-between gap-3 rounded-md border p-3 text-sm">
      <p>{estado === "impresso" ? `${texto.replace("?", "")}: enviado para a impressão.` : texto}</p>
      <div className="flex shrink-0 gap-2">
        <Button type="button" variant="outline" size="sm" onClick={aoImprimir}>
          <Printer aria-hidden /> {estado === "impresso" ? "Imprimir de novo" : "Imprimir"}
          {atalho && estado === "perguntando" && <Tecla id="imprimir" />}
        </Button>
        {estado === "perguntando" && (
          <Button type="button" variant="ghost" size="sm" onClick={aoDispensar}>
            Não
          </Button>
        )}
      </div>
    </div>
  );
}

/**
 * O que imprimir depois da venda, conforme a configuração do PDV:
 * comprovante (não imprimir, perguntar ou imprimir sozinho) e nota promissória das parcelas a prazo (desativada ou perguntar).
 */
export function ImpressoesDaVenda({
  recibo,
  comprovante,
  promissoria,
}: {
  recibo: ReciboDaVenda;
  comprovante: ConfiguracaoDoComprovante;
  promissoria: ConfiguracaoDaPromissoria;
}) {
  const [doComprovante, setDoComprovante] = useState<Estado>(comprovante === "AUTOMATICA" ? "impresso" : "perguntando");
  const [daPromissoria, setDaPromissoria] = useState<Estado>("perguntando");

  const imprimirComprovante = () => {
    setDoComprovante("impresso");
    imprimirDocumento("comprovante");
  };
  const imprimirPromissoria = () => {
    setDaPromissoria("impresso");
    imprimirDocumento("promissoria");
  };

  // Automático: imprime sozinho, uma vez por venda, depois de o comprovante entrar na página.
  useEffect(() => {
    if (comprovante !== "AUTOMATICA") return;
    const espera = window.setTimeout(() => imprimirDocumento("comprovante"), 150);
    return () => window.clearTimeout(espera);
  }, [comprovante, recibo.operacao_id]);

  useAtalho("imprimir", () => (comprovante === "DESATIVADO" ? false : imprimirComprovante()), { ativo: comprovante !== "DESATIVADO", emDialogo: true });

  const mostraPromissoria = promissoria === "CLIQUE" && temPromissoria(recibo);
  if (comprovante === "DESATIVADO" && !mostraPromissoria) return null;

  return (
    <section aria-label="Impressões" className="flex flex-col gap-2 border-t pt-3">
      {comprovante !== "DESATIVADO" && (
        <Pergunta
          texto="Imprimir o comprovante?"
          estado={doComprovante}
          aoImprimir={imprimirComprovante}
          aoDispensar={() => setDoComprovante("dispensado")}
          atalho
        />
      )}
      {mostraPromissoria && (
        <Pergunta
          texto="Imprimir a nota promissória das parcelas a prazo?"
          estado={daPromissoria}
          aoImprimir={imprimirPromissoria}
          aoDispensar={() => setDaPromissoria("dispensado")}
        />
      )}
      {comprovante !== "DESATIVADO" && <Comprovante recibo={recibo} />}
      {mostraPromissoria && <NotaPromissoria recibo={recibo} />}
    </section>
  );
}
