import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Menu } from "lucide-react";

import { Button } from "@/components/ui/button";
import { FecharCaixa } from "@/features/caixa/FecharCaixa";
import { MovimentoDeCaixa } from "@/features/caixa/MovimentoDeCaixa";
import { BotaoTelaCheia } from "@/features/aparencia/BotaoTelaCheia";
import { useAtalho } from "@/features/atalhos/contexto";
import { Tecla } from "@/features/atalhos/Tecla";
import { consultaDoCaixa, consultaDaFila, consultaDoResumo } from "@/features/caixa/consultas";
import { consultaDoCatalogo } from "@/features/catalogo/consultas";
import { BarraDeAtalhos } from "@/features/atalhos/BarraDeAtalhos";
import { ClientesDoPdv } from "@/features/clientes/ClientesDoPdv";
import { VendasDoCaixa } from "@/features/venda/VendasDoCaixa";
import { consultaDaSessao } from "@/features/login/consultas";
import { consultaDoTerminal } from "@/features/terminal/consultas";
import { TelaVenda } from "@/features/venda/TelaVenda";
import { useSincronizacaoDoPdv } from "./sincronizacao";

const plural = (quantidade: number, singular: string, mais: string) => `${quantidade} ${quantidade === 1 ? singular : mais}`;

// Itens da barra de ações: sem borda própria e com o atalho discreto.
const ITEM =
  "h-8 border-0 bg-transparent px-2.5 shadow-none hover:bg-background dark:bg-transparent [&_kbd]:border-0 [&_kbd]:bg-transparent [&_kbd]:px-0 [&_kbd]:opacity-60";

// Moldura do PDV: cabeçalho com a situação do caixa e, abaixo, a venda.
export function TelaPdv() {
  const navigate = useNavigate();
  const { data: estado } = useQuery(consultaDoTerminal);
  const { data: sessao } = useQuery(consultaDaSessao);

  const { data: caixa } = useQuery(consultaDoCaixa);
  const { data: fila } = useQuery(consultaDaFila);
  const { data: catalogo } = useQuery(consultaDoCatalogo);
  const { data: resumo } = useQuery(consultaDoResumo);

  useSincronizacaoDoPdv();
  useAtalho("menu", () => void navigate({ to: "/" }));

  const empresa = estado?.dados?.empresa;
  const horaDaAbertura = caixa && new Date(caixa.aberto_em).toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });

  return (
    <div className="flex h-screen flex-col">
      <header className="flex items-stretch justify-between gap-4 border-b px-4 py-2">
        <div className="flex min-w-0 flex-col justify-center">
          <p className="text-2xl leading-tight font-bold text-primary">{estado?.terminal.nome}</p>
          <p className="text-sm text-muted-foreground" role="status">
            {[
              empresa?.nome_fantasia ?? empresa?.razao_social,
              caixa && `Caixa aberto por ${caixa.aberto_por.nome} às ${horaDaAbertura}`,
              caixa?.turno,
              caixa && caixa.servidor_caixa_id === null && "aguardando confirmação",
            ]
              .filter(Boolean)
              .join(" · ")}
          </p>
          {catalogo && (
            <p className="text-xs text-muted-foreground/80" role="status">
              {catalogo.baixado
                ? `Catálogo: ${plural(catalogo.produtos, "produto", "produtos")}, ${plural(catalogo.formas_pagamento, "forma de pagamento", "formas de pagamento")}, ${plural(catalogo.vendedores, "vendedor", "vendedores")}`
                : "Catálogo ainda não baixado: a venda espera a conexão"}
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
        </div>
        <div className="flex flex-col items-end justify-between gap-2">
          <div className="flex items-center gap-2">
            <p className="text-sm text-muted-foreground">{sessao?.operador.nome}</p>
            <BotaoTelaCheia compacto />
          </div>
          <nav aria-label="Ações do caixa" className="flex flex-wrap items-center justify-end gap-0.5 rounded-lg border bg-muted/50 p-0.5">
            {caixa && (
              <>
                <VendasDoCaixa className={ITEM} />
                <MovimentoDeCaixa tipo="sangria" className={ITEM} />
                <MovimentoDeCaixa tipo="suprimento" className={ITEM} />
                <FecharCaixa className={ITEM} />
              </>
            )}
            <ClientesDoPdv className={ITEM} />
            <span aria-hidden className="mx-1 h-5 w-px bg-border" />
            <Button variant="outline" className={ITEM} onClick={() => navigate({ to: "/" })}>
              <Menu aria-hidden />
              Menu <Tecla id="menu" />
            </Button>
          </nav>
        </div>
      </header>
      <TelaVenda />
      <BarraDeAtalhos />
    </div>
  );
}
