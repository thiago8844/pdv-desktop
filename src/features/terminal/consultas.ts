import { queryOptions } from "@tanstack/react-query";

import { estadoDoTerminal } from "@/lib/comandos";

export const consultaDoTerminal = queryOptions({
  queryKey: ["terminal"],
  queryFn: estadoDoTerminal,
});
