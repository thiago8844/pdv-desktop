import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { LogOut, Settings } from "lucide-react";
import { useEffect } from "react";

import { Button } from "@/components/ui/button";
import { FecharCaixa } from "@/features/caixa/FecharCaixa";
import { MovimentoDeCaixa } from "@/features/caixa/MovimentoDeCaixa";
import { consultaDoCaixa, consultaDaFila, consultaDoResumo } from "@/features/caixa/consultas";
import { consultaDoCatalogo } from "@/features/catalogo/consultas";
import { consultaDasFormas, consultaDosVendedores } from "@/features/venda/consultas";
import { BarraDeAtalhos } from "@/features/atalhos/BarraDeAtalhos";
import { ClientesDoPdv } from "@/features/clientes/ClientesDoPdv";
import { VendasDoCaixa } from "@/features/venda/VendasDoCaixa";
import { consultaDaSessao } from "@/features/login/consultas";
import { consultaDoTerminal } from "@/features/terminal/consultas";
import { TelaVenda } from "@/features/venda/TelaVenda";
import { sair, sincronizarCatalogo, sincronizarFila } from "@/lib/comandos";

const plural = (quantidade: number, singular: string, mais: string) => `${quantidade} ${quantidade === 1 ? singular : mais}`;

// Intervalo entre as atualizações do catálogo enquanto o PDV está aberto.
const INTERVALO_DO_CATALOGO_MS = 2 * 60_000;

// Moldura do PDV: cabeçalho com a situação do caixa e, abaixo, a venda.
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

  const { data: caixa } = useQuery(consultaDoCaixa);
  const { data: fila } = useQuery(consultaDaFila);
  const { data: catalogo } = useQuery(consultaDoCatalogo);
  const { data: resumo } = useQuery(consultaDoResumo);

  // Ao entrar no PDV, tenta enviar o que ficou na fila (sem conexão, não faz nada).
  useEffect(() => {
    void sincronizarFila()
      .catch(() => undefined)
      .finally(() => queryClient.invalidateQueries(consultaDaFila));
  }, [queryClient]);

  // Baixa o catálogo ao entrar e de tempos em tempos. Sem conexão, mantém o que já estava gravado.
  useEffect(() => {
    const atualizar = () =>
      sincronizarCatalogo()
        .catch(() => undefined)
        .finally(() => {
          void queryClient.invalidateQueries(consultaDoCatalogo);
          void queryClient.invalidateQueries(consultaDasFormas);
          void queryClient.invalidateQueries(consultaDosVendedores);
          void queryClient.invalidateQueries({ queryKey: ["produtos"] });
        });
    void atualizar();
    const intervalo = window.setInterval(() => void atualizar(), INTERVALO_DO_CATALOGO_MS);
    return () => window.clearInterval(intervalo);
  }, [queryClient]);

  const empresa = estado?.dados?.empresa;
  const horaDaAbertura = caixa && new Date(caixa.aberto_em).toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });

  return (
    <div className="flex h-screen flex-col">
      <header className="flex items-center justify-between border-b px-4 py-3">
        <div>
          <p className="font-semibold">{estado?.terminal.nome}</p>
          <p className="text-sm text-muted-foreground">{empresa?.nome_fantasia ?? empresa?.razao_social}</p>
          {caixa && (
            <p className="text-xs text-muted-foreground" role="status">
              Caixa aberto por {caixa.aberto_por.nome} às {horaDaAbertura}
              {caixa.turno ? ` · ${caixa.turno}` : ""}
              {caixa.servidor_caixa_id === null ? " · aguardando confirmação" : ""}
            </p>
          )}
          {fila && fila.pendentes > 0 && (
            <p className="text-xs text-amber-700">
              {fila.pendentes} {fila.pendentes === 1 ? "operação aguardando envio" : "operações aguardando envio"}
            </p>
          )}
          {fila?.aviso && <p className="text-xs text-destructive">{fila.aviso}</p>}
          {resumo?.acima_do_limite && (
            <p className="text-xs text-amber-700" role="status">
              O dinheiro do caixa passou do limite: faça uma sangria.
            </p>
          )}
          {catalogo && (
            <p className="text-xs text-muted-foreground" role="status">
              {catalogo.baixado
                ? `Catálogo: ${plural(catalogo.produtos, "produto", "produtos")}, ${plural(catalogo.formas_pagamento, "forma de pagamento", "formas de pagamento")}, ${plural(catalogo.vendedores, "vendedor", "vendedores")}`
                : "Catálogo ainda não baixado: a venda espera a conexão"}
            </p>
          )}
        </div>
        <div className="flex items-center gap-4">
          {caixa && (
            <>
              <VendasDoCaixa />
              <MovimentoDeCaixa tipo="sangria" />
              <MovimentoDeCaixa tipo="suprimento" />
              <FecharCaixa />
            </>
          )}
          <ClientesDoPdv />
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
      <TelaVenda />
      <BarraDeAtalhos />
    </div>
  );
}
