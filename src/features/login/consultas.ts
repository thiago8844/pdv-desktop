import { queryOptions } from "@tanstack/react-query";

import { listarOperadores, operadorLogado } from "@/lib/comandos";

export const consultaDaSessao = queryOptions({
  queryKey: ["sessao"],
  queryFn: operadorLogado,
});

export const consultaDosOperadores = queryOptions({
  queryKey: ["operadores"],
  queryFn: listarOperadores,
});
