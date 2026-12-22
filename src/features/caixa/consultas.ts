import { queryOptions } from "@tanstack/react-query";

import { estadoDaFila, estadoDoCaixa, opcoesDeAbertura, resumoDoCaixa, vendasDoCaixa } from "@/lib/comandos";

export const consultaDoCaixa = queryOptions({
  queryKey: ["caixa"],
  queryFn: estadoDoCaixa,
});

export const consultaDaAbertura = queryOptions({
  queryKey: ["abertura"],
  queryFn: opcoesDeAbertura,
});

export const consultaDaFila = queryOptions({
  queryKey: ["fila"],
  queryFn: estadoDaFila,
  refetchInterval: 15_000,
});

export const consultaDoResumo = queryOptions({
  queryKey: ["resumo-do-caixa"],
  queryFn: resumoDoCaixa,
});

export const consultaDasVendasDoCaixa = queryOptions({
  queryKey: ["vendas-do-caixa"],
  queryFn: vendasDoCaixa,
});
