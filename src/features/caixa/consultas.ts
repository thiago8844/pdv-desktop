import { queryOptions } from "@tanstack/react-query";

import { estadoDaFila, estadoDoCaixa, opcoesDeAbertura } from "@/lib/comandos";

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
