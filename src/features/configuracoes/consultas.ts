import { queryOptions } from "@tanstack/react-query";

import { buscarOpcoesPdv, lerConfiguracaoPdv } from "@/lib/comandos";

export const consultaDaConfiguracao = queryOptions({
  queryKey: ["configuracao-pdv"],
  queryFn: lerConfiguracaoPdv,
});

// Centros e planos vêm do servidor: sem internet, a tela segue com o que já está salvo.
export const consultaDasOpcoes = queryOptions({
  queryKey: ["opcoes-pdv"],
  queryFn: buscarOpcoesPdv,
});
