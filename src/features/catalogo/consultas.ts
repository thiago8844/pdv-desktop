import { queryOptions } from "@tanstack/react-query";

import { estadoDoCatalogo } from "@/lib/comandos";

export const consultaDoCatalogo = queryOptions({
  queryKey: ["catalogo"],
  queryFn: estadoDoCatalogo,
});
