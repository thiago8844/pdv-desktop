import { Download, Printer } from "lucide-react";
import { useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { useAtalho } from "@/features/atalhos/contexto";
import { Tecla } from "@/features/atalhos/Tecla";
import { toast } from "sonner";

import { linhasDaPromissoria, linhasDoComprovante } from "@/features/impressora/termico";
import {
  type Comprovante as ConfiguracaoDoComprovante,
  type ConfiguracaoDaImpressora,
  imprimirTermico,
  type LinhaTermica,
  mensagemDeErro,
  salvarPdf,
  type NotaPromissoria as ConfiguracaoDaPromissoria,
} from "@/lib/comandos";

import { Comprovante, type ReciboDaVenda } from "./Comprovante";
import { imprimirDocumento } from "./impressao";
import { NotaPromissoria, temPromissoria } from "./NotaPromissoria";

type Estado = "perguntando" | "impresso" | "dispensado";

function Pergunta({
  texto,
  estado,
  aoImprimir,
  aoDispensar,
  aoSalvar,
  atalho,
}: {
  texto: string;
  estado: Estado;
  aoImprimir: () => void;
  aoDispensar: () => void;
  aoSalvar: () => void;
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
        <Button type="button" variant="outline" size="sm" onClick={aoSalvar}>
          <Download aria-hidden /> Salvar PDF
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
  termica = null,
}: {
  recibo: ReciboDaVenda;
  comprovante: ConfiguracaoDoComprovante;
  promissoria: ConfiguracaoDaPromissoria;
  /** Impressora térmica deste computador. Sem ela, imprime pela impressão comum do sistema. */
  termica?: ConfiguracaoDaImpressora | null;
}) {
  const usaTermica = termica !== null && termica.conexao.tipo !== "nenhuma";
  // Térmica: manda os bytes direto à impressora, com os erros em palavras de balcão. Comum: diálogo de impressão do sistema.
  const imprimir = (documento: "comprovante" | "promissoria") => {
    if (!usaTermica) return imprimirDocumento(documento);
    const linhas: LinhaTermica[] =
      documento === "comprovante" ? linhasDoComprovante(recibo, termica.colunas) : linhasDaPromissoria(recibo, termica.colunas);
    imprimirTermico(linhas).catch((erro) => toast.error(mensagemDeErro(erro)));
  };
  const salvar = (documento: "comprovante" | "promissoria") => {
    const colunas = termica?.colunas ?? 48;
    const linhas = documento === "comprovante" ? linhasDoComprovante(recibo, colunas) : linhasDaPromissoria(recibo, colunas);
    const nome = `${documento === "comprovante" ? "comprovante_venda" : "promissoria_venda"}_${recibo.numero_local}.pdf`;
    salvarPdf(nome, linhas, colunas)
      .then((caminho) => caminho && toast.success(`PDF salvo em ${caminho}`))
      .catch((erro) => toast.error(mensagemDeErro(erro)));
  };
  const [doComprovante, setDoComprovante] = useState<Estado>(comprovante === "AUTOMATICA" ? "impresso" : "perguntando");
  const [daPromissoria, setDaPromissoria] = useState<Estado>("perguntando");

  const imprimirComprovante = () => {
    setDoComprovante("impresso");
    imprimir("comprovante");
  };
  const imprimirPromissoria = () => {
    setDaPromissoria("impresso");
    imprimir("promissoria");
  };

  // Automático: imprime sozinho, uma vez por venda, depois de o comprovante entrar na página.
  useEffect(() => {
    if (comprovante !== "AUTOMATICA") return;
    const espera = window.setTimeout(() => imprimir("comprovante"), 150);
    return () => window.clearTimeout(espera);
    // eslint-disable-next-line react-hooks/exhaustive-deps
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
          aoSalvar={() => salvar("comprovante")}
          aoDispensar={() => setDoComprovante("dispensado")}
          atalho
        />
      )}
      {mostraPromissoria && (
        <Pergunta
          texto="Imprimir a nota promissória das parcelas a prazo?"
          estado={daPromissoria}
          aoImprimir={imprimirPromissoria}
          aoSalvar={() => salvar("promissoria")}
          aoDispensar={() => setDaPromissoria("dispensado")}
        />
      )}
      {comprovante !== "DESATIVADO" && !usaTermica && <Comprovante recibo={recibo} />}
      {mostraPromissoria && !usaTermica && <NotaPromissoria recibo={recibo} />}
    </section>
  );
}
