import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Loader2, RefreshCw } from "lucide-react";
import { useEffect } from "react";

import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { consultaDoTerminal } from "@/features/terminal/consultas";
import { atualizarTerminal, mensagemDeErro } from "@/lib/comandos";

// Provisória: confirma a liberação. A escolha do operador entra aqui.
export function TelaInicial() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const { data: estado } = useQuery(consultaDoTerminal);

  const atualizacao = useMutation({
    mutationFn: atualizarTerminal,
    onSettled: async () => {
      await queryClient.invalidateQueries(consultaDoTerminal);
      const atual = await queryClient.fetchQuery(consultaDoTerminal);
      if (atual?.revogado) await navigate({ to: "/ativacao" });
    },
  });

  // Busca os dados do caixa ao abrir; sem internet, vale o que está salvo.
  const { mutate } = atualizacao;
  useEffect(() => mutate(), [mutate]);

  if (!estado) return null;

  const empresa = estado.dados?.empresa;

  return (
    <main className="flex min-h-screen items-center justify-center bg-muted p-6">
      <Card className="w-full max-w-lg">
        <CardHeader>
          <CardTitle className="text-xl">{estado.terminal.nome}</CardTitle>
          <CardDescription>
            {empresa ? (empresa.nome_fantasia ?? empresa.razao_social) : "Dados da empresa ainda não baixados"}
            {empresa?.cidade && ` · ${empresa.cidade}/${empresa.uf}`}
          </CardDescription>
        </CardHeader>
        <CardContent className="flex flex-col gap-3 text-sm">
          <p>Computador liberado para {estado.url}.</p>
          {estado.dados && !estado.dados.configurado && (
            <p role="alert" className="text-destructive">
              Faltam o centro de custo ou o plano de contas nas configurações do PDV. Não é possível vender.
            </p>
          )}
          {estado.terminal.removido && (
            <p role="alert" className="text-destructive">
              Este caixa foi removido das configurações do PDV.
            </p>
          )}
          {atualizacao.error && (
            <p role="alert" className="text-destructive">
              {mensagemDeErro(atualizacao.error)}
            </p>
          )}
          <Button variant="outline" onClick={() => mutate()} disabled={atualizacao.isPending}>
            {atualizacao.isPending ? <Loader2 className="animate-spin" aria-hidden /> : <RefreshCw aria-hidden />}
            Atualizar dados
          </Button>
        </CardContent>
      </Card>
    </main>
  );
}
