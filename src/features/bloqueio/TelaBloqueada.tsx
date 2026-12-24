import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Loader2, Lock } from "lucide-react";

import { Button } from "@/components/ui/button";
import { type Bloqueio, verificarBloqueio } from "@/lib/comandos";

import { consultaDoBloqueio } from "./consultas";

/**
 * Empresa bloqueada pelo suporte: o PDV não deixa vender, abrir caixa nem entrar. Nada é apagado e a fila de vendas
 * fica guardada. Libera sozinho quando o servidor voltar a responder normalmente.
 */
export function TelaBloqueada({ bloqueio }: { bloqueio: Bloqueio }) {
  const queryClient = useQueryClient();
  const conferir = useMutation({
    mutationFn: verificarBloqueio,
    onSuccess: (situacao) => queryClient.setQueryData(consultaDoBloqueio.queryKey, situacao),
  });
  const desde = new Date(bloqueio.desde_ms);

  return (
    <main role="alertdialog" aria-modal="true" aria-label="Cliente bloqueado" className="flex min-h-screen items-center justify-center bg-background p-6">
      <div className="flex max-w-md flex-col items-center gap-4 text-center">
        <Lock className="size-14 text-destructive" aria-hidden />
        <p className="text-2xl font-semibold">Cliente bloqueado</p>
        <p className="text-muted-foreground">Entre em contato com o suporte.</p>
        <p className="text-xs text-muted-foreground">
          As vendas já feitas estão guardadas neste computador e seguem para o servidor quando o acesso voltar. Bloqueado desde{" "}
          {desde.toLocaleDateString("pt-BR")} {desde.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" })}.
        </p>
        {conferir.data === null && <p role="status" className="text-sm">Acesso liberado.</p>}
        <Button type="button" variant="outline" disabled={conferir.isPending} onClick={() => conferir.mutate()}>
          {conferir.isPending && <Loader2 className="animate-spin" aria-hidden />} Já foi liberado? Conferir agora
        </Button>
        <p className="text-xs text-muted-foreground">O PDV confere sozinho a cada 30 segundos.</p>
      </div>
    </main>
  );
}
