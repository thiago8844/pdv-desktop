import { queryOptions } from "@tanstack/react-query";

import { verificarAtualizacao, versaoDoAplicativo } from "@/lib/comandos";

/** Sem internet a consulta falha em silêncio e tenta de novo na próxima rodada: vender nunca depende dela. */
export const consultaDaAtualizacao = queryOptions({
  queryKey: ["atualizacao"],
  queryFn: verificarAtualizacao,
  retry: false,
  refetchInterval: 6 * 60 * 60 * 1000,
  refetchOnWindowFocus: false,
  staleTime: 60 * 60 * 1000,
});

export const consultaDaVersao = queryOptions({
  queryKey: ["versao-do-aplicativo"],
  queryFn: versaoDoAplicativo,
  staleTime: Infinity,
});
