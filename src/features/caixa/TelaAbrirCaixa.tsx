import { zodResolver } from "@hookform/resolvers/zod";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Loader2, LogOut } from "lucide-react";
import { useId } from "react";
import { Controller, useForm } from "react-hook-form";

import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { ClientesDoPdv } from "@/features/clientes/ClientesDoPdv";
import { consultaDaSessao } from "@/features/login/consultas";
import { consultaDoTerminal } from "@/features/terminal/consultas";
import { abrirCaixa, mensagemDeErro, sair } from "@/lib/comandos";

import { consultaDoCaixa, consultaDaAbertura } from "./consultas";
import { esquemaDaAbertura, type FormularioDaAbertura } from "./esquema";

export function TelaAbrirCaixa() {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const idValor = useId();
  const { data: estado } = useQuery(consultaDoTerminal);
  const { data: sessao } = useQuery(consultaDaSessao);
  const { data: abertura } = useQuery(consultaDaAbertura);

  const formulario = useForm<FormularioDaAbertura>({
    resolver: zodResolver(esquemaDaAbertura),
    defaultValues: { valor: "", turno: "" },
  });
  const turnoEscolhido = formulario.watch("turno");

  const abrir = useMutation({
    mutationFn: (dados: FormularioDaAbertura) => abrirCaixa(dados.valor.replace(",", "."), dados.turno || null),
    onSuccess: async (caixa) => {
      queryClient.setQueryData(consultaDoCaixa.queryKey, caixa);
      await navigate({ to: "/venda" });
    },
  });

  const trocarUsuario = useMutation({
    mutationFn: sair,
    onSuccess: async () => {
      queryClient.setQueryData(consultaDaSessao.queryKey, null);
      await navigate({ to: "/login" });
    },
  });

  const exigeTurno = abertura?.turnos_habilitados ?? false;
  const erroDoTurno = exigeTurno && !turnoEscolhido ? "Escolha o turno que está começando." : null;

  const enviar = formulario.handleSubmit((dados) => {
    if (exigeTurno && !dados.turno) return;
    abrir.mutate(dados);
  });

  return (
    <main className="flex min-h-screen items-center justify-center bg-muted p-6">
      <Card className="w-full max-w-md">
        <CardHeader>
          <CardTitle className="text-xl">Abrir o caixa</CardTitle>
          <CardDescription>
            {estado?.terminal.nome} · operador {sessao?.operador.nome}. Depois de aberto, o caixa continua para
            qualquer usuário que entrar neste computador, até ser fechado.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <form onSubmit={enviar} className="flex flex-col gap-4" noValidate>
            {exigeTurno && (
              <div className="flex flex-col gap-2">
                <Label htmlFor="turno">Turno</Label>
                <Controller
                  control={formulario.control}
                  name="turno"
                  render={({ field }) => (
                    <Select value={field.value} onValueChange={field.onChange} disabled={abrir.isPending}>
                      <SelectTrigger id="turno" className="h-12 w-full text-base">
                        <SelectValue placeholder="Selecione o turno" />
                      </SelectTrigger>
                      <SelectContent>
                        {abertura?.turnos.map((turno) => (
                          <SelectItem key={turno.nome} value={turno.nome} className="py-3 text-base">
                            {turno.nome} · {turno.inicio} às {turno.fim}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                  )}
                />
                {erroDoTurno && <p className="text-sm text-destructive">{erroDoTurno}</p>}
              </div>
            )}

            <div className="flex flex-col gap-2">
              <Label htmlFor={idValor}>Dinheiro inicial para troco (R$)</Label>
              <Input
                id={idValor}
                inputMode="decimal"
                autoFocus
                placeholder="0,00"
                className="h-12 text-right text-lg"
                disabled={abrir.isPending}
                aria-invalid={Boolean(formulario.formState.errors.valor)}
                {...formulario.register("valor")}
              />
              <p className="text-xs text-muted-foreground">Pode ser zero.</p>
            </div>

            {(formulario.formState.errors.valor || abrir.error) && (
              <p role="alert" className="text-sm text-destructive">
                {formulario.formState.errors.valor?.message ?? mensagemDeErro(abrir.error)}
              </p>
            )}

            <Button type="submit" size="lg" className="h-12 text-base" disabled={abrir.isPending}>
              {abrir.isPending && <Loader2 className="animate-spin" aria-hidden />}
              {abrir.isPending ? "Abrindo…" : "Abrir caixa"}
            </Button>
            <Button type="button" variant="ghost" onClick={() => trocarUsuario.mutate()} disabled={trocarUsuario.isPending}>
              <LogOut aria-hidden />
              Trocar usuário
            </Button>
          </form>
          {/* Fora do formulário: cadastrar cliente não depende do caixa e não pode abri-lo sem querer. */}
          <div className="mt-2 flex justify-center">
            <ClientesDoPdv />
          </div>
        </CardContent>
      </Card>
    </main>
  );
}
