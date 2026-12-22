import { queryOptions } from "@tanstack/react-query";

import { formasDePagamento, vendedoresDoCatalogo } from "@/lib/comandos";

// As formas vêm do catálogo local e só mudam quando ele é baixado de novo.
export const consultaDasFormas = queryOptions({
  queryKey: ["formas-de-pagamento"],
  queryFn: formasDePagamento,
});

export const consultaDosVendedores = queryOptions({
  queryKey: ["vendedores"],
  queryFn: vendedoresDoCatalogo,
});
