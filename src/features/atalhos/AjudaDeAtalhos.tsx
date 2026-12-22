import { useState } from "react";

import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";

import { useAtalho } from "./contexto";
import { ATALHOS, GRUPOS, IDS_DOS_ATALHOS } from "./mapa";
import { Tecla } from "./Tecla";

const DICAS = [
  ["3*7891234", "No campo de busca, vende 3 unidades do produto de uma vez."],
  ["↑ ↓ Enter", "No campo de busca, escolhem e adicionam o produto da lista. Esc limpa a busca."],
  ["Leitor", "O leitor de código de barras funciona mesmo com o foco fora do campo de busca."],
  ["Enter", "Num campo de quantidade ou desconto, confirma e volta para a busca."],
] as const;

// F1 liga e desliga. Fica montada o tempo todo no provedor, por isso o atalho vale em qualquer tela.
export function AjudaDeAtalhos() {
  const [aberta, setAberta] = useState(false);
  useAtalho("ajuda", () => setAberta((atual) => !atual), { emDialogo: true });

  return (
    <Dialog open={aberta} onOpenChange={setAberta}>
      <DialogContent className="max-h-[90vh] overflow-auto sm:max-w-3xl">
        <DialogHeader>
          <DialogTitle>Atalhos do teclado</DialogTitle>
          <DialogDescription>
            Tudo da venda dá para fazer sem o mouse. Aperte <Tecla id="ajuda" /> para abrir e fechar esta lista.
          </DialogDescription>
        </DialogHeader>

        <div className="grid grid-cols-2 gap-x-8 gap-y-5">
          {GRUPOS.filter((grupo) => grupo !== "Geral").map((grupo) => (
            <section key={grupo} className="flex flex-col gap-1.5">
              <p className="text-sm font-semibold">{grupo}</p>
              <ul className="flex flex-col gap-1">
                {IDS_DOS_ATALHOS.filter((id) => ATALHOS[id].grupo === grupo && !("naAjuda" in ATALHOS[id])).map((id) => {
                  const atalho = ATALHOS[id];
                  return (
                    <li key={id} className="flex items-center justify-between gap-3 text-sm">
                      <span>{atalho.rotulo}</span>
                      <span className="flex shrink-0 items-center gap-1">
                        {"resumo" in atalho ? (
                          <Tecla combinacao={atalho.teclas[0]} className="mr-0.5" />
                        ) : (
                          atalho.teclas.map((tecla, indice) => (
                            <span key={tecla} className="flex items-center gap-1">
                              {indice > 0 && <span className="text-xs text-muted-foreground">ou</span>}
                              <Tecla combinacao={tecla} />
                            </span>
                          ))
                        )}
                        {"resumo" in atalho && <span className="text-xs text-muted-foreground">a 9</span>}
                      </span>
                    </li>
                  );
                })}
              </ul>
            </section>
          ))}
        </div>

        <section className="flex flex-col gap-1.5 border-t pt-4">
          <p className="text-sm font-semibold">Dicas</p>
          <ul className="flex flex-col gap-1 text-sm">
            {DICAS.map(([quem, dica]) => (
              <li key={quem} className="flex gap-3">
                <span className="w-28 shrink-0 font-medium">{quem}</span>
                <span className="text-muted-foreground">{dica}</span>
              </li>
            ))}
          </ul>
        </section>
      </DialogContent>
    </Dialog>
  );
}
