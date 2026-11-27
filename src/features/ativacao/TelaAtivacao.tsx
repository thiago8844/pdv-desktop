import { zodResolver } from "@hookform/resolvers/zod";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { KeyRound, Loader2 } from "lucide-react";
import { useForm } from "react-hook-form";

import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";
import { consultaDoTerminal } from "@/features/terminal/consultas";
import { ativarTerminal, atualizarTerminal, mensagemDeErro } from "@/lib/comandos";

import { esquemaDaAtivacao } from "./esquema";

export function TelaAtivacao() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const formulario = useForm({
    resolver: zodResolver(esquemaDaAtivacao),
    defaultValues: { chave: "" },
  });

  const ativacao = useMutation({
    mutationFn: async (chave: string) => {
      await ativarTerminal(chave);
      // A chave já foi consumida: se os dados do caixa falharem aqui, a tela inicial tenta de novo.
      await atualizarTerminal().catch(() => undefined);
    },
    onSuccess: async () => {
      await queryClient.invalidateQueries(consultaDoTerminal);
      await navigate({ to: "/" });
    },
  });

  const erro = formulario.formState.errors.chave?.message ?? (ativacao.error && mensagemDeErro(ativacao.error));
  const enviar = formulario.handleSubmit(({ chave }) => ativacao.mutate(chave));

  return (
    <main className="flex min-h-screen items-center justify-center bg-muted p-6">
      <Card className="w-full max-w-lg">
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-xl">
            <KeyRound className="size-5" aria-hidden />
            Liberar este computador
          </CardTitle>
          <CardDescription>
            No ClickFinanças, abra Configurações &gt; PDV, escolha um caixa do tipo Desktop, clique em Gerar chave e
            copie. A chave vale uma vez, por 10 minutos.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <form onSubmit={enviar} className="flex flex-col gap-3" noValidate>
            <Label htmlFor="chave">Chave de liberação</Label>
            <Textarea
              id="chave"
              autoFocus
              rows={4}
              spellCheck={false}
              placeholder="CFPDV1.…"
              className="resize-none break-all font-mono"
              disabled={ativacao.isPending}
              aria-invalid={Boolean(erro)}
              aria-describedby={erro ? "erro-da-chave" : undefined}
              {...formulario.register("chave", { onChange: () => ativacao.reset() })}
              onKeyDown={(evento) => {
                // Enter envia: a chave é uma linha só.
                if (evento.key === "Enter") {
                  evento.preventDefault();
                  void enviar();
                }
              }}
            />
            {erro && (
              <p id="erro-da-chave" role="alert" className="text-sm text-destructive">
                {erro}
              </p>
            )}
            <Button type="submit" size="lg" className="h-12 text-base" disabled={ativacao.isPending}>
              {ativacao.isPending && <Loader2 className="animate-spin" aria-hidden />}
              {ativacao.isPending ? "Liberando…" : "Liberar computador"}
            </Button>
          </form>
        </CardContent>
      </Card>
    </main>
  );
}
