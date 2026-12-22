import { queryOptions } from "@tanstack/react-query";

import { lerConfiguracaoNfce } from "@/lib/comandos";

// Fica no servidor: sem internet a tela avisa em vez de mostrar um valor velho.
export const consultaDaConfiguracaoNfce = queryOptions({
  queryKey: ["configuracao-nfce"],
  queryFn: lerConfiguracaoNfce,
  retry: false,
});
