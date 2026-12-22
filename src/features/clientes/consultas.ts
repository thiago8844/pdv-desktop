import { queryOptions } from "@tanstack/react-query";

import { cadastrosDeClientes } from "@/lib/comandos";

export const consultaDosCadastrosDeClientes = queryOptions({
  queryKey: ["cadastros-de-clientes"],
  queryFn: cadastrosDeClientes,
  // A fila envia sozinha; a lista acompanha para mostrar quando o servidor confirma ou recusa.
  refetchInterval: 15_000,
});
