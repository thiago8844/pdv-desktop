import { queryOptions } from "@tanstack/react-query";

import { situacaoDoBloqueio } from "@/lib/comandos";

/** Lê só o banco do computador: a tela trava (ou libera) na hora que o servidor responde 423 (ou volta a responder bem). */
export const consultaDoBloqueio = queryOptions({
  queryKey: ["bloqueio"],
  queryFn: situacaoDoBloqueio,
  refetchInterval: 3000,
  networkMode: "always",
});
