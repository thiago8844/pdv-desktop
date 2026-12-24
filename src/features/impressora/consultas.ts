import { queryOptions } from "@tanstack/react-query";

import { lerConfiguracaoDaImpressora } from "@/lib/comandos";

// Fica no computador (não depende da rede): muda só quando o gerente salva.
export const consultaDaImpressora = queryOptions({
  queryKey: ["impressora"],
  queryFn: lerConfiguracaoDaImpressora,
  staleTime: Infinity,
});
