import { zodResolver } from "@hookform/resolvers/zod";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Loader2, RefreshCw } from "lucide-react";
import { useEffect, useRef } from "react";
import { Controller, useForm } from "react-hook-form";

import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { consultaDoTerminal } from "@/features/terminal/consultas";
import { DesvincularCaixa } from "@/features/terminal/DesvincularCaixa";
import { atualizarTerminal, entrar, mensagemDeErro, type Erro } from "@/lib/comandos";

import { consultaDaSessao, consultaDosOperadores } from "./consultas";
import { esquemaDoLogin } from "./esquema";

// O usuário é escolhido na lista: só a senha pode estar errada.
const mensagemDoLogin = (erro: unknown) =>
  (erro as Partial<Erro>).codigo === "credenciais_invalidas" ? "Senha incorreta." : mensagemDeErro(erro);

export function TelaLogin() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const senhaRef = useRef<HTMLInputElement | null>(null);
  const { data: estado } = useQuery(consultaDoTerminal);
  const operadores = useQuery({ ...consultaDosOperadores, refetchOnMount: "always" });

  const formulario = useForm({
    resolver: zodResolver(esquemaDoLogin),
    defaultValues: { email: "", senha: "" },
  });

  // Atualiza os dados do caixa; sem internet, vale o que está salvo.
  const atualizacao = useMutation({
    mutationFn: atualizarTerminal,
    onSettled: () => queryClient.invalidateQueries(consultaDoTerminal),
  });
  const { mutate: atualizar } = atualizacao;
  useEffect(() => atualizar(), [atualizar]);

  const login = useMutation({
    mutationFn: ({ email, senha }: { email: string; senha: string }) => entrar(email, senha),
    onSuccess: async (sessao) => {
      queryClient.setQueryData(consultaDaSessao.queryKey, sessao);
      await navigate({ to: "/" });
    },
    onError: async () => {
      formulario.resetField("senha");
      // Se o erro foi revogação, o estado do terminal mudou.
      await queryClient.invalidateQueries(consultaDoTerminal);
      senhaRef.current?.focus();
    },
  });

  // Computador revogado no painel: volta para a liberação.
  useEffect(() => {
    if (estado?.revogado) void navigate({ to: "/ativacao" });
  }, [estado?.revogado, navigate]);

  // Com um só operador não há o que escolher.
  useEffect(() => {
    if (operadores.data?.length === 1) formulario.setValue("email", operadores.data[0].email);
  }, [operadores.data, formulario]);

  const { errors } = formulario.formState;
  const erro =
    errors.email?.message ??
    errors.senha?.message ??
    (login.error && mensagemDoLogin(login.error)) ??
    (operadores.error && mensagemDeErro(operadores.error));
  const empresa = estado?.dados?.empresa;
  const senha = formulario.register("senha", { onChange: () => login.reset() });

  return (
    <main className="flex min-h-screen items-center justify-center bg-muted p-6">
      <Card className="w-full max-w-md">
        <CardHeader>
          <CardTitle className="text-xl">{estado?.terminal.nome}</CardTitle>
          <CardDescription>{empresa ? (empresa.nome_fantasia ?? empresa.razao_social) : "PDV ClickFinanças"}</CardDescription>
        </CardHeader>
        <CardContent>
          <form onSubmit={formulario.handleSubmit((dados) => login.mutate(dados))} className="flex flex-col gap-3" noValidate>
            <div className="flex items-center justify-between">
              <Label htmlFor="operador">Usuário</Label>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onClick={() => operadores.refetch()}
                disabled={operadores.isFetching || login.isPending}
                aria-label="Atualizar lista de usuários"
              >
                <RefreshCw className={operadores.isFetching ? "animate-spin" : undefined} aria-hidden />
                Atualizar lista
              </Button>
            </div>
            <Controller
              control={formulario.control}
              name="email"
              render={({ field }) => (
                <Select
                  value={field.value}
                  onValueChange={(valor) => {
                    field.onChange(valor);
                    formulario.resetField("senha");
                    login.reset();
                  }}
                  disabled={!operadores.data?.length || login.isPending}
                >
                  <SelectTrigger id="operador" autoFocus className="w-full text-base data-[size=default]:h-12">
                    <SelectValue placeholder={operadores.isFetching ? "Carregando usuários…" : "Selecione o usuário"} />
                  </SelectTrigger>
                  <SelectContent
                    position="popper"
                    onCloseAutoFocus={(evento) => {
                      // Depois de escolher, o próximo passo é digitar a senha.
                      if (formulario.getValues("email")) {
                        evento.preventDefault();
                        senhaRef.current?.focus();
                      }
                    }}
                  >
                    {operadores.data?.map((operador) => (
                      <SelectItem key={operador.id} value={operador.email} className="py-3 text-base">
                        {operador.nome}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              )}
            />

            <Label htmlFor="senha">Senha</Label>
            <Input
              id="senha"
              type="password"
              autoComplete="off"
              className="h-12 text-base"
              readOnly={login.isPending}
              aria-invalid={Boolean(login.error || errors.senha)}
              {...senha}
              ref={(elemento) => {
                senha.ref(elemento);
                senhaRef.current = elemento;
              }}
            />

            {erro && (
              <p role="alert" className="text-sm text-destructive">
                {erro}
              </p>
            )}
            {operadores.data?.length === 0 && (
              <p role="alert" className="text-sm text-destructive">
                Nenhum usuário tem permissão para usar o PDV.
              </p>
            )}
            {estado?.dados && !estado.dados.configurado && (
              <p role="alert" className="text-sm text-destructive">
                Faltam o centro de custo ou o plano de contas nas configurações do PDV.
              </p>
            )}

            <Button type="submit" size="lg" className="h-12 text-base" disabled={login.isPending}>
              {login.isPending && <Loader2 className="animate-spin" aria-hidden />}
              {login.isPending ? "Entrando…" : "Entrar"}
            </Button>
            {operadores.error && (
              <Button type="button" variant="outline" onClick={() => operadores.refetch()} disabled={operadores.isFetching}>
                <RefreshCw className={operadores.isFetching ? "animate-spin" : undefined} aria-hidden />
                Tentar novamente
              </Button>
            )}
          </form>
        </CardContent>
        <CardFooter className="justify-center">
          <DesvincularCaixa />
        </CardFooter>
      </Card>
    </main>
  );
}
