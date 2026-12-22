import { cn } from "@/lib/utils";

import { teclaDe, type IdDoAtalho } from "./mapa";
import { partesNaTela } from "./teclas";

type Props = { id?: IdDoAtalho; combinacao?: string; className?: string };

// A tecla desenhada ao lado do que ela faz. É só dica visual: leitores de tela usam o próprio botão.
export function Tecla({ id, combinacao, className }: Props) {
  const texto = combinacao ?? (id ? teclaDe(id) : "");
  return (
    <span aria-hidden className="inline-flex items-center gap-0.5">
      {partesNaTela(texto).map((parte, indice) => (
        <kbd
          key={indice}
          className={cn(
            "inline-flex h-[1.15rem] min-w-[1.15rem] items-center justify-center rounded border border-b-2 bg-muted px-1 font-sans text-[0.65rem] leading-none font-medium text-muted-foreground",
            className,
          )}
        >
          {parte}
        </kbd>
      ))}
    </span>
  );
}
