import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { LogOut, Play, Settings, Wallet } from "lucide-react";

import { Button } from "@/components/ui/button";
import { BotaoDeTema } from "@/features/aparencia/BotaoDeTema";
import { BotaoTelaCheia } from "@/features/aparencia/BotaoTelaCheia";
import { consultaDaVersao } from "@/features/atualizacao/consultas";
import { consultaDaAbertura, consultaDaFila, consultaDoCaixa } from "@/features/caixa/consultas";
import { FecharCaixa } from "@/features/caixa/FecharCaixa";
import { MovimentoDeCaixa } from "@/features/caixa/MovimentoDeCaixa";
import { ClientesDoPdv } from "@/features/clientes/ClientesDoPdv";
import { consultaDaSessao } from "@/features/login/consultas";
import { consultaDoTerminal } from "@/features/terminal/consultas";
import { VendasDoCaixa } from "@/features/venda/VendasDoCaixa";
import { sair } from "@/lib/comandos";

import { useSincronizacaoDoPdv } from "./sincronizacao";

// Os botões do menu são os mesmos do PDV (com as mesmas teclas de atalho), só que grandes.
const CARTAO = "h-24 w-full flex-col gap-2 text-base";

/** Primeira tela depois do login: o menu do PDV. Quem vende de verdade entra por "Iniciar vendas". */
export function TelaMenu() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const { data: estado } = useQuery(consultaDoTerminal);
  const { data: sessao } = useQuery(consultaDaSessao);
  const { data: caixa } = useQuery(consultaDoCaixa);
  const { data: abertura } = useQuery(consultaDaAbertura);
  const { data: fila } = useQuery(consultaDaFila);
  const { data: versao } = useQuery(consultaDaVersao);
  useSincronizacaoDoPdv();

  const saida = useMutation({
    mutationFn: sair,
    onSuccess: async () => {
      queryClient.setQueryData(consultaDaSessao.queryKey, null);
      await navigate({ to: "/login" });
    },
  });

  const empresa = estado?.dados?.empresa;
  // Enquanto não se sabe se há caixa aberto, nenhum botão principal: evita piscar "Iniciar vendas" para depois trocar.
  const carregando = abertura === undefined || caixa === undefined;
  const precisaAbrirCaixa = abertura?.controlar_caixa === true && !caixa;
  const horaDaAbertura = caixa && new Date(caixa.aberto_em).toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });

  return (
    <main className="flex min-h-screen flex-col">
      <header className="flex flex-wrap items-center justify-between gap-3 border-b bg-primary px-6 py-4 text-primary-foreground">
        <div>
          <p className="text-xl font-semibold">{empresa?.nome_fantasia ?? empresa?.razao_social ?? "ClickFinanças PDV"}</p>
          <p className="text-sm opacity-90">
            {estado?.terminal.nome}
            {sessao ? ` · ${sessao.operador.nome}` : ""}
          </p>
        </div>
        <div className="text-right text-sm opacity-90" role="status">
          {caixa ? `Caixa aberto às ${horaDaAbertura} por ${caixa.aberto_por.nome}` : precisaAbrirCaixa ? "Caixa fechado" : ""}
          {fila && fila.pendentes > 0 && <p>{fila.pendentes === 1 ? "1 operação aguardando envio" : `${fila.pendentes} operações aguardando envio`}</p>}
        </div>
      </header>

      <div className="mx-auto flex w-full max-w-4xl flex-1 flex-col justify-center gap-6 p-6">
        {carregando ? (
          <div className="h-28 animate-pulse rounded-lg bg-muted" aria-hidden />
        ) : precisaAbrirCaixa ? (
          <Button type="button" size="lg" className="h-28 text-2xl" autoFocus onClick={() => navigate({ to: "/abrir-caixa" })}>
            <Wallet className="size-8" aria-hidden /> Abrir o caixa
          </Button>
        ) : (
          <Button type="button" size="lg" className="h-28 text-2xl" autoFocus onClick={() => navigate({ to: "/venda" })}>
            <Play className="size-8" aria-hidden /> Iniciar vendas
          </Button>
        )}

        <div className="grid grid-cols-2 gap-3 md:grid-cols-3">
          {caixa && (
            <>
              <VendasDoCaixa className={CARTAO} />
              <MovimentoDeCaixa tipo="sangria" className={CARTAO} />
              <MovimentoDeCaixa tipo="suprimento" className={CARTAO} />
              <FecharCaixa className={CARTAO} />
            </>
          )}
          <ClientesDoPdv className={CARTAO} />
          {sessao?.permissoes.configurar_pdv && (
            <Button type="button" variant="outline" className={CARTAO} onClick={() => navigate({ to: "/configuracoes" })}>
              <Settings aria-hidden /> Configurações
            </Button>
          )}
          <Button type="button" variant="outline" className={CARTAO} disabled={saida.isPending} onClick={() => saida.mutate()}>
            <LogOut aria-hidden /> Sair
          </Button>
        </div>
      </div>

      <footer className="flex flex-wrap items-center justify-between gap-3 border-t px-6 py-3 text-sm text-muted-foreground">
        <span>{versao ? `PDV ClickFinanças ${versao}` : "PDV ClickFinanças"}</span>
        <div className="flex gap-2">
          <BotaoTelaCheia />
          <BotaoDeTema />
        </div>
      </footer>
    </main>
  );
}
