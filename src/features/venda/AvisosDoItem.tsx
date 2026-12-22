import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";

/**
 * Avisos de uma linha da venda (saldo, cadastro fiscal). Não ocupam espaço no texto: viram um "!" vermelho ao lado do
 * nome, e a mensagem aparece ao passar o mouse ou ao focar com o teclado. A venda segue em qualquer caso.
 */
export function AvisosDoItem({ mensagens, rotulo }: { mensagens: string[]; rotulo: string }) {
  if (mensagens.length === 0) return null;
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span
          tabIndex={0}
          role="img"
          aria-label={`Aviso sobre ${rotulo}: ${mensagens.join(" ")}`}
          className="ml-2 inline-flex size-4 shrink-0 cursor-help items-center justify-center rounded-full bg-red-600 align-middle text-[11px] leading-none font-bold text-white outline-none focus-visible:ring-2 focus-visible:ring-red-300"
        >
          !
        </span>
      </TooltipTrigger>
      <TooltipContent>
        {mensagens.map((mensagem) => (
          <p key={mensagem}>{mensagem}</p>
        ))}
      </TooltipContent>
    </Tooltip>
  );
}
