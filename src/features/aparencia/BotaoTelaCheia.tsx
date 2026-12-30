import { Maximize, Minimize } from "lucide-react";
import { useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { useAtalho } from "@/features/atalhos/contexto";
import { Tecla } from "@/features/atalhos/Tecla";
import { mensagemDeErro } from "@/lib/comandos";
import { toast } from "sonner";

import { definirTelaCheia, estaEmTelaCheia, reaplicarTelaCheia } from "./telaCheia";

/** Tela cheia no Windows e no Linux, pelo botão ou pela tecla F11. A escolha vale também na próxima abertura. */
export function BotaoTelaCheia({ className, compacto = false }: { className?: string; /** Só o ícone. */ compacto?: boolean }) {
  const [cheia, setCheia] = useState(false);

  useEffect(() => {
    void reaplicarTelaCheia().then(estaEmTelaCheia).then(setCheia).catch(() => undefined);
  }, []);

  const alternar = async () => {
    try {
      const nova = !(await estaEmTelaCheia());
      await definirTelaCheia(nova);
      setCheia(nova);
    } catch (erro) {
      toast.error(mensagemDeErro(erro));
    }
  };
  useAtalho("telaCheia", () => void alternar(), { emDialogo: true });

  const rotulo = cheia ? "Sair da tela cheia" : "Tela cheia";
  if (compacto) {
    return (
      <Button type="button" variant="ghost" size="icon-sm" className={className} aria-label={rotulo} title={`${rotulo} (F11)`} onClick={() => void alternar()}>
        {cheia ? <Minimize aria-hidden /> : <Maximize aria-hidden />}
      </Button>
    );
  }

  return (
    <Button type="button" variant="outline" size="sm" className={className} onClick={() => void alternar()}>
      {cheia ? <Minimize aria-hidden /> : <Maximize aria-hidden />}
      {rotulo} <Tecla id="telaCheia" />
    </Button>
  );
}
