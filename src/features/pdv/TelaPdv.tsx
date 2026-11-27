import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { LogOut, Settings } from "lucide-react";

import { Button } from "@/components/ui/button";
import { consultaDaSessao } from "@/features/login/consultas";
import { consultaDoTerminal } from "@/features/terminal/consultas";
import { sair } from "@/lib/comandos";

// Moldura do PDV: as funcionalidades entram em <main>.
export function TelaPdv() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const { data: estado } = useQuery(consultaDoTerminal);
  const { data: sessao } = useQuery(consultaDaSessao);

  const saida = useMutation({
    mutationFn: sair,
    onSuccess: async () => {
      queryClient.setQueryData(consultaDaSessao.queryKey, null);
      await navigate({ to: "/login" });
    },
  });

  const empresa = estado?.dados?.empresa;

  return (
    <div className="flex h-screen flex-col">
      <header className="flex items-center justify-between border-b px-4 py-3">
        <div>
          <p className="font-semibold">{estado?.terminal.nome}</p>
          <p className="text-sm text-muted-foreground">{empresa?.nome_fantasia ?? empresa?.razao_social}</p>
        </div>
        <div className="flex items-center gap-4">
          <p className="text-sm">{sessao?.operador.nome}</p>
          {sessao?.permissoes.configurar_pdv && (
            <Button variant="outline" onClick={() => navigate({ to: "/configuracoes" })}>
              <Settings aria-hidden />
              Configurações
            </Button>
          )}
          <Button variant="outline" onClick={() => saida.mutate()} disabled={saida.isPending}>
            <LogOut aria-hidden />
            Sair
          </Button>
        </div>
      </header>
      <main className="flex flex-1 items-center justify-center bg-muted p-6">
        <p className="text-2xl font-semibold">Você entrou no PDV</p>
      </main>
    </div>
  );
}
